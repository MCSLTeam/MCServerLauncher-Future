//! MFP v2 JSON-RPC 2.0 dispatcher backed by `mcsl-core` repositories.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use mcsl_core::domain::InstanceRecord;
use mcsl_core::repository::{
    InMemoryStore, InstanceRepository, LeaseLockRepository, OperationRepository, RepositoryError,
};
use mcsl_protocol::PROTOCOL_VERSION;
use mcsl_protocol::catalog::{discover_document, find_rpc_method};
use mcsl_protocol::rpc::{
    DaemonErrorKind, JsonRpcErrorData, RequestId, RpcErrorObject, RpcErrorResponse, RpcRequest,
    RpcSuccess, daemon_error_code, error_code,
};
use serde_json::{Map, Value, json};
use uuid::Uuid;

/// Current Unix timestamp in milliseconds.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Shared daemon runtime state for HTTP and WebSocket handlers.
pub struct DaemonState {
    pub node_id: Uuid,
    pub start_timestamp_ms: i64,
    pub store: Arc<InMemoryStore>,
}

impl Default for DaemonState {
    fn default() -> Self {
        Self::new()
    }
}

impl DaemonState {
    pub fn new() -> Self {
        Self {
            node_id: Uuid::new_v4(),
            start_timestamp_ms: now_ms(),
            store: Arc::new(InMemoryStore::new()),
        }
    }
}

fn error_json(
    id: Option<RequestId>,
    code: i32,
    message: impl Into<String>,
    kind: DaemonErrorKind,
    app_code: impl Into<String>,
) -> String {
    let resp = RpcErrorResponse::new(
        id,
        RpcErrorObject::new(
            code,
            message,
            JsonRpcErrorData::new(kind, Uuid::new_v4().to_string()).with_code(app_code),
        ),
    );
    serde_json::to_string(&resp).expect("error response serializes")
}

fn ok_json(id: RequestId, result: Value) -> String {
    serde_json::to_string(&RpcSuccess::new(id, result)).expect("success response serializes")
}

fn get_string(params: &Map<String, Value>, key: &str) -> Result<String, &'static str> {
    params
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(ToOwned::to_owned)
        .ok_or("missing or invalid string parameter")
}

fn get_uuid(params: &Map<String, Value>, key: &str) -> Result<Uuid, &'static str> {
    let raw = get_string(params, key)?;
    Uuid::parse_str(&raw).map_err(|_| "invalid UUID parameter")
}

fn get_i64(params: &Map<String, Value>, key: &str) -> Result<i64, &'static str> {
    params
        .get(key)
        .and_then(Value::as_i64)
        .ok_or("missing or invalid integer parameter")
}

fn map_repo_error(id: RequestId, err: RepositoryError) -> String {
    match err {
        RepositoryError::NotFound(msg) => error_json(
            Some(id),
            error_code::NOT_FOUND,
            msg,
            DaemonErrorKind::NotFound,
            daemon_error_code::RESOURCE_NOT_FOUND,
        ),
        RepositoryError::VersionConflict { .. } => error_json(
            Some(id),
            error_code::CONFLICT,
            err.to_string(),
            DaemonErrorKind::Conflict,
            daemon_error_code::VERSION_CONFLICT,
        ),
        RepositoryError::AlreadyExists(msg) => error_json(
            Some(id),
            error_code::CONFLICT,
            msg,
            DaemonErrorKind::Conflict,
            daemon_error_code::INVALID_STATE,
        ),
        RepositoryError::LockHeld { .. } | RepositoryError::LockMismatch => error_json(
            Some(id),
            error_code::CONFLICT,
            err.to_string(),
            DaemonErrorKind::Conflict,
            daemon_error_code::INVALID_STATE,
        ),
    }
}

/// Dispatch a raw JSON-RPC 2.0 text message against [`DaemonState`].
pub fn dispatch_text(state: &DaemonState, raw: &str) -> String {
    let req: RpcRequest = match serde_json::from_str(raw) {
        Ok(req) => req,
        Err(err) => {
            return error_json(
                None,
                error_code::PARSE_ERROR,
                format!("Invalid JSON-RPC request: {err}"),
                DaemonErrorKind::Validation,
                "PARSE_ERROR",
            );
        }
    };
    dispatch_request(state, req)
}

