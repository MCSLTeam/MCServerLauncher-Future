//! In-process core domain services for `mcsl-daemon`:
//! Runtime management, Webhooks & Hooks, Audit log, Monitoring, and Instance metadata.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;

use mcsl_core::domain::{RuntimeKind, RuntimeRecord};
use mcsl_plugin_sdk::{DeclarativeProvider, FrontendExtension, ProviderKind, RegistryEntry};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

/// Static control-plane hook points discoverable via `mcsl.hook.list`.
pub const HOOK_POINTS: [&str; 6] = [
    "instance.created",
    "instance.removed",
    "instance.started",
    "instance.stopped",
    "backup.completed",
    "lock.changed",
];

/// Manages registered runtimes, defaults per kind, and instance→runtime bindings.
#[derive(Default)]
pub struct RuntimeManager {
    inner: Mutex<RuntimeState>,
}

#[derive(Default)]
struct RuntimeState {
    runtimes: HashMap<Uuid, RuntimeRecord>,
    defaults: HashMap<RuntimeKind, Uuid>,
    bindings: HashMap<Uuid, Uuid>,
}

impl RuntimeManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list(&self, kind: Option<RuntimeKind>) -> Vec<RuntimeRecord> {
        let guard = self.inner.lock().expect("mutex poisoned");
        let mut out: Vec<_> = guard
            .runtimes
            .values()
            .filter(|r| kind.is_none_or(|k| r.kind == k))
            .cloned()
            .collect();
        out.sort_by_key(|r| r.id);
        out
    }

    pub fn get(&self, id: Uuid) -> Option<RuntimeRecord> {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .runtimes
            .get(&id)
            .cloned()
    }

    pub fn register(
        &self,
        kind: RuntimeKind,
        version: String,
        executable_path: String,
    ) -> RuntimeRecord {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let id = Uuid::new_v4();
        let is_default = !guard.defaults.contains_key(&kind);
        let record = RuntimeRecord {
            id,
            kind,
            version,
            executable_path,
            is_default,
        };
        if is_default {
            guard.defaults.insert(kind, id);
        }
        guard.runtimes.insert(id, record.clone());
        record
    }

    pub fn remove(&self, id: Uuid) -> Option<RuntimeRecord> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let removed = guard.runtimes.remove(&id)?;
        if guard.defaults.get(&removed.kind) == Some(&id) {
            guard.defaults.remove(&removed.kind);
        }
        guard.bindings.retain(|_, rid| *rid != id);
        Some(removed)
    }

    pub fn get_default(&self, kind: RuntimeKind) -> Option<RuntimeRecord> {
        let guard = self.inner.lock().expect("mutex poisoned");
        let id = guard.defaults.get(&kind)?;
        guard.runtimes.get(id).cloned()
    }

    pub fn set_default(
        &self,
        kind: RuntimeKind,
        runtime_id: Uuid,
    ) -> Result<RuntimeRecord, &'static str> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let target_kind = guard
            .runtimes
            .get(&runtime_id)
            .map(|r| r.kind)
            .ok_or("runtime not found")?;
        if target_kind != kind {
            return Err("runtime kind mismatch");
        }
        for rec in guard.runtimes.values_mut().filter(|r| r.kind == kind) {
            rec.is_default = rec.id == runtime_id;
        }
        guard.defaults.insert(kind, runtime_id);
        Ok(guard.runtimes[&runtime_id].clone())
    }

    pub fn get_binding(&self, instance_id: Uuid) -> Option<Uuid> {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .bindings
            .get(&instance_id)
            .copied()
    }

    pub fn set_binding(
        &self,
        instance_id: Uuid,
        runtime_id: Option<Uuid>,
    ) -> Result<(), &'static str> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        match runtime_id {
            Some(rid) => {
                if !guard.runtimes.contains_key(&rid) {
                    return Err("runtime not found");
                }
                guard.bindings.insert(instance_id, rid);
            }
            None => {
                guard.bindings.remove(&instance_id);
            }
        }
        Ok(())
    }

    /// Best-effort detection of common runtimes available on `PATH`.
    pub fn detect(&self) -> Vec<RuntimeRecord> {
        let candidates = [
            (RuntimeKind::Java, "java"),
            (RuntimeKind::Node, "node"),
            (RuntimeKind::Python, "python3"),
            (RuntimeKind::Dotnet, "dotnet"),
        ];
        let mut found = Vec::new();
        if let Some(path_var) = std::env::var_os("PATH") {
            for (kind, bin) in candidates {
                for dir in std::env::split_paths(&path_var) {
                    let full = dir.join(bin);
                    if full.is_file() {
                        found.push(RuntimeRecord {
                            id: Uuid::new_v4(),
                            kind,
                            version: "detected".to_owned(),
                            executable_path: full.to_string_lossy().into_owned(),
                            is_default: false,
                        });
                        break;
                    }
                }
            }
        }
        found
    }
}

/// Connection-scoped event subscription tracker.
#[derive(Debug, Default)]
pub struct SubscriptionLedger {
    events: HashSet<String>,
}

