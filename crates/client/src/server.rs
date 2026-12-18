//! Axum HTTP management endpoints and `/proxy/{daemon_id}/api/v2` relay route for `mcsl-client`.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use mcsl_protocol::PROTOCOL_VERSION;
use serde_json::json;
use uuid::Uuid;

use crate::registry::NodeRegistry;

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
        .route("/proxy/{daemon_id}/api/v2", get(proxy_endpoint_info))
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

async fn proxy_endpoint_info(
    Path(daemon_id): Path<Uuid>,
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

    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({
            "error": "proxy_relay_not_yet_connected",
            "daemon_id": node.id,
            "upstream": node.endpoint_url,
        })),
    )
        .into_response()
}
