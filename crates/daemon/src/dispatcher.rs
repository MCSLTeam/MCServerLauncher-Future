//! MFP v2 JSON-RPC 2.0 dispatcher backed by `mcsl-core` repositories.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mcsl_core::domain::{DesiredState, InstanceRecord, OperationStatus, RuntimeKind};
use mcsl_core::repository::{
    DaemonStore, InMemoryStore, InstanceRepository, OperationRepository, RepositoryError,
};
use mcsl_core::scoped_fs::{ScopedFs, ScopedFsError};
use mcsl_plugin_sdk::{ProviderKind, RegistryEntry};
use mcsl_protocol::PROTOCOL_VERSION;
use mcsl_protocol::catalog::{discover_document, find_rpc_method};
use mcsl_protocol::event::{EventKind, WireField};
use mcsl_protocol::rpc::{
    DaemonErrorKind, JsonRpcErrorData, RequestId, RpcErrorObject, RpcErrorResponse, RpcRequest,
    RpcSuccess, daemon_error_code, error_code,
};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::auth::AuthManager;
use crate::events::{EventHub, parse_cursor};
use crate::file_session::FileSessionManager;
use crate::monitor::SystemMonitor;
use crate::plugin_host::PluginHost;
use crate::process::{ProcessError, ProcessManager};
use crate::services::{
    AuditLog, ExtensionRegistry, HOOK_POINTS, InstanceMetaStore, RuntimeManager,
    SubscriptionLedger, WebhookManager, WebhookRecord,
};
use crate::workflows::WorkflowStore;

/// Current Unix timestamp in milliseconds.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<usize> {
    fs::create_dir_all(dst)?;
    let mut copied = 0usize;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copied += copy_dir_recursive(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Connection-scoped permission snapshot captured at WebSocket upgrade time.
#[derive(Debug, Clone)]
pub struct ConnectionContext {
    pub principal: String,
    pub permissions: Vec<String>,
}

impl ConnectionContext {
    pub fn full_access() -> Self {
        Self {
            principal: "local-admin".to_owned(),
            permissions: vec!["*".to_owned()],
        }
    }

    pub fn from_permissions(principal: impl Into<String>, permissions: Vec<String>) -> Self {
        Self {
            principal: principal.into(),
            permissions,
        }
    }

    pub fn allows(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == "*" || p == permission)
    }
}

/// Shared daemon runtime state for HTTP and WebSocket handlers.
pub struct DaemonState {
    pub node_id: Uuid,
    pub start_timestamp_ms: i64,
    pub store: Arc<dyn DaemonStore>,
    pub events: Arc<EventHub>,
    pub uploads: Arc<FileSessionManager>,
    pub processes: Arc<ProcessManager>,
    pub auth: Arc<AuthManager>,
    pub runtimes: Arc<RuntimeManager>,
    pub webhooks: Arc<WebhookManager>,
    pub audit: Arc<AuditLog>,
    pub extensions: Arc<ExtensionRegistry>,
    pub workflows: Arc<WorkflowStore>,
    pub instance_meta: Arc<InstanceMetaStore>,
    pub monitor: Arc<SystemMonitor>,
    pub plugins: Arc<PluginHost>,
    pub shutdown_tx: Arc<tokio::sync::watch::Sender<bool>>,
    pub subscriptions: Arc<std::sync::Mutex<SubscriptionLedger>>,
    pub require_auth: bool,
    pub data_fs: Option<ScopedFs>,
    pub data_root: Option<PathBuf>,
}

impl Default for DaemonState {
    fn default() -> Self {
        Self::new()
    }
}

impl DaemonState {
    pub fn new() -> Self {
        let events = Arc::new(EventHub::default());
        let processes = Arc::new(ProcessManager::new(Arc::clone(&events)));
        let (shutdown_tx, _) = tokio::sync::watch::channel(false);
        Self {
            node_id: Uuid::new_v4(),
            start_timestamp_ms: now_ms(),
            store: Arc::new(InMemoryStore::new()),
            events,
            uploads: Arc::new(FileSessionManager::new()),
            processes,
            auth: Arc::new(AuthManager::new()),
            runtimes: Arc::new(RuntimeManager::new()),
            webhooks: Arc::new(WebhookManager::new()),
            audit: Arc::new(AuditLog::default()),
            extensions: Arc::new(ExtensionRegistry::new()),
            workflows: Arc::new(WorkflowStore::new()),
            instance_meta: Arc::new(InstanceMetaStore::new()),
            monitor: Arc::new(SystemMonitor::default()),
            plugins: Arc::new(PluginHost::new()),
            shutdown_tx: Arc::new(shutdown_tx),
            subscriptions: Arc::new(std::sync::Mutex::new(SubscriptionLedger::new())),
            require_auth: false,
            data_fs: None,
            data_root: None,
        }
    }

    /// Replace the backing store (e.g. with SQLite `SqliteStore`).
    pub fn with_store(mut self, store: Arc<dyn DaemonStore>) -> Self {
        self.store = store;
        self
    }

    /// Load persisted workflows and webhooks from the backing store KV table.
    pub fn load_persisted_state(self) -> Self {
        self.workflows.load_from_store(self.store.as_ref());
        if let Some(raw) = self.store.get_kv("webhooks") {
            self.webhooks.load_json(&raw);
        }
        self
    }

    /// Resolve when `mcsl.daemon.shutdown.request` (or another caller) triggers shutdown.
    pub async fn wait_for_shutdown(&self) {
        let mut rx = self.shutdown_tx.subscribe();
        while !*rx.borrow() {
            if rx.changed().await.is_err() {
                break;
            }
        }
    }

    pub fn with_data_root(mut self, root: impl AsRef<Path>) -> Result<Self, ScopedFsError> {
        let root_path = root.as_ref().to_path_buf();
        self.data_fs = Some(ScopedFs::new(&root_path)?);
        self.data_root = Some(root_path);
        Ok(self)
    }

    /// Enable mandatory token authentication on `/api/v2`.
    pub fn with_require_auth(mut self, require_auth: bool) -> Self {
        self.require_auth = require_auth;
        self
    }

    /// Enable mandatory authentication and register a bootstrap root token with wildcard access.
    pub fn with_root_token(mut self, token: impl Into<String>) -> Self {
        self.require_auth = true;
        self.auth
            .register_token(token, vec!["*".to_owned()], i64::MAX / 2);
        self
    }
}

/// Spawn background cron scheduling and system monitoring loops tied to `state.shutdown_tx`.
pub fn spawn_background_tasks(state: Arc<DaemonState>) {
    let mut rx_cron = state.shutdown_tx.subscribe();
    let cron_state = Arc::clone(&state);
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(15));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = rx_cron.changed() => {
                    if *rx_cron.borrow() {
                        break;
                    }
                }
                _ = ticker.tick() => {
                    let ts = now_ms();
                    let due = cron_state.workflows.take_due_schedules(ts);
                    if !due.is_empty() {
                        for sched in due {
                            execute_schedule_action(&cron_state, &sched.action, sched.instance_id, &sched.name);
                        }
                        cron_state.workflows.save_to_store(cron_state.store.as_ref());
                    }
                }
            }
        }
    });

    let mut rx_mon = state.shutdown_tx.subscribe();
    let mon_state = Arc::clone(&state);
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(5));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = rx_mon.changed() => {
                    if *rx_mon.borrow() {
                        break;
                    }
                }
                _ = ticker.tick() => {
                    let ts = now_ms();
                    let uptime = (ts - mon_state.start_timestamp_ms).max(0);
                    let count = InstanceRepository::list(mon_state.store.as_ref()).len();
                    let _ = mon_state.monitor.sample(ts, uptime, count);
                }
            }
        }
    });
}

