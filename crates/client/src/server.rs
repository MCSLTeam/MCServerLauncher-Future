//! Axum HTTP management endpoints and zero-parsing `/proxy/{daemon_id}/api/v2`
//! WebSocket relay for `mcsl-client`.

use std::sync::Arc;

use axum::extract::ws::{Message as AxumMsg, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, RawQuery, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use mcsl_protocol::PROTOCOL_VERSION;
use serde_json::json;
use tokio_tungstenite::connect_async_tls_with_config;
use tokio_tungstenite::tungstenite::Message as TungMsg;
use tracing::{debug, warn};
use uuid::Uuid;

use crate::registry::NodeRegistry;
use crate::tofu::build_tofu_connector;

/// Shared state for the `mcsl-client` control plane and relay server.
pub struct ClientState {
    pub registry: Arc<NodeRegistry>,
}

impl Default for ClientState {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientState {
    pub fn new() -> Self {
        Self {
            registry: Arc::new(NodeRegistry::new()),
        }
    }
}

/// Build the Axum [`Router`] for `mcsl-client`.
pub fn build_router(state: Arc<ClientState>) -> Router {
    Router::new()
        .route("/", get(root_info))
        .route("/info", get(root_info))
        .route("/api/client/nodes", get(list_nodes))
        .route("/proxy/{daemon_id}/api/v2", get(ws_proxy))
        .with_state(state)
}

async fn root_info(State(state): State<Arc<ClientState>>) -> impl IntoResponse {
    let node_count = state.registry.list().len();
    Json(json!({
        "service": "mcsl-client",
        "protocol_version": PROTOCOL_VERSION,
        "node_count": node_count,
        "proxy_pattern": "/proxy/{daemon_id}/api/v2",
    }))
}

async fn list_nodes(State(state): State<Arc<ClientState>>) -> impl IntoResponse {
    Json(json!({
        "nodes": state.registry.list(),
    }))
}

async fn ws_proxy(
    Path(daemon_id): Path<Uuid>,
    RawQuery(raw_query): RawQuery,
    ws: WebSocketUpgrade,
    State(state): State<Arc<ClientState>>,
) -> impl IntoResponse {
    let Some(node) = state.registry.get(daemon_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "node_not_found",
                "daemon_id": daemon_id,
            })),
        )
            .into_response();
    };

    let upstream_url = match raw_query {
        Some(q) if !q.is_empty() => format!("{}?{q}", node.endpoint_url),
        _ => node.endpoint_url,
    };
    let registry = Arc::clone(&state.registry);
    ws.on_upgrade(move |client_socket| {
        relay_socket(client_socket, registry, daemon_id, upstream_url)
    })
    .into_response()
}

/// Transparently bidirectionally relay WebSocket text/binary/control frames without parsing payloads.
///
/// For `wss://` upstreams, enforces live `rustls` TOFU certificate fingerprint pinning via [`NodeRegistry`].
async fn relay_socket(
    mut client_socket: WebSocket,
    registry: Arc<NodeRegistry>,
    daemon_id: Uuid,
    upstream_url: String,
) {
    let connector = upstream_url
        .starts_with("wss://")
        .then(|| build_tofu_connector(registry, daemon_id));

    let upstream = match connect_async_tls_with_config(&upstream_url, None, false, connector).await
    {
        Ok((stream, _resp)) => stream,
        Err(err) => {
            warn!(daemon_id = %daemon_id, url = %upstream_url, error = %err, "failed to connect to upstream daemon");
            let _ = client_socket.send(AxumMsg::Close(None)).await;
            return;
        }
    };

    let (mut client_tx, mut client_rx) = client_socket.split();
    let (mut upstream_tx, mut upstream_rx) = upstream.split();

    let c2u = async {
        while let Some(msg) = client_rx.next().await {
            let Ok(msg) = msg else { break };
            let fwd = match msg {
                AxumMsg::Text(t) => TungMsg::Text(t.as_str().into()),
                AxumMsg::Binary(b) => TungMsg::Binary(b.to_vec().into()),
                AxumMsg::Ping(p) => TungMsg::Ping(p.to_vec().into()),
                AxumMsg::Pong(p) => TungMsg::Pong(p.to_vec().into()),
                AxumMsg::Close(_) => {
                    let _ = upstream_tx.send(TungMsg::Close(None)).await;
                    break;
                }
            };
            if upstream_tx.send(fwd).await.is_err() {
                break;
            }
        }
    };

    let u2c = async {
        while let Some(msg) = upstream_rx.next().await {
            let Ok(msg) = msg else { break };
            let fwd = match msg {
                TungMsg::Text(t) => AxumMsg::Text(t.as_str().into()),
                TungMsg::Binary(b) => AxumMsg::Binary(b.to_vec().into()),
                TungMsg::Ping(p) => AxumMsg::Ping(p.to_vec().into()),
                TungMsg::Pong(p) => AxumMsg::Pong(p.to_vec().into()),
                TungMsg::Close(_) => {
                    let _ = client_tx.send(AxumMsg::Close(None)).await;
                    break;
                }
                TungMsg::Frame(_) => continue,
            };
            if client_tx.send(fwd).await.is_err() {
                break;
            }
        }
    };

    tokio::select! {
        () = c2u => debug!(daemon_id = %daemon_id, "client->upstream relay ended"),
        () = u2c => debug!(daemon_id = %daemon_id, "upstream->client relay ended"),
    }
}