/// Dispatch a parsed [`RpcRequest`] against [`DaemonState`].
pub fn dispatch_request(state: &DaemonState, req: RpcRequest) -> String {
    if let Err(reason) = req.validate() {
        return error_json(
            Some(req.id),
            error_code::INVALID_REQUEST,
            reason,
            DaemonErrorKind::Validation,
            "INVALID_REQUEST",
        );
    }

    if find_rpc_method(&req.method).is_none() {
        return error_json(
            Some(req.id),
            error_code::METHOD_NOT_FOUND,
            format!("Method not found: {}", req.method),
            DaemonErrorKind::NotFound,
            daemon_error_code::RPC_METHOD_NOT_FOUND,
        );
    }

    let id = req.id;
    let params = &req.params;

    match req.method.as_str() {
        "rpc.discover" => ok_json(id, discover_document()),
        "mcsl.daemon.ping" => ok_json(id, json!({ "time": now_ms() })),
        "mcsl.system.info.get" => ok_json(
            id,
            json!({
                "node_id": state.node_id,
                "protocol_version": PROTOCOL_VERSION,
                "start_timestamp": state.start_timestamp_ms,
                "os": std::env::consts::OS,
                "arch": std::env::consts::ARCH,
            }),
        ),
        "mcsl.auth.permissions.get" => ok_json(id, json!({ "permissions": ["*"] })),
        "mcsl.instance.catalog.get" => {
            let instances = InstanceRepository::list(state.store.as_ref());
            ok_json(id, json!({ "instances": instances }))
        }
        "mcsl.instance.create" => {
            let name = match get_string(params, "name") {
                Ok(n) => n,
                Err(msg) => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        msg,
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            let record = InstanceRecord::new(Uuid::new_v4(), name, now_ms());
            match state.store.insert(record) {
                Ok(saved) => ok_json(id, json!({ "instance": saved })),
                Err(err) => map_repo_error(id, err),
            }
        }
        "mcsl.instance.remove" => {
            let instance_id = match get_uuid(params, "instance_id") {
                Ok(v) => v,
                Err(msg) => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        msg,
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            match state.store.remove(instance_id) {
                Ok(removed) => ok_json(id, json!({ "instance_id": removed.id })),
                Err(err) => map_repo_error(id, err),
            }
        }
        "mcsl.operation.list" => ok_json(
            id,
            json!({ "operations": OperationRepository::list(state.store.as_ref()) }),
        ),
        "mcsl.operation.get" => {
            let op_id = match get_uuid(params, "operation_id") {
                Ok(v) => v,
                Err(msg) => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        msg,
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            match OperationRepository::get(state.store.as_ref(), op_id) {
                Some(op) => ok_json(id, json!({ "operation": op })),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "operation not found",
                    DaemonErrorKind::NotFound,
                    daemon_error_code::RESOURCE_NOT_FOUND,
                ),
            }
        }
        "mcsl.lock.acquire" => {
            let (resource_key, owner, ttl_ms) = match (
                get_string(params, "resource_key"),
                get_string(params, "owner_principal"),
                get_i64(params, "ttl_ms"),
            ) {
                (Ok(k), Ok(o), Ok(t)) => (k, o, t),
                _ => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "resource_key, owner_principal, and ttl_ms are required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            match state.store.acquire(&resource_key, &owner, ttl_ms, now_ms()) {
                Ok(lock) => ok_json(id, json!({ "lock": lock })),
                Err(err) => map_repo_error(id, err),
            }
        }
        "mcsl.lock.renew" => {
            let (resource_key, owner, fencing_token, ttl_ms) = match (
                get_string(params, "resource_key"),
                get_string(params, "owner_principal"),
                get_i64(params, "fencing_token"),
                get_i64(params, "ttl_ms"),
            ) {
                (Ok(k), Ok(o), Ok(f), Ok(t)) => (k, o, f, t),
                _ => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "resource_key, owner_principal, fencing_token, and ttl_ms are required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            match state
                .store
                .renew(&resource_key, &owner, fencing_token, ttl_ms, now_ms())
            {
                Ok(lock) => ok_json(id, json!({ "lock": lock })),
                Err(err) => map_repo_error(id, err),
            }
        }
        "mcsl.lock.release" => {
            let (resource_key, owner, fencing_token) = match (
                get_string(params, "resource_key"),
                get_string(params, "owner_principal"),
                get_i64(params, "fencing_token"),
            ) {
                (Ok(k), Ok(o), Ok(f)) => (k, o, f),
                _ => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "resource_key, owner_principal, and fencing_token are required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            match state
                .store
                .release(&resource_key, &owner, fencing_token, now_ms())
            {
                Ok(()) => ok_json(id, json!({ "released": true })),
                Err(err) => map_repo_error(id, err),
            }
        }
        other => error_json(
            Some(id),
            error_code::INTERNAL_ERROR,
            format!("RPC method registered in catalog but not yet implemented: {other}"),
            DaemonErrorKind::Internal,
            "NOT_IMPLEMENTED",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatches_discover_ping_and_unknown_method() {
        let state = DaemonState::new();

        let discover: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"1","method":"rpc.discover","params":{}}"#,
        ))
        .unwrap();
        assert_eq!(discover["result"]["methods"].as_array().unwrap().len(), 106);

        let ping: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":2,"method":"mcsl.daemon.ping","params":{}}"#,
        ))
        .unwrap();
        assert!(ping["result"]["time"].as_i64().unwrap() > 0);

        let unknown: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"3","method":"mcsl.nonexistent","params":{}}"#,
        ))
        .unwrap();
        assert_eq!(unknown["error"]["code"], error_code::METHOD_NOT_FOUND);
    }

    #[test]
    fn handles_instance_create_catalog_and_remove() {
        let state = DaemonState::new();

        let created: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"c1","method":"mcsl.instance.create","params":{"name":"paper-1"}}"#,
        ))
        .unwrap();
        let instance_id = created["result"]["instance"]["id"].as_str().unwrap();

        let catalog: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"c2","method":"mcsl.instance.catalog.get","params":{}}"#,
        ))
        .unwrap();
        assert_eq!(catalog["result"]["instances"].as_array().unwrap().len(), 1);

        let removed: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"c3","method":"mcsl.instance.remove","params":{{"instance_id":"{instance_id}"}}}}"#
            ),
        ))
        .unwrap();
        assert_eq!(removed["result"]["instance_id"], instance_id);
    }
}