fn execute_schedule_action(
    state: &DaemonState,
    action: &str,
    instance_id: Option<Uuid>,
    name: &str,
) {
    match action {
        "backup" => {
            if let Some(inst_id) = instance_id
                && let Ok(backup) = state.workflows.create_backup(
                    inst_id,
                    format!("scheduled:{name}"),
                    state.data_root.as_deref(),
                )
            {
                state.webhooks.dispatch_event(
                    "backup.completed",
                    json!({ "backup_id": backup.id, "instance_id": inst_id, "source": "schedule" }),
                );
            }
        }
        "stop" => {
            if let Some(inst_id) = instance_id {
                let _ = state.processes.stop(inst_id);
            }
        }
        "halt" => {
            if let Some(inst_id) = instance_id {
                let _ = state.processes.halt(inst_id);
            }
        }
        _ => {}
    }
    state.audit.record(
        now_ms(),
        "scheduler",
        format!("schedule.action.{action}"),
        instance_id.map(|u| u.to_string()),
        json!({ "name": name }),
    );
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

fn map_fs_error(id: RequestId, err: ScopedFsError) -> String {
    match err {
        ScopedFsError::PathOutOfBoundary { .. } => error_json(
            Some(id),
            error_code::INVALID_PARAMS,
            err.to_string(),
            DaemonErrorKind::Permission,
            daemon_error_code::PATH_OUT_OF_BOUNDARY,
        ),
        ScopedFsError::InvalidPath { .. } => error_json(
            Some(id),
            error_code::INVALID_PARAMS,
            err.to_string(),
            DaemonErrorKind::Validation,
            "INVALID_PARAMS",
        ),
        ScopedFsError::Io(io_err) if io_err.kind() == std::io::ErrorKind::NotFound => error_json(
            Some(id),
            error_code::NOT_FOUND,
            io_err.to_string(),
            DaemonErrorKind::NotFound,
            daemon_error_code::RESOURCE_NOT_FOUND,
        ),
        ScopedFsError::Io(io_err) => error_json(
            Some(id),
            error_code::STORAGE_ERROR,
            io_err.to_string(),
            DaemonErrorKind::Storage,
            daemon_error_code::STORAGE_IO_ERROR,
        ),
    }
}

fn map_process_error(id: RequestId, err: ProcessError) -> String {
    match err {
        ProcessError::ConsoleNotAttachable => error_json(
            Some(id),
            error_code::CONFLICT,
            "console is not attachable (log-only after restart or process not running)",
            DaemonErrorKind::Conflict,
            daemon_error_code::CONSOLE_NOT_ATTACHABLE,
        ),
        ProcessError::AlreadyRunning => error_json(
            Some(id),
            error_code::CONFLICT,
            "instance process is already running",
            DaemonErrorKind::Conflict,
            daemon_error_code::INVALID_STATE,
        ),
        ProcessError::NotRunning => error_json(
            Some(id),
            error_code::CONFLICT,
            "instance process is not running",
            DaemonErrorKind::Conflict,
            daemon_error_code::INVALID_STATE,
        ),
        ProcessError::SessionNotFound => error_json(
            Some(id),
            error_code::NOT_FOUND,
            "console session not found",
            DaemonErrorKind::NotFound,
            daemon_error_code::SESSION_NOT_FOUND,
        ),
        ProcessError::SpawnFailed(msg) | ProcessError::Io(msg) => error_json(
            Some(id),
            error_code::INTERNAL_ERROR,
            msg,
            DaemonErrorKind::Internal,
            daemon_error_code::INTERNAL_ERROR,
        ),
    }
}

fn require_fs<'a>(state: &'a DaemonState, id: &RequestId) -> Result<&'a ScopedFs, String> {
    state.data_fs.as_ref().ok_or_else(|| {
        error_json(
            Some(id.clone()),
            error_code::STORAGE_ERROR,
            "daemon data root is not configured",
            DaemonErrorKind::Storage,
            daemon_error_code::STORAGE_IO_ERROR,
        )
    })
}

/// Output of dispatching a single JSON-RPC 2.0 request.
pub struct DispatchOutcome {
    pub response: String,
    pub trailing_binary: Option<Vec<u8>>,
}

/// Dispatch a raw JSON-RPC 2.0 text message with an explicit connection permission snapshot.
pub fn dispatch_text_with_context(
    state: &DaemonState,
    raw: &str,
    ctx: &ConnectionContext,
) -> DispatchOutcome {
    let req: RpcRequest = match serde_json::from_str(raw) {
        Ok(req) => req,
        Err(err) => {
            return DispatchOutcome {
                response: error_json(
                    None,
                    error_code::PARSE_ERROR,
                    format!("Invalid JSON-RPC request: {err}"),
                    DaemonErrorKind::Validation,
                    "PARSE_ERROR",
                ),
                trailing_binary: None,
            };
        }
    };
    let mut trailing_binary = None;
    let response = dispatch_request_inner(state, req, ctx, &mut trailing_binary);
    DispatchOutcome {
        response,
        trailing_binary,
    }
}

/// Dispatch a raw JSON-RPC 2.0 text message, optionally returning a trailing binary frame
/// (used by `mcsl.file.download.read` to follow the JSON-RPC response with `DownloadChunk`).
pub fn dispatch_text_with_binary(state: &DaemonState, raw: &str) -> DispatchOutcome {
    dispatch_text_with_context(state, raw, &ConnectionContext::full_access())
}

/// Dispatch a raw JSON-RPC 2.0 text message against [`DaemonState`].
pub fn dispatch_text(state: &DaemonState, raw: &str) -> String {
    dispatch_text_with_binary(state, raw).response
}

/// Dispatch a parsed [`RpcRequest`] against [`DaemonState`].
pub fn dispatch_request(state: &DaemonState, req: RpcRequest) -> String {
    dispatch_request_with_binary(state, req).response
}

/// Dispatch a parsed [`RpcRequest`] against [`DaemonState`], preserving any trailing binary frame.
pub fn dispatch_request_with_binary(state: &DaemonState, req: RpcRequest) -> DispatchOutcome {
    let mut trailing_binary = None;
    let response = dispatch_request_inner(
        state,
        req,
        &ConnectionContext::full_access(),
        &mut trailing_binary,
    );
    DispatchOutcome {
        response,
        trailing_binary,
    }
}