impl SubscriptionLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe(&mut self, event: impl Into<String>) -> bool {
        self.events.insert(event.into())
    }

    pub fn unsubscribe(&mut self, event: &str) -> bool {
        self.events.remove(event)
    }

    pub fn list(&self) -> Vec<String> {
        let mut out: Vec<_> = self.events.iter().cloned().collect();
        out.sort();
        out
    }
}

/// Registered outbound webhook definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebhookRecord {
    pub id: Uuid,
    pub url: String,
    pub events: Vec<String>,
    pub enabled: bool,
}

#[derive(Default)]
pub struct WebhookManager {
    items: Mutex<HashMap<Uuid, WebhookRecord>>,
}

impl WebhookManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list(&self) -> Vec<WebhookRecord> {
        let guard = self.items.lock().expect("mutex poisoned");
        let mut out: Vec<_> = guard.values().cloned().collect();
        out.sort_by_key(|w| w.id);
        out
    }

    pub fn upsert(&self, record: WebhookRecord) -> WebhookRecord {
        self.items
            .lock()
            .expect("mutex poisoned")
            .insert(record.id, record.clone());
        record
    }

    pub fn delete(&self, id: Uuid) -> Option<WebhookRecord> {
        self.items.lock().expect("mutex poisoned").remove(&id)
    }

    pub fn export_json(&self) -> String {
        serde_json::to_string(&self.list()).unwrap_or_else(|_| "[]".into())
    }

    pub fn load_json(&self, raw: &str) {
        if let Ok(items) = serde_json::from_str::<Vec<WebhookRecord>>(raw) {
            let mut guard = self.items.lock().expect("mutex poisoned");
            guard.clear();
            for item in items {
                guard.insert(item.id, item);
            }
        }
    }

    /// Asynchronously POST `payload` to enabled webhooks subscribed to `event_name` with timeout and retries.
    pub fn dispatch_event(&self, event_name: &str, payload: Value) {
        let targets: Vec<String> = self
            .items
            .lock()
            .expect("mutex poisoned")
            .values()
            .filter(|w| {
                w.enabled && (w.events.is_empty() || w.events.iter().any(|e| e == event_name))
            })
            .map(|w| w.url.clone())
            .collect();
        if targets.is_empty() {
            return;
        }
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let event = event_name.to_owned();
        handle.spawn(async move {
            let Ok(client) = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
            else {
                return;
            };
            let body = json!({ "event": event, "payload": payload });
            for url in targets {
                for attempt in 0..3 {
                    match client.post(&url).json(&body).send().await {
                        Ok(resp) if resp.status().is_success() => break,
                        Ok(_) | Err(_) if attempt < 2 => {
                            tokio::time::sleep(std::time::Duration::from_millis(
                                250 * (attempt + 1) as u64,
                            ))
                            .await;
                        }
                        _ => {
                            tracing::warn!(webhook_url = %url, event = %body["event"], "webhook delivery failed");
                        }
                    }
                }
            }
        });
    }
}

/// Structured audit entry recorded for mutating control-plane actions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: Uuid,
    pub timestamp_ms: i64,
    pub principal: String,
    pub action: String,
    pub target: Option<String>,
    pub details: Value,
}

pub struct AuditLog {
    capacity: usize,
    entries: Mutex<VecDeque<AuditEntry>>,
}

impl Default for AuditLog {
    fn default() -> Self {
        Self::new(500)
    }
}

impl AuditLog {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: Mutex::new(VecDeque::new()),
        }
    }

    pub fn record(
        &self,
        timestamp_ms: i64,
        principal: impl Into<String>,
        action: impl Into<String>,
        target: Option<String>,
        details: Value,
    ) {
        let mut guard = self.entries.lock().expect("mutex poisoned");
        if guard.len() == self.capacity {
            guard.pop_front();
        }
        guard.push_back(AuditEntry {
            id: Uuid::new_v4(),
            timestamp_ms,
            principal: principal.into(),
            action: action.into(),
            target,
            details,
        });
    }

    pub fn query(&self, action_filter: Option<&str>, limit: usize) -> Vec<AuditEntry> {
        let guard = self.entries.lock().expect("mutex poisoned");
        guard
            .iter()
            .rev()
            .filter(|e| action_filter.is_none_or(|f| e.action == f))
            .take(limit.max(1))
            .cloned()
            .collect()
    }
}

/// Stores per-instance settings and event rules JSON documents.
#[derive(Default)]
pub struct InstanceMetaStore {
    settings: Mutex<HashMap<Uuid, Value>>,
    event_rules: Mutex<HashMap<Uuid, Value>>,
}

