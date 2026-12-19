//! Axum HTTP metadata endpoints and `/api/v2` WebSocket transport for `mcsl-daemon`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use mcsl_protocol::PROTOCOL_VERSION;
use mcsl_protocol::frame::{BinaryFrameKind, DEFAULT_MAX_CHUNK_SIZE, decode_frame};
use serde_json::json;
use tracing::{debug, warn};

use crate::dispatcher::{ConnectionContext, DaemonState, dispatch_text_with_context, now_ms};
use crate::scheduler::{Lane, LaneCapacities, OutboundFrame, channel};

/// Build the Axum [`Router`] exposing `/`, `/info`, and `/api/v2`.
pub fn build_router(state: Arc<DaemonState>) -> Router {
    Router::new()
        .route("/", get(root_info))
        .route("/info", get(root_info))
        .route("/api/v2", get(ws_upgrade))
        .with_state(state)
}

async fn root_info(State(state): State<Arc<DaemonState>>) -> impl IntoResponse {
    Json(json!({
        "service": "mcsl-daemon",
        "node_id": state.node_id,
        "protocol_version": PROTOCOL_VERSION,
        "start_timestamp": state.start_timestamp_ms,
        "server_time": now_ms(),
        "ws_endpoint": "/api/v2",
    }))
}

fn extract_token(query: &HashMap<String, String>, headers: &HeaderMap) -> Option<String> {
    if let Some(tok) = query.get("token").filter(|s| !s.is_empty()) {
        return Some(tok.clone());
    }
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

async fn ws_upgrade(
    ws: WebSocketUpgrade,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
    State(state): State<Arc<DaemonState>>,
) -> impl IntoResponse {
    let ctx = if state.require_auth {
        let Some(token) = extract_token(&query, &headers) else {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "missing_token" })),
            )
                .into_response();
        };
        let Some(record) = state.auth.verify(&token, now_ms()) else {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "invalid_or_expired_token" })),
            )
                .into_response();
        };
        ConnectionContext::from_permissions("token", record.permissions)
    } else {
        ConnectionContext::full_access()
    };

    ws.on_upgrade(move |socket| handle_socket(socket, state, ctx))
        .into_response()
}

async fn handle_socket(mut socket: WebSocket, state: Arc<DaemonState>, ctx: ConnectionContext) {
    let (tx, mut rx) = channel(LaneCapacities::default());
    let mut event_rx = state.events.subscribe();
    let mut socket_subs: HashSet<String> = HashSet::new();

    loop {
        tokio::select! {
            maybe_ev = event_rx.recv() => {
                match maybe_ev {
                    Ok(ev) => {
                        if socket_subs.contains(&ev.method)
                            && (ctx.allows(&ev.method) || ctx.allows("mcsl.event.subscribe"))
                            && let Ok(text) = serde_json::to_string(&ev)
                            && tx.try_send(Lane::P1, OutboundFrame::Text(text)).is_err()
                        {
                            warn!("dropping event push on /api/v2 due to P1 backpressure");
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                        debug!(skipped, "event broadcast receiver lagged; client should replay");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
            maybe_out = rx.recv() => {
                match maybe_out {
                    Some(OutboundFrame::Text(text)) => {
                        if socket.send(Message::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    Some(OutboundFrame::Binary(bytes)) => {
                        if socket.send(Message::Binary(bytes.into())).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                }
            }
            maybe_in = socket.recv() => {
                match maybe_in {
                    Some(Ok(Message::Text(text))) => {
                        let outcome = dispatch_text_with_context(&state, &text, &ctx);
                        if let Ok(req_val) = serde_json::from_str::<serde_json::Value>(&text)
                            && let Some(method) = req_val.get("method").and_then(|v| v.as_str())
                            && let Some(ev_name) = req_val
                                .get("params")
                                .and_then(|p| p.get("event"))
                                .and_then(|e| e.as_str())
                            && outcome.response.contains("\"result\"")
                        {
                            if method == "mcsl.event.subscribe" {
                                socket_subs.insert(ev_name.to_owned());
                            } else if method == "mcsl.event.unsubscribe" {
                                socket_subs.remove(ev_name);
                            }
                        }
                        if tx.try_send(Lane::P0, OutboundFrame::Text(outcome.response)).is_err() {
                            warn!("closing slow /api/v2 WebSocket client due to P0 backpressure");
                            break;
                        }
                        if let Some(bin) = outcome.trailing_binary
                            && tx.try_send(Lane::P2, OutboundFrame::Binary(bin)).is_err()
                        {
                            warn!("closing slow /api/v2 WebSocket client due to P2 backpressure on download chunk");
                            break;
                        }
                    }
                    Some(Ok(Message::Binary(bytes))) => {
                        match decode_frame(&bytes, DEFAULT_MAX_CHUNK_SIZE) {
                            Ok(frame) => {
                                debug!(
                                    kind = ?frame.header.kind,
                                    session_id = %frame.header.session_id,
                                    offset = frame.header.offset,
                                    len = frame.payload.len(),
                                    "received valid MFP v2 binary frame"
                                );
                                if frame.header.kind == BinaryFrameKind::UploadChunk {
                                    let ack = state.uploads.write_chunk(
                                        frame.header.session_id,
                                        frame.header.offset,
                                        frame.payload,
                                    );
                                    if let Ok(ack_json) = serde_json::to_string(&ack)
                                        && tx.try_send(Lane::P0, OutboundFrame::Text(ack_json)).is_err()
                                    {
                                        warn!("closing slow /api/v2 WebSocket client due to P0 backpressure on upload ack");
                                        break;
                                    }
                                }
                            }
                            Err(err) => {
                                warn!(error = %err, "rejected invalid MFP v2 binary frame");
                            }
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if socket.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Err(err)) => {
                        debug!(error = %err, "WebSocket receive error");
                        break;
                    }
                }
            }
        }
    }
}