fn dispatch_request_inner(
    state: &DaemonState,
    req: RpcRequest,
    ctx: &ConnectionContext,
    trailing_binary: &mut Option<Vec<u8>>,
) -> String {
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

    if !ctx.allows(&req.method) {
        return error_json(
            Some(req.id),
            error_code::PERMISSION_DENIED,
            format!("Permission denied for method: {}", req.method),
            DaemonErrorKind::Permission,
            daemon_error_code::PERMISSION_DENIED,
        );
    }

    let id = req.id;
    let params = &req.params;

    match req.method.as_str() {
        "rpc.discover" => ok_json(id, discover_document()),
        "mcsl.daemon.ping" => ok_json(id, json!({ "time": now_ms() })),
        "mcsl.daemon.shutdown.request" => {
            state.audit.record(
                now_ms(),
                &ctx.principal,
                "daemon.shutdown.request",
                None,
                json!({}),
            );
            state.shutdown_tx.send_replace(true);
            ok_json(id, json!({ "accepted": true }))
        }
        "mcsl.event.subscribe" => {
            let event = match get_string(params, "event") {
                Ok(e) => e,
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
            if EventKind::from_method(&event).is_none() {
                return error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    format!("Unknown event: {event}"),
                    DaemonErrorKind::Validation,
                    "INVALID_PARAMS",
                );
            }
            let added = state
                .subscriptions
                .lock()
                .expect("mutex poisoned")
                .subscribe(event.clone());
            ok_json(
                id,
                json!({ "event": event, "subscribed": true, "added": added }),
            )
        }
        "mcsl.event.unsubscribe" => {
            let event = match get_string(params, "event") {
                Ok(e) => e,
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
            let removed = state
                .subscriptions
                .lock()
                .expect("mutex poisoned")
                .unsubscribe(&event);
            ok_json(id, json!({ "event": event, "unsubscribed": removed }))
        }
        "mcsl.runtime.list" => {
            let kind = params
                .get("kind")
                .and_then(|v| serde_json::from_value::<RuntimeKind>(v.clone()).ok());
            ok_json(id, json!({ "runtimes": state.runtimes.list(kind) }))
        }
        "mcsl.runtime.get" => {
            let rid = match get_uuid(params, "runtime_id") {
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
            match state.runtimes.get(rid) {
                Some(rt) => ok_json(id, json!({ "runtime": rt })),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "runtime not found",
                    DaemonErrorKind::NotFound,
                    daemon_error_code::RESOURCE_NOT_FOUND,
                ),
            }
        }
        "mcsl.runtime.detect" => ok_json(id, json!({ "detected": state.runtimes.detect() })),
        "mcsl.runtime.register" => {
            let kind: RuntimeKind = match params
                .get("kind")
                .cloned()
                .ok_or(())
                .and_then(|v| serde_json::from_value(v).map_err(|_| ()))
            {
                Ok(k) => k,
                Err(()) => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "valid runtime kind is required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            let (version, exec_path) = match (
                get_string(params, "version"),
                get_string(params, "executable_path"),
            ) {
                (Ok(v), Ok(p)) => (v, p),
                _ => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "version and executable_path are required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            let rt = state.runtimes.register(kind, version, exec_path);
            ok_json(id, json!({ "runtime": rt }))
        }
        "mcsl.runtime.remove" => {
            let rid = match get_uuid(params, "runtime_id") {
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
            match state.runtimes.remove(rid) {
                Some(rt) => ok_json(id, json!({ "runtime_id": rt.id, "removed": true })),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "runtime not found",
                    DaemonErrorKind::NotFound,
                    daemon_error_code::RESOURCE_NOT_FOUND,
                ),
            }
        }
        "mcsl.runtime.catalog.query" => ok_json(id, json!({ "items": [] })),
        "mcsl.runtime.install.plan" => {
            ok_json(id, json!({ "plan_id": Uuid::new_v4(), "steps": [] }))
        }
        "mcsl.runtime.install.execute" => error_json(
            Some(id),
            error_code::INTERNAL_ERROR,
            "runtime auto-install requires external download provider",
            DaemonErrorKind::Internal,
            "PROVIDER_UNAVAILABLE",
        ),
        "mcsl.runtime.default.get" => {
            let kind: RuntimeKind = match params
                .get("kind")
                .cloned()
                .ok_or(())
                .and_then(|v| serde_json::from_value(v).map_err(|_| ()))
            {
                Ok(k) => k,
                Err(()) => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "valid runtime kind is required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            ok_json(id, json!({ "runtime": state.runtimes.get_default(kind) }))
        }
        "mcsl.runtime.default.set" => {
            let kind: RuntimeKind = match params
                .get("kind")
                .cloned()
                .ok_or(())
                .and_then(|v| serde_json::from_value(v).map_err(|_| ()))
            {
                Ok(k) => k,
                Err(()) => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "valid runtime kind is required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            let rid = match get_uuid(params, "runtime_id") {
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
            match state.runtimes.set_default(kind, rid) {
                Ok(rt) => ok_json(id, json!({ "runtime": rt })),
                Err(msg) => error_json(
                    Some(id),
                    error_code::CONFLICT,
                    msg,
                    DaemonErrorKind::Conflict,
                    daemon_error_code::INVALID_STATE,
                ),
            }
        }
        "mcsl.runtime.binding.get" => {
            let iid = match get_uuid(params, "instance_id") {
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
            ok_json(
                id,
                json!({ "instance_id": iid, "runtime_id": state.runtimes.get_binding(iid) }),
            )
        }
        "mcsl.runtime.binding.set" => {
            let iid = match get_uuid(params, "instance_id") {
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
            let rid = params
                .get("runtime_id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s).ok());
            match state.runtimes.set_binding(iid, rid) {
                Ok(()) => ok_json(id, json!({ "instance_id": iid, "runtime_id": rid })),
                Err(msg) => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    msg,
                    DaemonErrorKind::NotFound,
                    daemon_error_code::RESOURCE_NOT_FOUND,
                ),
            }
        }
        "mcsl.instance.settings.get" => {
            let iid = match get_uuid(params, "instance_id") {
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
            ok_json(
                id,
                json!({ "instance_id": iid, "settings": state.instance_meta.get_settings(iid) }),
            )
        }
        "mcsl.instance.settings.update" => {
            let iid = match get_uuid(params, "instance_id") {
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
            let settings = params.get("settings").cloned().unwrap_or_else(|| json!({}));
            let saved = state.instance_meta.set_settings(iid, settings);
            ok_json(id, json!({ "instance_id": iid, "settings": saved }))
        }
        "mcsl.instance.event-rules.get" => {
            let iid = match get_uuid(params, "instance_id") {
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
            ok_json(
                id,
                json!({ "instance_id": iid, "rules": state.instance_meta.get_event_rules(iid) }),
            )
        }
        "mcsl.instance.event-rules.update" => {
            let iid = match get_uuid(params, "instance_id") {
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
            let rules = params.get("rules").cloned().unwrap_or_else(|| json!([]));
            let saved = state.instance_meta.set_event_rules(iid, rules);
            ok_json(id, json!({ "instance_id": iid, "rules": saved }))
        }
        "mcsl.instance.report.list" => {
            let reports: Vec<Value> = InstanceRepository::list(state.store.as_ref())
                .into_iter()
                .map(|inst| {
                    json!({
                        "instance_id": inst.id,
                        "name": inst.name,
                        "desired_state": inst.desired_state,
                        "observed_state": inst.observed_state,
                        "health_state": inst.health_state,
                    })
                })
                .collect();
            ok_json(id, json!({ "reports": reports }))
        }
        "mcsl.instance.report.get" => {
            let iid = match get_uuid(params, "instance_id") {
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
            match InstanceRepository::get(state.store.as_ref(), iid) {
                Some(inst) => ok_json(
                    id,
                    json!({
                        "instance_id": inst.id,
                        "name": inst.name,
                        "desired_state": inst.desired_state,
                        "observed_state": inst.observed_state,
                        "health_state": inst.health_state,
                        "console_attachable": inst.observed_state.is_console_attachable(),
                        "log_only_after_restart": inst.observed_state.is_log_only_after_restart(),
                    }),
                ),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "instance not found",
                    DaemonErrorKind::NotFound,
                    daemon_error_code::RESOURCE_NOT_FOUND,
                ),
            }
        }
        "mcsl.operation.cancel" => {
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
            let Some(mut op) = OperationRepository::get(state.store.as_ref(), op_id) else {
                return error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "operation not found",
                    DaemonErrorKind::NotFound,
                    daemon_error_code::RESOURCE_NOT_FOUND,
                );
            };
            if op.status.is_terminal() {
                return error_json(
                    Some(id),
                    error_code::CONFLICT,
                    "operation already in terminal state",
                    DaemonErrorKind::Conflict,
                    daemon_error_code::INVALID_STATE,
                );
            }
            let ts = now_ms();
            op.status = OperationStatus::Cancelled;
            op.version += 1;
            op.updated_at_ms = ts;
            op.completed_at_ms = Some(ts);
            match OperationRepository::upsert(state.store.as_ref(), op) {
                Ok(saved) => ok_json(id, json!({ "operation": saved })),
                Err(err) => map_repo_error(id, err),
            }
        }
        "mcsl.extension.frontend.get" => {
            let plugin_id = match get_string(params, "plugin_id") {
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
            match state.extensions.get_frontend_extension(&plugin_id) {
                Some(ext) => ok_json(id, json!({ "extension": ext })),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "frontend extension not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.provider.list" => {
            let kind = params
                .get("kind")
                .and_then(|v| serde_json::from_value::<ProviderKind>(v.clone()).ok());
            ok_json(
                id,
                json!({ "providers": state.extensions.list_providers(kind) }),
            )
        }
        "mcsl.provider.get" => {
            let provider_id = match get_string(params, "id") {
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
            match state.extensions.get_provider(&provider_id) {
                Some(provider) => ok_json(id, json!({ "provider": provider })),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "provider not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.registry.list" => ok_json(id, json!({ "entries": state.extensions.list_registry() })),
        "mcsl.registry.update" => {
            let entry_val = params.get("entry").cloned().unwrap_or(Value::Null);
            let entry: RegistryEntry = match serde_json::from_value(entry_val) {
                Ok(e) => e,
                Err(err) => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        format!("invalid registry entry: {err}"),
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            if let Err(err) = entry.manifest.validate() {
                return error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    err.to_string(),
                    DaemonErrorKind::Validation,
                    "INVALID_MANIFEST",
                );
            }
            let saved = state.extensions.upsert_registry_entry(entry);
            ok_json(id, json!({ "entry": saved }))
        }
        "mcsl.download.list" => {
            ok_json(id, json!({ "downloads": state.workflows.list_downloads() }))
        }
        "mcsl.download.create" => {
            let url = match get_string(params, "url") {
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
            let destination = get_string(params, "destination")
                .unwrap_or_else(|_| "downloads/artifact.bin".into());
            if let Some(fs_root) = state.data_fs.as_ref()
                && let Err(err) = fs_root.resolve(&destination)
            {
                return map_fs_error(id, err);
            }
            let task = state.workflows.create_download(url, destination);
            state.workflows.save_to_store(state.store.as_ref());
            if let Some(fs_root) = state.data_fs.clone() {
                state
                    .workflows
                    .spawn_download(task.clone(), fs_root, Arc::clone(&state.store));
            }
            ok_json(id, json!({ "download": task }))
        }
        "mcsl.download.cancel" => {
            let tid = match get_uuid(params, "id") {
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
            match state.workflows.cancel_download(tid) {
                Some(task) => {
                    state.workflows.save_to_store(state.store.as_ref());
                    ok_json(id, json!({ "download": task }))
                }
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "download task not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.download.retry" => {
            let tid = match get_uuid(params, "id") {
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
            match state.workflows.retry_download(tid) {
                Some(task) => {
                    state.workflows.save_to_store(state.store.as_ref());
                    if let Some(fs_root) = state.data_fs.clone() {
                        state.workflows.spawn_download(
                            task.clone(),
                            fs_root,
                            Arc::clone(&state.store),
                        );
                    }
                    ok_json(id, json!({ "download": task }))
                }
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "download task not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.provisioning.resolve" => {
            let source = get_string(params, "source").unwrap_or_else(|_| "fastmirror".into());
            let version = get_string(params, "version").unwrap_or_else(|_| "latest".into());
            let download_url = get_string(params, "download_url").ok();
            let destination = get_string(params, "destination").ok();
            let plan =
                state
                    .workflows
                    .resolve_provisioning(source, version, download_url, destination);
            state.workflows.save_to_store(state.store.as_ref());
            ok_json(id, json!({ "plan": plan }))
        }
        "mcsl.provisioning.get" => {
            let pid = match get_uuid(params, "id") {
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
            match state.workflows.get_provisioning(pid) {
                Some(plan) => ok_json(id, json!({ "plan": plan })),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "provisioning plan not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.provisioning.execute" => {
            let pid = match get_uuid(params, "id") {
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
            match state.workflows.execute_provisioning(
                pid,
                state.data_fs.as_ref(),
                Arc::clone(&state.store),
            ) {
                Some(plan) => ok_json(id, json!({ "plan": plan })),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "provisioning plan not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.backup.list" => {
            let instance_id = params
                .get("instance_id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s).ok());
            ok_json(
                id,
                json!({ "backups": state.workflows.list_backups(instance_id) }),
            )
        }
        "mcsl.backup.create" => {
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
            let label = get_string(params, "label").unwrap_or_else(|_| "manual".into());
            match state
                .workflows
                .create_backup(instance_id, label, state.data_root.as_deref())
            {
                Ok(backup) => {
                    state.workflows.save_to_store(state.store.as_ref());
                    state.webhooks.dispatch_event(
                        "backup.completed",
                        json!({
                            "backup_id": backup.id,
                            "instance_id": backup.instance_id,
                            "size_bytes": backup.size_bytes,
                        }),
                    );
                    ok_json(id, json!({ "backup": backup }))
                }
                Err(msg) => error_json(
                    Some(id),
                    error_code::INTERNAL_ERROR,
                    msg,
                    DaemonErrorKind::Internal,
                    "BACKUP_FAILED",
                ),
            }
        }
        "mcsl.backup.delete" => {
            let bid = match get_uuid(params, "id") {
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
            match state.workflows.delete_backup(bid) {
                Some(removed) => {
                    state.workflows.save_to_store(state.store.as_ref());
                    ok_json(id, json!({ "id": removed.id, "deleted": true }))
                }
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "backup not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.backup.prune" => {
            let instance_id = params
                .get("instance_id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s).ok());
            let keep = params
                .get("keep_latest")
                .and_then(Value::as_u64)
                .unwrap_or(5) as usize;
            let removed = state.workflows.prune_backups(instance_id, keep);
            state.workflows.save_to_store(state.store.as_ref());
            ok_json(id, json!({ "removed": removed }))
        }
        "mcsl.backup.restore.plan" => {
            let bid = match get_uuid(params, "backup_id") {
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
            match state.workflows.plan_restore(bid) {
                Some(plan) => ok_json(id, json!({ "plan": plan })),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "backup not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.backup.restore.confirm" => {
            let pid = match get_uuid(params, "plan_id") {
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
            let token = match get_string(params, "confirm_token") {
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
            match state.workflows.confirm_restore(pid, &token) {
                Ok(plan) => ok_json(id, json!({ "plan": plan })),
                Err(msg) => error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    msg,
                    DaemonErrorKind::Conflict,
                    "RESTORE_CONFIRM_FAILED",
                ),
            }
        }
        "mcsl.backup.restore.execute" => {
            let pid = match get_uuid(params, "plan_id") {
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
            match state
                .workflows
                .execute_restore(pid, state.data_root.as_deref())
            {
                Ok(plan) => {
                    state.workflows.save_to_store(state.store.as_ref());
                    ok_json(id, json!({ "plan": plan }))
                }
                Err(msg) => error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    msg,
                    DaemonErrorKind::Conflict,
                    "RESTORE_NOT_CONFIRMED",
                ),
            }
        }
        "mcsl.schedule.list" => {
            let instance_id = params
                .get("instance_id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s).ok());
            ok_json(
                id,
                json!({ "schedules": state.workflows.list_schedules(instance_id) }),
            )
        }
        "mcsl.schedule.get" => {
            let sid = match get_uuid(params, "id") {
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
            match state.workflows.get_schedule(sid) {
                Some(rec) => ok_json(id, json!({ "schedule": rec })),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "schedule not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.schedule.create" => {
            let instance_id = params
                .get("instance_id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s).ok());
            let name = match get_string(params, "name") {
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
            let cron = match get_string(params, "cron") {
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
            let action = get_string(params, "action").unwrap_or_else(|_| "backup".into());
            let enabled = params
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            match state
                .workflows
                .create_schedule(instance_id, name, cron, action, enabled)
            {
                Ok(rec) => {
                    state.workflows.save_to_store(state.store.as_ref());
                    ok_json(id, json!({ "schedule": rec }))
                }
                Err(msg) => error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    msg,
                    DaemonErrorKind::Validation,
                    "INVALID_CRON",
                ),
            }
        }
        "mcsl.schedule.update" => {
            let sid = match get_uuid(params, "id") {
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
            let name = get_string(params, "name").ok();
            let cron = get_string(params, "cron").ok();
            let action = get_string(params, "action").ok();
            match state.workflows.update_schedule(sid, name, cron, action) {
                Ok(Some(rec)) => {
                    state.workflows.save_to_store(state.store.as_ref());
                    ok_json(id, json!({ "schedule": rec }))
                }
                Ok(None) => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "schedule not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
                Err(msg) => error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    msg,
                    DaemonErrorKind::Validation,
                    "INVALID_CRON",
                ),
            }
        }
        "mcsl.schedule.enable" => {
            let sid = match get_uuid(params, "id") {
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
            let enabled = params
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            match state.workflows.enable_schedule(sid, enabled) {
                Some(rec) => {
                    state.workflows.save_to_store(state.store.as_ref());
                    ok_json(id, json!({ "schedule": rec }))
                }
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "schedule not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.schedule.delete" => {
            let sid = match get_uuid(params, "id") {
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
            match state.workflows.delete_schedule(sid) {
                Some(removed) => {
                    state.workflows.save_to_store(state.store.as_ref());
                    ok_json(id, json!({ "id": removed.id, "deleted": true }))
                }
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "schedule not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.schedule.trigger" => {
            let sid = match get_uuid(params, "id") {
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
            match state.workflows.trigger_schedule(sid) {
                Some(rec) => {
                    execute_schedule_action(state, &rec.action, rec.instance_id, &rec.name);
                    state.workflows.save_to_store(state.store.as_ref());
                    ok_json(id, json!({ "schedule": rec, "triggered": true }))
                }
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "schedule not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.automation.get" => {
            let aid = match get_uuid(params, "id") {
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
            match state.workflows.get_automation(aid) {
                Some(rule) => ok_json(id, json!({ "automation": rule })),
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "automation rule not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.automation.validate" => {
            let definition = params.get("definition").unwrap_or(&Value::Null);
            match crate::workflows::WorkflowStore::validate_automation(definition) {
                Ok(()) => ok_json(id, json!({ "valid": true })),
                Err(msg) => ok_json(id, json!({ "valid": false, "error": msg })),
            }
        }
        "mcsl.automation.test" => {
            let definition = params.get("definition").unwrap_or(&Value::Null);
            ok_json(
                id,
                crate::workflows::WorkflowStore::test_summary(definition),
            )
        }
        "mcsl.automation.apply" => {
            let aid = params
                .get("id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s).ok());
            let instance_id = params
                .get("instance_id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s).ok());
            let name = get_string(params, "name").unwrap_or_else(|_| "automation".into());
            let definition = params
                .get("definition")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if let Err(msg) = crate::workflows::WorkflowStore::validate_automation(&definition) {
                return error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    msg,
                    DaemonErrorKind::Validation,
                    "INVALID_AUTOMATION",
                );
            }
            let enabled = params
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let rule =
                state
                    .workflows
                    .apply_automation(aid, instance_id, name, definition, enabled);
            let intent = state.workflows.create_intent(rule.id);
            state.workflows.save_to_store(state.store.as_ref());
            ok_json(id, json!({ "automation": rule, "intent": intent }))
        }
        "mcsl.automation.enable" => {
            let aid = match get_uuid(params, "id") {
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
            let enabled = params
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            match state.workflows.enable_automation(aid, enabled) {
                Some(rule) => {
                    state.workflows.save_to_store(state.store.as_ref());
                    ok_json(id, json!({ "automation": rule }))
                }
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "automation rule not found",
                    DaemonErrorKind::NotFound,
                    "NOT_FOUND",
                ),
            }
        }
        "mcsl.automation.intent.confirm" => {
            let iid = match get_uuid(params, "intent_id") {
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
            let token = match get_string(params, "confirm_token") {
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
            match state.workflows.confirm_intent(iid, &token) {
                Ok(intent) => ok_json(id, json!({ "intent": intent })),
                Err(msg) => error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    msg,
                    DaemonErrorKind::Conflict,
                    "INTENT_CONFIRM_FAILED",
                ),
            }
        }
        "mcsl.automation.intent.execute" => {
            let iid = match get_uuid(params, "intent_id") {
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
            match state.workflows.execute_intent(iid) {
                Ok(intent) => {
                    if let Some(rule) = state.workflows.get_automation(intent.rule_id) {
                        if let Some(actions) =
                            rule.definition.get("actions").and_then(Value::as_array)
                        {
                            for act in actions.iter().filter_map(Value::as_str) {
                                execute_schedule_action(state, act, rule.instance_id, &rule.name);
                            }
                        }
                    }
                    state.workflows.save_to_store(state.store.as_ref());
                    ok_json(id, json!({ "intent": intent }))
                }
                Err(msg) => error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    msg,
                    DaemonErrorKind::Conflict,
                    "INTENT_NOT_CONFIRMED",
                ),
            }
        }
        "mcsl.hook.list" => ok_json(id, json!({ "hooks": HOOK_POINTS })),
        "mcsl.webhook.list" => ok_json(id, json!({ "webhooks": state.webhooks.list() })),
        "mcsl.webhook.upsert" => {
            let url = match get_string(params, "url") {
                Ok(u) => u,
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
            let wid = params
                .get("id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s).ok())
                .unwrap_or_else(Uuid::new_v4);
            let events: Vec<String> = params
                .get("events")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let enabled = params
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let saved = state.webhooks.upsert(WebhookRecord {
                id: wid,
                url,
                events,
                enabled,
            });
            let _ = state
                .store
                .set_kv("webhooks", &state.webhooks.export_json());
            ok_json(id, json!({ "webhook": saved }))
        }
        "mcsl.webhook.delete" => {
            let wid = match get_uuid(params, "id") {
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
            match state.webhooks.delete(wid) {
                Some(removed) => {
                    let _ = state
                        .store
                        .set_kv("webhooks", &state.webhooks.export_json());
                    ok_json(id, json!({ "id": removed.id, "deleted": true }))
                }
                None => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    "webhook not found",
                    DaemonErrorKind::NotFound,
                    daemon_error_code::RESOURCE_NOT_FOUND,
                ),
            }
        }
        "mcsl.audit.query" => {
            let action = params.get("action").and_then(Value::as_str);
            let limit = params
                .get("limit")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(50);
            ok_json(id, json!({ "entries": state.audit.query(action, limit) }))
        }
        "mcsl.monitoring.current.get" => {
            let ts = now_ms();
            let uptime = (ts - state.start_timestamp_ms).max(0);
            let count = InstanceRepository::list(state.store.as_ref()).len();
            let snap = state.monitor.sample(ts, uptime, count);
            ok_json(id, json!(snap))
        }
        "mcsl.monitoring.query" => {
            let since_ms = params.get("since_ms").and_then(Value::as_i64);
            let limit = params
                .get("limit")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(60);
            let mut samples = state.monitor.query(since_ms, limit);
            if samples.is_empty() {
                let ts = now_ms();
                let uptime = (ts - state.start_timestamp_ms).max(0);
                let count = InstanceRepository::list(state.store.as_ref()).len();
                samples.push(state.monitor.sample(ts, uptime, count));
            }
            ok_json(id, json!({ "samples": samples }))
        }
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
        "mcsl.auth.permissions.get" => ok_json(id, json!({ "permissions": ctx.permissions })),
        "mcsl.auth.token.issue" => {
            let permissions: Vec<String> = params
                .get("permissions")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                })
                .unwrap_or_else(|| ctx.permissions.clone());
            // Enforce non-escalation: callers cannot mint permissions they do not hold.
            if let Some(forbidden) = permissions.iter().find(|p| !ctx.allows(p)) {
                return error_json(
                    Some(id),
                    error_code::PERMISSION_DENIED,
                    format!("Cannot issue token with unheld permission: {forbidden}"),
                    DaemonErrorKind::Permission,
                    daemon_error_code::PERMISSION_DENIED,
                );
            }
            let ttl_ms = params
                .get("ttl_ms")
                .and_then(Value::as_i64)
                .unwrap_or(3_600_000);
            let record = state.auth.issue(permissions, ttl_ms, now_ms());
            ok_json(
                id,
                json!({
                    "token": record.token,
                    "permissions": record.permissions,
                    "expires_at_ms": record.expires_at_ms,
                }),
            )
        }
        "mcsl.event.replay" => {
            let event_kind = params
                .get("event")
                .and_then(Value::as_str)
                .and_then(EventKind::from_method);
            let after_seq = params
                .get("after_sequence")
                .and_then(Value::as_i64)
                .or_else(|| {
                    params
                        .get("after_cursor")
                        .and_then(Value::as_str)
                        .and_then(parse_cursor)
                })
                .unwrap_or(0);
            let limit = params
                .get("limit")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(100);
            let replay = state.events.replay(event_kind, after_seq, limit);
            ok_json(id, serde_json::to_value(replay).unwrap_or(Value::Null))
        }
        "mcsl.directory.list" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let rel = params.get("path").and_then(Value::as_str).unwrap_or(".");
            let target = match scoped.resolve(rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            match fs::read_dir(&target) {
                Ok(entries) => {
                    let mut list = Vec::new();
                    for entry in entries.flatten() {
                        if let Ok(meta) = entry.metadata() {
                            list.push(json!({
                                "name": entry.file_name().to_string_lossy(),
                                "is_dir": meta.is_dir(),
                                "size": meta.len(),
                            }));
                        }
                    }
                    ok_json(id, json!({ "entries": list }))
                }
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.directory.create" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let rel = match get_string(params, "path") {
                Ok(p) => p,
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
            let target = match scoped.resolve(&rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            match fs::create_dir_all(&target) {
                Ok(()) => ok_json(id, json!({ "created": true, "path": rel })),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.directory.copy" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let (src_rel, dst_rel) = match (
                get_string(params, "source"),
                get_string(params, "destination"),
            ) {
                (Ok(s), Ok(d)) => (s, d),
                _ => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "source and destination strings are required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            let src = match scoped.resolve(&src_rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            let dst = match scoped.resolve(&dst_rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            match copy_dir_recursive(&src, &dst) {
                Ok(files) => ok_json(
                    id,
                    json!({ "copied": true, "source": src_rel, "destination": dst_rel, "files": files }),
                ),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.directory.move" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let (src_rel, dst_rel) = match (
                get_string(params, "source"),
                get_string(params, "destination"),
            ) {
                (Ok(s), Ok(d)) => (s, d),
                _ => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "source and destination strings are required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            let src = match scoped.resolve(&src_rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            let dst = match scoped.resolve(&dst_rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            if let Some(parent) = dst.parent()
                && let Err(err) = fs::create_dir_all(parent)
            {
                return map_fs_error(id, ScopedFsError::Io(err));
            }
            match fs::rename(&src, &dst) {
                Ok(()) => ok_json(
                    id,
                    json!({ "moved": true, "source": src_rel, "destination": dst_rel }),
                ),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.directory.info.get" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let rel = match get_string(params, "path") {
                Ok(p) => p,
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
            let target = match scoped.resolve(&rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            match fs::metadata(&target) {
                Ok(meta) if meta.is_dir() => ok_json(id, json!({ "path": rel, "is_dir": true })),
                Ok(_) => error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    "path is not a directory",
                    DaemonErrorKind::Validation,
                    "INVALID_PARAMS",
                ),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.directory.delete" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let rel = match get_string(params, "path") {
                Ok(p) => p,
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
            let target = match scoped.resolve(&rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            if target == scoped.root() {
                return error_json(
                    Some(id),
                    error_code::INVALID_PARAMS,
                    "cannot delete scoped root directory",
                    DaemonErrorKind::Permission,
                    daemon_error_code::PATH_OUT_OF_BOUNDARY,
                );
            }
            match fs::remove_dir_all(&target) {
                Ok(()) => ok_json(id, json!({ "deleted": true, "path": rel })),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.directory.rename" | "mcsl.file.rename" | "mcsl.file.move" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let (src_rel, dst_rel) = match (
                get_string(params, "source"),
                get_string(params, "destination"),
            ) {
                (Ok(s), Ok(d)) => (s, d),
                _ => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "source and destination strings are required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            let src = match scoped.resolve(&src_rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            let dst = match scoped.resolve(&dst_rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            if let Some(parent) = dst.parent()
                && let Err(err) = fs::create_dir_all(parent)
            {
                return map_fs_error(id, ScopedFsError::Io(err));
            }
            match fs::rename(&src, &dst) {
                Ok(()) => ok_json(id, json!({ "source": src_rel, "destination": dst_rel })),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.file.copy" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let (src_rel, dst_rel) = match (
                get_string(params, "source"),
                get_string(params, "destination"),
            ) {
                (Ok(s), Ok(d)) => (s, d),
                _ => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "source and destination strings are required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            let src = match scoped.resolve(&src_rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            let dst = match scoped.resolve(&dst_rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            if let Some(parent) = dst.parent()
                && let Err(err) = fs::create_dir_all(parent)
            {
                return map_fs_error(id, ScopedFsError::Io(err));
            }
            match fs::copy(&src, &dst) {
                Ok(bytes) => ok_json(
                    id,
                    json!({ "source": src_rel, "destination": dst_rel, "bytes_copied": bytes }),
                ),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.file.info.get" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let rel = match get_string(params, "path") {
                Ok(p) => p,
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
            let target = match scoped.resolve(&rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            match fs::metadata(&target) {
                Ok(meta) => ok_json(
                    id,
                    json!({
                        "path": rel,
                        "is_dir": meta.is_dir(),
                        "is_file": meta.is_file(),
                        "size": meta.len(),
                    }),
                ),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.file.read" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let rel = match get_string(params, "path") {
                Ok(p) => p,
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
            let target = match scoped.resolve(&rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            match fs::read_to_string(&target) {
                Ok(content) => ok_json(id, json!({ "path": rel, "content": content })),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.file.write" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let (rel, content) = match (
                get_string(params, "path"),
                params.get("content").and_then(Value::as_str),
            ) {
                (Ok(p), Some(c)) => (p, c),
                _ => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "path and content strings are required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            let target = match scoped.resolve(&rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            if let Some(parent) = target.parent()
                && let Err(err) = fs::create_dir_all(parent)
            {
                return map_fs_error(id, ScopedFsError::Io(err));
            }
            match fs::write(&target, content) {
                Ok(()) => ok_json(id, json!({ "path": rel, "bytes_written": content.len() })),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.file.delete" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let rel = match get_string(params, "path") {
                Ok(p) => p,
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
            let target = match scoped.resolve(&rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            match fs::remove_file(&target) {
                Ok(()) => ok_json(id, json!({ "deleted": true, "path": rel })),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.file.upload.open" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let rel = match get_string(params, "path") {
                Ok(p) => p,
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
            let target = match scoped.resolve(&rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            let max_chunk = params
                .get("max_chunk_size")
                .and_then(Value::as_u64)
                .map(|v| v as usize);
            match state.uploads.open_upload(target, max_chunk) {
                Ok((session_id, max_chunk_size)) => ok_json(
                    id,
                    json!({
                        "session_id": session_id,
                        "max_chunk_size": max_chunk_size,
                        "path": rel,
                    }),
                ),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.file.upload.close" => {
            let session_id = match get_uuid(params, "session_id") {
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
            match state.uploads.close_upload(session_id) {
                Ok(bytes_received) => ok_json(
                    id,
                    json!({
                        "session_id": session_id,
                        "committed": true,
                        "bytes_received": bytes_received,
                    }),
                ),
                Err(msg) => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    msg,
                    DaemonErrorKind::NotFound,
                    daemon_error_code::SESSION_NOT_FOUND,
                ),
            }
        }
        "mcsl.file.upload.cancel" => {
            let session_id = match get_uuid(params, "session_id") {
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
            let cancelled = state.uploads.cancel_upload(session_id);
            ok_json(
                id,
                json!({
                    "session_id": session_id,
                    "cancelled": cancelled,
                }),
            )
        }
        "mcsl.file.download.open" => {
            let scoped = match require_fs(state, &id) {
                Ok(fs) => fs,
                Err(resp) => return resp,
            };
            let rel = match get_string(params, "path") {
                Ok(p) => p,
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
            let target = match scoped.resolve(&rel) {
                Ok(p) => p,
                Err(err) => return map_fs_error(id, err),
            };
            let max_chunk = params
                .get("max_chunk_size")
                .and_then(Value::as_u64)
                .map(|v| v as usize);
            match state.uploads.open_download(target, max_chunk) {
                Ok((session_id, total_size, max_chunk_size)) => ok_json(
                    id,
                    json!({
                        "session_id": session_id,
                        "size": total_size,
                        "max_chunk_size": max_chunk_size,
                        "path": rel,
                    }),
                ),
                Err(err) => map_fs_error(id, ScopedFsError::Io(err)),
            }
        }
        "mcsl.file.download.read" => {
            let session_id = match get_uuid(params, "session_id") {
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
            let offset = params.get("offset").and_then(Value::as_u64).unwrap_or(0);
            let length = params
                .get("length")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(mcsl_protocol::frame::DEFAULT_MAX_CHUNK_SIZE);
            match state
                .uploads
                .read_download_chunk(session_id, offset, length)
            {
                Ok((chunk_len, is_final, frame)) => {
                    *trailing_binary = Some(frame);
                    ok_json(
                        id,
                        json!({
                            "session_id": session_id,
                            "offset": offset,
                            "length": chunk_len,
                            "is_final": is_final,
                        }),
                    )
                }
                Err(msg) => error_json(
                    Some(id),
                    error_code::NOT_FOUND,
                    msg,
                    DaemonErrorKind::NotFound,
                    daemon_error_code::SESSION_NOT_FOUND,
                ),
            }
        }
        "mcsl.file.download.close" => {
            let session_id = match get_uuid(params, "session_id") {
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
            let closed = state.uploads.close_download(session_id);
            ok_json(
                id,
                json!({
                    "session_id": session_id,
                    "closed": closed,
                }),
            )
        }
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
                Ok(saved) => {
                    state.events.publish(
                        EventKind::InstanceCatalogChanged,
                        now_ms(),
                        WireField::Missing,
                        WireField::Present(json!({
                            "version": saved.version,
                            "operation": "upsert",
                            "instance_id": saved.id,
                            "snapshot": saved,
                        })),
                    );
                    state.webhooks.dispatch_event(
                        "instance.created",
                        json!({ "instance_id": saved.id, "name": saved.name }),
                    );
                    ok_json(id, json!({ "instance": saved }))
                }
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
                Ok(removed) => {
                    state.events.publish(
                        EventKind::InstanceCatalogChanged,
                        now_ms(),
                        WireField::Missing,
                        WireField::Present(json!({
                            "version": removed.version,
                            "operation": "remove",
                            "instance_id": removed.id,
                        })),
                    );
                    state
                        .webhooks
                        .dispatch_event("instance.removed", json!({ "instance_id": removed.id }));
                    ok_json(id, json!({ "instance_id": removed.id }))
                }
                Err(err) => map_repo_error(id, err),
            }
        }
        "mcsl.instance.start" => {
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
            let program = match get_string(params, "program") {
                Ok(p) => p,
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
            let args: Vec<String> = params
                .get("args")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let cwd = params.get("cwd").and_then(Value::as_str);
            match state
                .processes
                .start(instance_id, &program, &args, cwd, now_ms)
            {
                Ok(snap) => {
                    if let Some(mut inst) =
                        InstanceRepository::get(state.store.as_ref(), instance_id)
                    {
                        let expected = inst.version;
                        inst.desired_state = DesiredState::Running;
                        inst.observed_state = snap.observed_state;
                        inst.updated_at_ms = now_ms();
                        let _ =
                            InstanceRepository::update_cas(state.store.as_ref(), expected, inst);
                    }
                    state.webhooks.dispatch_event(
                        "instance.started",
                        json!({ "instance_id": snap.instance_id, "pid": snap.pid }),
                    );
                    ok_json(
                        id,
                        json!({
                            "instance_id": snap.instance_id,
                            "pid": snap.pid,
                            "observed_state": snap.observed_state,
                            "console_attachable": snap.console_attachable,
                            "log_only_after_restart": snap.log_only_after_restart,
                        }),
                    )
                }
                Err(err) => map_process_error(id, err),
            }
        }
        "mcsl.instance.stop" | "mcsl.instance.halt" => {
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
            let result = if req.method == "mcsl.instance.halt" {
                state.processes.halt(instance_id)
            } else {
                state.processes.stop(instance_id)
            };
            match result {
                Ok(snap) => {
                    if let Some(mut inst) =
                        InstanceRepository::get(state.store.as_ref(), instance_id)
                    {
                        let expected = inst.version;
                        inst.desired_state = DesiredState::Stopped;
                        inst.observed_state = snap.observed_state;
                        inst.updated_at_ms = now_ms();
                        let _ =
                            InstanceRepository::update_cas(state.store.as_ref(), expected, inst);
                    }
                    state.webhooks.dispatch_event(
                        "instance.stopped",
                        json!({ "instance_id": snap.instance_id }),
                    );
                    ok_json(
                        id,
                        json!({
                            "instance_id": snap.instance_id,
                            "observed_state": snap.observed_state,
                        }),
                    )
                }
                Err(err) => map_process_error(id, err),
            }
        }
        "mcsl.instance.restart" => {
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
            let program = match get_string(params, "program") {
                Ok(p) => p,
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
            let _ = state.processes.stop(instance_id);
            let args: Vec<String> = params
                .get("args")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            match state
                .processes
                .start(instance_id, &program, &args, None, now_ms)
            {
                Ok(snap) => ok_json(
                    id,
                    json!({
                        "instance_id": snap.instance_id,
                        "pid": snap.pid,
                        "observed_state": snap.observed_state,
                    }),
                ),
                Err(err) => map_process_error(id, err),
            }
        }
        "mcsl.instance.process.get" => {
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
            let snap = state.processes.status(instance_id);
            ok_json(
                id,
                json!({
                    "instance_id": snap.instance_id,
                    "pid": snap.pid,
                    "observed_state": snap.observed_state,
                    "console_attachable": snap.console_attachable,
                    "log_only_after_restart": snap.log_only_after_restart,
                    "exit_code": snap.exit_code,
                }),
            )
        }
        "mcsl.instance.command.send" => {
            let (instance_id, command) = match (
                get_uuid(params, "instance_id"),
                get_string(params, "command"),
            ) {
                (Ok(i), Ok(c)) => (i, c),
                _ => {
                    return error_json(
                        Some(id),
                        error_code::INVALID_PARAMS,
                        "instance_id and command are required",
                        DaemonErrorKind::Validation,
                        "INVALID_PARAMS",
                    );
                }
            };
            match state.processes.send_command(instance_id, &command) {
                Ok(()) => ok_json(id, json!({ "sent": true })),
                Err(err) => map_process_error(id, err),
            }
        }
        "mcsl.instance.log.get" => {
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
            let limit = params
                .get("limit")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(100);
            ok_json(
                id,
                json!({
                    "instance_id": instance_id,
                    "lines": state.processes.get_logs(instance_id, limit),
                }),
            )
        }
        "mcsl.instance.console.open" => {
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
            let cols = params.get("cols").and_then(Value::as_u64).unwrap_or(80) as u16;
            let rows = params.get("rows").and_then(Value::as_u64).unwrap_or(24) as u16;
            match state.processes.open_console(instance_id, cols, rows) {
                Ok(s) => ok_json(
                    id,
                    json!({
                        "session_id": s.session_id,
                        "instance_id": s.instance_id,
                        "cols": s.cols,
                        "rows": s.rows,
                    }),
                ),
                Err(err) => map_process_error(id, err),
            }
        }
        "mcsl.instance.console.resize" => {
            let session_id = match get_uuid(params, "session_id") {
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
            let cols = params.get("cols").and_then(Value::as_u64).unwrap_or(80) as u16;
            let rows = params.get("rows").and_then(Value::as_u64).unwrap_or(24) as u16;
            match state.processes.resize_console(session_id, cols, rows) {
                Ok(s) => ok_json(
                    id,
                    json!({
                        "session_id": s.session_id,
                        "cols": s.cols,
                        "rows": s.rows,
                    }),
                ),
                Err(err) => map_process_error(id, err),
            }
        }
        "mcsl.instance.console.close" => {
            let session_id = match get_uuid(params, "session_id") {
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
            ok_json(
                id,
                json!({ "session_id": session_id, "closed": state.processes.close_console(session_id) }),
            )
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

    #[test]
    fn handles_scoped_fs_rpcs_and_event_replay() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("mcsl_daemon_fs_{nanos}"));
        fs::create_dir_all(&root).unwrap();

        let state = DaemonState::new().with_data_root(&root).unwrap();

        let written: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"f1","method":"mcsl.file.write","params":{"path":"server.properties","content":"motd=MCSL"}}"#,
        ))
        .unwrap();
        assert_eq!(written["result"]["bytes_written"], 9);

        let read: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"f2","method":"mcsl.file.read","params":{"path":"server.properties"}}"#,
        ))
        .unwrap();
        assert_eq!(read["result"]["content"], "motd=MCSL");

        let traversal: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"f3","method":"mcsl.file.read","params":{"path":"../etc/passwd"}}"#,
        ))
        .unwrap();
        assert_eq!(
            traversal["error"]["data"]["daemon_error_code"],
            daemon_error_code::PATH_OUT_OF_BOUNDARY
        );

        let _ = dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"e1","method":"mcsl.instance.create","params":{"name":"lobby"}}"#,
        );
        let replay: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"e2","method":"mcsl.event.replay","params":{"event":"mcsl.event.instance.catalog.changed","after_sequence":0}}"#,
        ))
        .unwrap();
        assert_eq!(replay["result"]["events"].as_array().unwrap().len(), 1);
        assert_eq!(replay["result"]["gap_detected"], false);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn enforces_rbac_permissions_and_prevents_escalation() {
        let state = DaemonState::new();
        let restricted = ConnectionContext::from_permissions(
            "limited",
            vec![
                "mcsl.daemon.ping".to_owned(),
                "mcsl.auth.token.issue".to_owned(),
            ],
        );

        let allowed: Value = serde_json::from_str(
            &dispatch_text_with_context(
                &state,
                r#"{"jsonrpc":"2.0","id":"a1","method":"mcsl.daemon.ping","params":{}}"#,
                &restricted,
            )
            .response,
        )
        .unwrap();
        assert!(allowed["result"]["time"].as_i64().unwrap() > 0);

        let denied: Value = serde_json::from_str(
            &dispatch_text_with_context(
                &state,
                r#"{"jsonrpc":"2.0","id":"a2","method":"mcsl.file.delete","params":{"path":"a.txt"}}"#,
                &restricted,
            )
            .response,
        )
        .unwrap();
        assert_eq!(denied["error"]["code"], error_code::PERMISSION_DENIED);
        assert_eq!(
            denied["error"]["data"]["daemon_error_code"],
            daemon_error_code::PERMISSION_DENIED
        );

        let escalated: Value = serde_json::from_str(
            &dispatch_text_with_context(
                &state,
                r#"{"jsonrpc":"2.0","id":"a3","method":"mcsl.auth.token.issue","params":{"permissions":["*"]}}"#,
                &restricted,
            )
            .response,
        )
        .unwrap();
        assert_eq!(escalated["error"]["code"], error_code::PERMISSION_DENIED);
    }

    #[test]
    fn handles_providers_registry_and_frontend_extensions() {
        let state = DaemonState::new();
        let providers: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"p1","method":"mcsl.provider.list","params":{}}"#,
        ))
        .unwrap();
        assert_eq!(
            providers["result"]["providers"].as_array().unwrap().len(),
            5
        );

        let one: Value = serde_json::from_str(
            &dispatch_text(
                &state,
                r#"{"jsonrpc":"2.0","id":"p2","method":"mcsl.provider.get","params":{"id":"fastmirror"}}"#,
            ),
        )
        .unwrap();
        assert_eq!(one["result"]["provider"]["display_name"], "FastMirror");

        let upserted: Value = serde_json::from_str(
            &dispatch_text(
                &state,
                r#"{"jsonrpc":"2.0","id":"r1","method":"mcsl.registry.update","params":{"entry":{"manifest":{"id":"mcsl.demo","name":"Demo","version":"1.0.0","protocol_version":"2.0.0"},"download_url":"https://example.invalid/demo.zip","sha256":"abc","verified":true,"categories":["utility"]}}}"#,
            ),
        )
        .unwrap();
        assert_eq!(upserted["result"]["entry"]["manifest"]["id"], "mcsl.demo");

        let list: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"r2","method":"mcsl.registry.list","params":{}}"#,
        ))
        .unwrap();
        assert_eq!(list["result"]["entries"].as_array().unwrap().len(), 1);

        state
            .extensions
            .register_frontend_extension(mcsl_plugin_sdk::FrontendExtension {
                plugin_id: "mcsl.demo".into(),
                title: "Demo Ext".into(),
                entry_url: "https://example.invalid/ext.js".into(),
                mount: mcsl_plugin_sdk::ExtensionMount::Page,
                version: "1.0.0".into(),
                integrity: None,
            });
        let ext: Value = serde_json::from_str(
            &dispatch_text(
                &state,
                r#"{"jsonrpc":"2.0","id":"e1","method":"mcsl.extension.frontend.get","params":{"plugin_id":"mcsl.demo"}}"#,
            ),
        )
        .unwrap();
        assert_eq!(ext["result"]["extension"]["title"], "Demo Ext");
    }

    #[test]
    fn handles_all_workflow_domains() {
        let state = DaemonState::new();
        let inst_id = Uuid::new_v4();

        // Downloads
        let dl: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"d1","method":"mcsl.download.create","params":{"url":"https://example.invalid/core.jar","destination":"server.jar"}}"#,
        ))
        .unwrap();
        let dl_id = dl["result"]["download"]["id"].as_str().unwrap();
        let dl_cancel: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"d2","method":"mcsl.download.cancel","params":{{"id":"{dl_id}"}}}}"#
            ),
        ))
        .unwrap();
        assert_eq!(dl_cancel["result"]["download"]["status"], "cancelled");
        let dl_retry: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"d3","method":"mcsl.download.retry","params":{{"id":"{dl_id}"}}}}"#
            ),
        ))
        .unwrap();
        assert_eq!(dl_retry["result"]["download"]["retries"], 1);

        // Provisioning
        let prov: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"p1","method":"mcsl.provisioning.resolve","params":{"source":"fastmirror","version":"1.21.4"}}"#,
        ))
        .unwrap();
        let prov_id = prov["result"]["plan"]["id"].as_str().unwrap();
        let prov_exec: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"p2","method":"mcsl.provisioning.execute","params":{{"id":"{prov_id}"}}}}"#
            ),
        ))
        .unwrap();
        assert_eq!(prov_exec["result"]["plan"]["status"], "completed");

        // Backup + Restore confirm/execute safety gate
        let bk: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"b1","method":"mcsl.backup.create","params":{{"instance_id":"{inst_id}","label":"pre-upgrade"}}}}"#
            ),
        ))
        .unwrap();
        let bk_id = bk["result"]["backup"]["id"].as_str().unwrap();
        let rp: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"b2","method":"mcsl.backup.restore.plan","params":{{"backup_id":"{bk_id}"}}}}"#
            ),
        ))
        .unwrap();
        let rp_id = rp["result"]["plan"]["id"].as_str().unwrap();
        let token = rp["result"]["plan"]["confirm_token"].as_str().unwrap();
        let blocked: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"b3","method":"mcsl.backup.restore.execute","params":{{"plan_id":"{rp_id}"}}}}"#
            ),
        ))
        .unwrap();
        assert!(blocked.get("error").is_some());
        let confirmed: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"b4","method":"mcsl.backup.restore.confirm","params":{{"plan_id":"{rp_id}","confirm_token":"{token}"}}}}"#
            ),
        ))
        .unwrap();
        assert_eq!(confirmed["result"]["plan"]["confirmed"], true);
        let executed: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"b5","method":"mcsl.backup.restore.execute","params":{{"plan_id":"{rp_id}"}}}}"#
            ),
        ))
        .unwrap();
        assert_eq!(executed["result"]["plan"]["executed"], true);

        // Schedule
        let sc: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"s1","method":"mcsl.schedule.create","params":{"name":"Nightly","cron":"0 3 * * *","action":"backup"}}"#,
        ))
        .unwrap();
        let sc_id = sc["result"]["schedule"]["id"].as_str().unwrap();
        let triggered: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"s2","method":"mcsl.schedule.trigger","params":{{"id":"{sc_id}"}}}}"#
            ),
        ))
        .unwrap();
        assert_eq!(triggered["result"]["triggered"], true);

        // Automation + Intent confirm/execute safety gate
        let valid: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"a1","method":"mcsl.automation.validate","params":{"definition":{"actions":["notify"]}}}"#,
        ))
        .unwrap();
        assert_eq!(valid["result"]["valid"], true);
        let applied: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"a2","method":"mcsl.automation.apply","params":{"name":"Auto","definition":{"actions":["notify"]}}}"#,
        ))
        .unwrap();
        let intent_id = applied["result"]["intent"]["id"].as_str().unwrap();
        let intent_token = applied["result"]["intent"]["confirm_token"]
            .as_str()
            .unwrap();
        let i_conf: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"a3","method":"mcsl.automation.intent.confirm","params":{{"intent_id":"{intent_id}","confirm_token":"{intent_token}"}}}}"#
            ),
        ))
        .unwrap();
        assert_eq!(i_conf["result"]["intent"]["confirmed"], true);
        let i_exec: Value = serde_json::from_str(&dispatch_text(
            &state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":"a4","method":"mcsl.automation.intent.execute","params":{{"intent_id":"{intent_id}"}}}}"#
            ),
        ))
        .unwrap();
        assert_eq!(i_exec["result"]["intent"]["executed"], true);
    }

    #[tokio::test]
    async fn shutdown_request_triggers_watch_and_monitoring_returns_real_metrics() {
        let state = DaemonState::new();
        let mut rx = state.shutdown_tx.subscribe();
        assert!(!*rx.borrow());

        let mon: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"m1","method":"mcsl.monitoring.current.get","params":{}}"#,
        ))
        .unwrap();
        assert!(mon["result"]["memory_total_bytes"].as_u64().unwrap() > 0);
        assert!(mon["result"]["process_count"].as_u64().unwrap() > 0);

        let resp: Value = serde_json::from_str(&dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"sd1","method":"mcsl.daemon.shutdown.request","params":{}}"#,
        ))
        .unwrap();
        assert_eq!(resp["result"]["accepted"], true);
        rx.changed().await.unwrap();
        assert!(*rx.borrow());
    }

    #[tokio::test]
    async fn webhook_dispatch_posts_json_to_listener() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).into_owned();
            let _ = sock
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .await;
            req
        });

        let state = DaemonState::new();
        state.webhooks.upsert(WebhookRecord {
            id: Uuid::new_v4(),
            url: format!("http://{addr}/hook"),
            events: vec!["instance.created".into()],
            enabled: true,
        });
        let _ = dispatch_text(
            &state,
            r#"{"jsonrpc":"2.0","id":"c1","method":"mcsl.instance.create","params":{"name":"hooked"}}"#,
        );

        let req = tokio::time::timeout(Duration::from_secs(5), server_task)
            .await
            .expect("webhook received")
            .unwrap();
        assert!(req.starts_with("POST /hook"));
        assert!(req.contains("instance.created"));
        assert!(req.contains("hooked"));
    }
}