impl InstanceMetaStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_settings(&self, instance_id: Uuid) -> Value {
        self.settings
            .lock()
            .expect("mutex poisoned")
            .get(&instance_id)
            .cloned()
            .unwrap_or_else(|| json!({}))
    }

    pub fn set_settings(&self, instance_id: Uuid, value: Value) -> Value {
        self.settings
            .lock()
            .expect("mutex poisoned")
            .insert(instance_id, value.clone());
        value
    }

    pub fn get_event_rules(&self, instance_id: Uuid) -> Value {
        self.event_rules
            .lock()
            .expect("mutex poisoned")
            .get(&instance_id)
            .cloned()
            .unwrap_or_else(|| json!([]))
    }

    pub fn set_event_rules(&self, instance_id: Uuid, value: Value) -> Value {
        self.event_rules
            .lock()
            .expect("mutex poisoned")
            .insert(instance_id, value.clone());
        value
    }
}

/// Manages declarative providers, frontend extensions, and plugin registry entries.
#[derive(Default)]
pub struct ExtensionRegistry {
    inner: Mutex<ExtensionState>,
}

#[derive(Default)]
struct ExtensionState {
    providers: HashMap<String, DeclarativeProvider>,
    extensions: HashMap<String, FrontendExtension>,
    entries: HashMap<String, RegistryEntry>,
}

impl ExtensionRegistry {
    pub fn new() -> Self {
        let mut providers = HashMap::new();
        for (id, display_name, description) in [
            (
                "fastmirror",
                "FastMirror",
                "FastMirror Minecraft core mirror",
            ),
            ("mcslsync", "MCSLSync", "MCSLSync official core index"),
            ("mslapi", "MSLAPI", "MSL API download source"),
            ("polarsmirror", "PolarsMirror", "PolarsMirror core mirror"),
            ("rainyun", "RainYun", "RainYun mirror download source"),
        ] {
            providers.insert(
                id.to_string(),
                DeclarativeProvider {
                    id: id.to_string(),
                    plugin_id: "mcsl.builtin.downloads".to_string(),
                    kind: ProviderKind::DownloadSource,
                    display_name: display_name.to_string(),
                    description: description.to_string(),
                    fields: Vec::new(),
                    metadata: json!({ "builtin": true }),
                },
            );
        }
        Self {
            inner: Mutex::new(ExtensionState {
                providers,
                extensions: HashMap::new(),
                entries: HashMap::new(),
            }),
        }
    }

    pub fn list_providers(&self, kind: Option<ProviderKind>) -> Vec<DeclarativeProvider> {
        let guard = self.inner.lock().expect("mutex poisoned");
        let mut out: Vec<_> = guard
            .providers
            .values()
            .filter(|p| kind.is_none_or(|k| p.kind == k))
            .cloned()
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    pub fn get_provider(&self, id: &str) -> Option<DeclarativeProvider> {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .providers
            .get(id)
            .cloned()
    }

    pub fn get_frontend_extension(&self, plugin_id: &str) -> Option<FrontendExtension> {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .extensions
            .get(plugin_id)
            .cloned()
    }

    pub fn register_frontend_extension(&self, ext: FrontendExtension) -> FrontendExtension {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .extensions
            .insert(ext.plugin_id.clone(), ext.clone());
        ext
    }

    pub fn list_registry(&self) -> Vec<RegistryEntry> {
        let guard = self.inner.lock().expect("mutex poisoned");
        let mut out: Vec<_> = guard.entries.values().cloned().collect();
        out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        out
    }

    pub fn upsert_registry_entry(&self, entry: RegistryEntry) -> RegistryEntry {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .entries
            .insert(entry.manifest.id.clone(), entry.clone());
        entry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_register_default_and_binding() {
        let mgr = RuntimeManager::new();
        let j17 = mgr.register(RuntimeKind::Java, "17".into(), "/usr/bin/java17".into());
        let j21 = mgr.register(RuntimeKind::Java, "21".into(), "/usr/bin/java21".into());
        assert_eq!(mgr.get_default(RuntimeKind::Java).unwrap().id, j17.id);

        mgr.set_default(RuntimeKind::Java, j21.id).unwrap();
        assert_eq!(mgr.get_default(RuntimeKind::Java).unwrap().id, j21.id);

        let inst = Uuid::new_v4();
        mgr.set_binding(inst, Some(j17.id)).unwrap();
        assert_eq!(mgr.get_binding(inst), Some(j17.id));
        assert!(mgr.remove(j17.id).is_some());
        assert_eq!(mgr.get_binding(inst), None);
    }

    #[test]
    fn audit_log_and_webhooks_roundtrip() {
        let audit = AuditLog::new(2);
        audit.record(1, "admin", "instance.create", None, json!({}));
        audit.record(2, "admin", "file.write", None, json!({}));
        audit.record(3, "admin", "instance.create", None, json!({}));
        assert_eq!(audit.query(None, 10).len(), 2);
        assert_eq!(audit.query(Some("instance.create"), 10).len(), 1);

        let hooks = WebhookManager::new();
        let w = hooks.upsert(WebhookRecord {
            id: Uuid::new_v4(),
            url: "https://example.invalid/hook".into(),
            events: vec!["instance.started".into()],
            enabled: true,
        });
        assert_eq!(hooks.list().len(), 1);
        assert!(hooks.delete(w.id).is_some());
    }
}
