//! Real workflow managers for MFP v2 domains:
//! streaming HTTP downloads (`reqwest`), provisioning plans, real `.tar.gz` backups & Tar-Slip-safe restore,
//! 5-field cron schedules, and validated automation rules & confirmation intents.

use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use futures_util::StreamExt;
use mcsl_core::repository::DaemonStore;
use mcsl_core::scoped_fs::ScopedFs;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tar::{Archive, Builder};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::cron::CronExpr;
use crate::dispatcher::now_ms;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: Uuid,
    pub url: String,
    pub destination: String,
    pub status: String,
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub retries: u32,
    #[serde(default)]
    pub error: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProvisioningPlan {
    pub id: Uuid,
    pub source: String,
    pub version: String,
    pub status: String,
    pub steps: Vec<String>,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub destination: Option<String>,
    #[serde(default)]
    pub download_id: Option<Uuid>,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRecord {
    pub id: Uuid,
    pub instance_id: Uuid,
    pub label: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub archive_path: Option<String>,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestorePlan {
    pub id: Uuid,
    pub backup_id: Uuid,
    pub instance_id: Uuid,
    pub confirmed: bool,
    pub executed: bool,
    pub confirm_token: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleRecord {
    pub id: Uuid,
    pub instance_id: Option<Uuid>,
    pub name: String,
    pub cron: String,
    pub action: String,
    pub enabled: bool,
    pub last_triggered_at_ms: Option<i64>,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationRule {
    pub id: Uuid,
    pub instance_id: Option<Uuid>,
    pub name: String,
    pub enabled: bool,
    pub definition: Value,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationIntent {
    pub id: Uuid,
    pub rule_id: Uuid,
    pub confirmed: bool,
    pub executed: bool,
    pub confirm_token: String,
    pub created_at_ms: i64,
}

#[derive(Default, Serialize, Deserialize)]
struct WorkflowSnapshot {
    downloads: HashMap<Uuid, DownloadTask>,
    provisioning: HashMap<Uuid, ProvisioningPlan>,
    backups: HashMap<Uuid, BackupRecord>,
    restore_plans: HashMap<Uuid, RestorePlan>,
    schedules: HashMap<Uuid, ScheduleRecord>,
    automations: HashMap<Uuid, AutomationRule>,
    intents: HashMap<Uuid, AutomationIntent>,
}

/// Consolidated thread-safe store for Download, Provisioning, Backup, Schedule, and Automation workflows.
#[derive(Default)]
pub struct WorkflowStore {
    inner: Mutex<WorkflowSnapshot>,
    cancel_tokens: Mutex<HashMap<Uuid, CancellationToken>>,
}

impl WorkflowStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Restore persisted workflow records from `store` KV (`"workflows"`).
    pub fn load_from_store(&self, store: &dyn DaemonStore) {
        if let Some(raw) = store.get_kv("workflows")
            && let Ok(snapshot) = serde_json::from_str::<WorkflowSnapshot>(&raw)
        {
            *self.inner.lock().expect("mutex poisoned") = snapshot;
        }
    }

    /// Persist all workflow records to `store` KV (`"workflows"`).
    pub fn save_to_store(&self, store: &dyn DaemonStore) {
        let json = {
            let guard = self.inner.lock().expect("mutex poisoned");
            serde_json::to_string(&*guard).unwrap_or_else(|_| "{}".into())
        };
        let _ = store.set_kv("workflows", &json);
    }

    // --- Downloads ---
    pub fn list_downloads(&self) -> Vec<DownloadTask> {
        let mut items: Vec<_> = self
            .inner
            .lock()
            .expect("mutex poisoned")
            .downloads
            .values()
            .cloned()
            .collect();
        items.sort_by_key(|d| d.created_at_ms);
        items
    }

    pub fn create_download(&self, url: String, destination: String) -> DownloadTask {
        let now = now_ms();
        let task = DownloadTask {
            id: Uuid::new_v4(),
            url,
            destination,
            status: "queued".into(),
            bytes_downloaded: 0,
            total_bytes: None,
            retries: 0,
            error: None,
            created_at_ms: now,
            updated_at_ms: now,
        };
        self.inner
            .lock()
            .expect("mutex poisoned")
            .downloads
            .insert(task.id, task.clone());
        task
    }

    /// Spawn a real streaming HTTP download into `scoped_fs.resolve(destination)` with cancellation support.
    pub fn spawn_download(
        self: &Arc<Self>,
        task: DownloadTask,
        scoped_fs: ScopedFs,
        store: Arc<dyn DaemonStore>,
    ) {
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let target = match scoped_fs.resolve(&task.destination) {
            Ok(p) => p,
            Err(err) => {
                self.mark_download_failed(task.id, err.to_string(), store.as_ref());
                return;
            }
        };
        let token = CancellationToken::new();
        self.cancel_tokens
            .lock()
            .expect("mutex poisoned")
            .insert(task.id, token.clone());
        let me = Arc::clone(self);

        handle.spawn(async move {
            me.update_download_status(task.id, "downloading", None, store.as_ref());
            let result = run_streaming_download(&me, task.id, &task.url, &target, &token).await;
            me.cancel_tokens
                .lock()
                .expect("mutex poisoned")
                .remove(&task.id);
            match result {
                Ok(()) => me.update_download_status(task.id, "completed", None, store.as_ref()),
                Err(DownloadErr::Cancelled) => {
                    let _ = fs::remove_file(&target);
                    me.update_download_status(task.id, "cancelled", None, store.as_ref());
                }
                Err(DownloadErr::Failed(msg)) => {
                    let _ = fs::remove_file(&target);
                    me.mark_download_failed(task.id, msg, store.as_ref());
                }
            }
        });
    }

    fn update_download_status(
        &self,
        id: Uuid,
        status: &str,
        error: Option<String>,
        store: &dyn DaemonStore,
    ) {
        if let Some(task) = self
            .inner
            .lock()
            .expect("mutex poisoned")
            .downloads
            .get_mut(&id)
        {
            task.status = status.into();
            task.error = error;
            task.updated_at_ms = now_ms();
        }
        self.save_to_store(store);
    }

    fn mark_download_failed(&self, id: Uuid, error: String, store: &dyn DaemonStore) {
        self.update_download_status(id, "failed", Some(error), store);
    }

    fn record_download_progress(&self, id: Uuid, bytes: u64, total: Option<u64>) {
        if let Some(task) = self
            .inner
            .lock()
            .expect("mutex poisoned")
            .downloads
            .get_mut(&id)
        {
            task.bytes_downloaded = bytes;
            if total.is_some() {
                task.total_bytes = total;
            }
            task.updated_at_ms = now_ms();
        }
    }

    pub fn cancel_download(&self, id: Uuid) -> Option<DownloadTask> {
        if let Some(token) = self
            .cancel_tokens
            .lock()
            .expect("mutex poisoned")
            .remove(&id)
        {
            token.cancel();
        }
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let task = guard.downloads.get_mut(&id)?;
        task.status = "cancelled".into();
        task.updated_at_ms = now_ms();
        Some(task.clone())
    }

    pub fn retry_download(&self, id: Uuid) -> Option<DownloadTask> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let task = guard.downloads.get_mut(&id)?;
        task.status = "queued".into();
        task.bytes_downloaded = 0;
        task.error = None;
        task.retries += 1;
        task.updated_at_ms = now_ms();
        Some(task.clone())
    }

    // --- Provisioning ---
    pub fn resolve_provisioning(
        &self,
        source: String,
        version: String,
        download_url: Option<String>,
        destination: Option<String>,
    ) -> ProvisioningPlan {
        let mut steps = vec!["verify_runtime".into()];
        if download_url.is_some() {
            steps.push("download_artifact".into());
        }
        steps.push("prepare_workspace".into());
        let plan = ProvisioningPlan {
            id: Uuid::new_v4(),
            source,
            version,
            status: "resolved".into(),
            steps,
            download_url,
            destination,
            download_id: None,
            created_at_ms: now_ms(),
        };
        self.inner
            .lock()
            .expect("mutex poisoned")
            .provisioning
            .insert(plan.id, plan.clone());
        plan
    }

    pub fn get_provisioning(&self, id: Uuid) -> Option<ProvisioningPlan> {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .provisioning
            .get(&id)
            .cloned()
    }

    pub fn execute_provisioning(
        self: &Arc<Self>,
        id: Uuid,
        scoped_fs: Option<&ScopedFs>,
        store: Arc<dyn DaemonStore>,
    ) -> Option<ProvisioningPlan> {
        let mut plan = self
            .inner
            .lock()
            .expect("mutex poisoned")
            .provisioning
            .get(&id)
            .cloned()?;

        if let Some(fs_root) = scoped_fs {
            let workspace_rel = format!("instances/provisioning-{}", plan.id);
            if let Ok(ws_dir) = fs_root.resolve(&workspace_rel) {
                let _ = fs::create_dir_all(ws_dir);
            }
            if let Some(url) = plan.download_url.clone() {
                let dest = plan
                    .destination
                    .clone()
                    .unwrap_or_else(|| format!("{workspace_rel}/artifact.bin"));
                let dl = self.create_download(url, dest);
                plan.download_id = Some(dl.id);
                plan.status = "downloading".into();
                self.spawn_download(dl, fs_root.clone(), Arc::clone(&store));
            } else {
                plan.status = "completed".into();
            }
        } else {
            plan.status = "completed".into();
        }

        self.inner
            .lock()
            .expect("mutex poisoned")
            .provisioning
            .insert(plan.id, plan.clone());
        self.save_to_store(store.as_ref());
        Some(plan)
    }

    // --- Backups (real .tar.gz archives + Tar-Slip-safe restore) ---
    pub fn list_backups(&self, instance_id: Option<Uuid>) -> Vec<BackupRecord> {
        let mut items: Vec<_> = self
            .inner
            .lock()
            .expect("mutex poisoned")
            .backups
            .values()
            .filter(|b| instance_id.is_none_or(|id| b.instance_id == id))
            .cloned()
            .collect();
        items.sort_by_key(|b| b.created_at_ms);
        items
    }

    /// Create a backup record, optionally archiving `instance_dir` to `<data_root>/backups/<instance_id>/<backup_id>.tar.gz`.
    pub fn create_backup(
        &self,
        instance_id: Uuid,
        label: String,
        data_root: Option<&Path>,
    ) -> Result<BackupRecord, String> {
        let id = Uuid::new_v4();
        let mut size_bytes = 0u64;
        let mut archive_path = None;

        if let Some(root) = data_root {
            let backups_dir = root.join("backups").join(instance_id.to_string());
            fs::create_dir_all(&backups_dir).map_err(|e| e.to_string())?;
            let archive_file = backups_dir.join(format!("{id}.tar.gz"));
            let inst_dir = root.join("instances").join(instance_id.to_string());
            fs::create_dir_all(&inst_dir).map_err(|e| e.to_string())?;

            let tar_gz = File::create(&archive_file).map_err(|e| e.to_string())?;
            let enc = GzEncoder::new(tar_gz, Compression::default());
            let mut tar = Builder::new(enc);
            tar.append_dir_all(".", &inst_dir)
                .map_err(|e| e.to_string())?;
            let enc = tar.into_inner().map_err(|e| e.to_string())?;
            enc.finish().map_err(|e| e.to_string())?;

            size_bytes = fs::metadata(&archive_file).map(|m| m.len()).unwrap_or(0);
            archive_path = Some(archive_file.to_string_lossy().into_owned());
        }

        let rec = BackupRecord {
            id,
            instance_id,
            label,
            size_bytes,
            archive_path,
            created_at_ms: now_ms(),
        };
        self.inner
            .lock()
            .expect("mutex poisoned")
            .backups
            .insert(rec.id, rec.clone());
        Ok(rec)
    }

    pub fn delete_backup(&self, id: Uuid) -> Option<BackupRecord> {
        let removed = self
            .inner
            .lock()
            .expect("mutex poisoned")
            .backups
            .remove(&id)?;
        if let Some(path) = &removed.archive_path {
            let _ = fs::remove_file(path);
        }
        Some(removed)
    }

    pub fn prune_backups(&self, instance_id: Option<Uuid>, keep_latest: usize) -> usize {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let mut candidates: Vec<_> = guard
            .backups
            .values()
            .filter(|b| instance_id.is_none_or(|id| b.instance_id == id))
            .cloned()
            .collect();
        candidates.sort_by_key(|b| std::cmp::Reverse(b.created_at_ms));
        let to_remove: Vec<Uuid> = candidates
            .into_iter()
            .skip(keep_latest)
            .map(|b| b.id)
            .collect();
        let count = to_remove.len();
        for id in to_remove {
            if let Some(removed) = guard.backups.remove(&id)
                && let Some(path) = removed.archive_path
            {
                let _ = fs::remove_file(path);
            }
        }
        count
    }

    pub fn plan_restore(&self, backup_id: Uuid) -> Option<RestorePlan> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let backup = guard.backups.get(&backup_id)?;
        let plan = RestorePlan {
            id: Uuid::new_v4(),
            backup_id,
            instance_id: backup.instance_id,
            confirmed: false,
            executed: false,
            confirm_token: Uuid::new_v4().to_string(),
            created_at_ms: now_ms(),
        };
        guard.restore_plans.insert(plan.id, plan.clone());
        Some(plan)
    }

    pub fn confirm_restore(&self, plan_id: Uuid, token: &str) -> Result<RestorePlan, &'static str> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let plan = guard
            .restore_plans
            .get_mut(&plan_id)
            .ok_or("restore plan not found")?;
        if plan.confirm_token != token {
            return Err("invalid confirm_token");
        }
        plan.confirmed = true;
        Ok(plan.clone())
    }

    pub fn execute_restore(
        &self,
        plan_id: Uuid,
        data_root: Option<&Path>,
    ) -> Result<RestorePlan, String> {
        let (backup_id, instance_id, archive_path) = {
            let guard = self.inner.lock().expect("mutex poisoned");
            let plan = guard
                .restore_plans
                .get(&plan_id)
                .ok_or_else(|| "restore plan not found".to_owned())?;
            if !plan.confirmed {
                return Err("restore plan must be confirmed before execution".into());
            }
            let archive_path = guard
                .backups
                .get(&plan.backup_id)
                .and_then(|b| b.archive_path.clone());
            (plan.backup_id, plan.instance_id, archive_path)
        };

        if let (Some(root), Some(archive)) = (data_root, archive_path) {
            let target_dir = root.join("instances").join(instance_id.to_string());
            extract_tar_gz_safely(Path::new(&archive), &target_dir)?;
            let _ = backup_id;
        }

        let mut guard = self.inner.lock().expect("mutex poisoned");
        let plan = guard
            .restore_plans
            .get_mut(&plan_id)
            .ok_or_else(|| "restore plan not found".to_owned())?;
        plan.executed = true;
        Ok(plan.clone())
    }

    // --- Schedules ---
    pub fn list_schedules(&self, instance_id: Option<Uuid>) -> Vec<ScheduleRecord> {
        let mut items: Vec<_> = self
            .inner
            .lock()
            .expect("mutex poisoned")
            .schedules
            .values()
            .filter(|s| instance_id.is_none_or(|id| s.instance_id == Some(id)))
            .cloned()
            .collect();
        items.sort_by_key(|s| s.id);
        items
    }

    pub fn get_schedule(&self, id: Uuid) -> Option<ScheduleRecord> {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .schedules
            .get(&id)
            .cloned()
    }

    pub fn create_schedule(
        &self,
        instance_id: Option<Uuid>,
        name: String,
        cron: String,
        action: String,
        enabled: bool,
    ) -> Result<ScheduleRecord, String> {
        CronExpr::parse(&cron)?;
        let rec = ScheduleRecord {
            id: Uuid::new_v4(),
            instance_id,
            name,
            cron,
            action,
            enabled,
            last_triggered_at_ms: None,
            updated_at_ms: now_ms(),
        };
        self.inner
            .lock()
            .expect("mutex poisoned")
            .schedules
            .insert(rec.id, rec.clone());
        Ok(rec)
    }

    pub fn update_schedule(
        &self,
        id: Uuid,
        name: Option<String>,
        cron: Option<String>,
        action: Option<String>,
    ) -> Result<Option<ScheduleRecord>, String> {
        if let Some(ref c) = cron {
            CronExpr::parse(c)?;
        }
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let Some(rec) = guard.schedules.get_mut(&id) else {
            return Ok(None);
        };
        if let Some(n) = name {
            rec.name = n;
        }
        if let Some(c) = cron {
            rec.cron = c;
        }
        if let Some(a) = action {
            rec.action = a;
        }
        rec.updated_at_ms = now_ms();
        Ok(Some(rec.clone()))
    }

    pub fn enable_schedule(&self, id: Uuid, enabled: bool) -> Option<ScheduleRecord> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let rec = guard.schedules.get_mut(&id)?;
        rec.enabled = enabled;
        rec.updated_at_ms = now_ms();
        Some(rec.clone())
    }

    pub fn delete_schedule(&self, id: Uuid) -> Option<ScheduleRecord> {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .schedules
            .remove(&id)
    }

    pub fn trigger_schedule(&self, id: Uuid) -> Option<ScheduleRecord> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let rec = guard.schedules.get_mut(&id)?;
        rec.last_triggered_at_ms = Some(now_ms());
        rec.updated_at_ms = now_ms();
        Some(rec.clone())
    }

    /// Return schedules that match the current UTC minute and have not yet run in this minute.
    pub fn take_due_schedules(&self, now_ms_val: i64) -> Vec<ScheduleRecord> {
        let current_minute = now_ms_val.div_euclid(60_000);
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let mut due = Vec::new();
        for rec in guard.schedules.values_mut() {
            if !rec.enabled {
                continue;
            }
            let last_min = rec.last_triggered_at_ms.map(|t| t.div_euclid(60_000));
            if last_min == Some(current_minute) {
                continue;
            }
            if let Ok(expr) = CronExpr::parse(&rec.cron)
                && expr.matches_ms(now_ms_val)
            {
                rec.last_triggered_at_ms = Some(now_ms_val);
                rec.updated_at_ms = now_ms_val;
                due.push(rec.clone());
            }
        }
        due
    }

    // --- Automation ---
    pub fn get_automation(&self, id: Uuid) -> Option<AutomationRule> {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .automations
            .get(&id)
            .cloned()
    }

    pub fn list_automations(&self) -> Vec<AutomationRule> {
        let mut items: Vec<_> = self
            .inner
            .lock()
            .expect("mutex poisoned")
            .automations
            .values()
            .cloned()
            .collect();
        items.sort_by_key(|a| a.id);
        items
    }

    pub fn validate_automation(definition: &Value) -> Result<(), &'static str> {
        let Some(obj) = definition.as_object() else {
            return Err("automation definition must be a JSON object");
        };
        if let Some(actions) = obj.get("actions")
            && !actions.is_array()
        {
            return Err("automation 'actions' must be an array");
        }
        Ok(())
    }

    pub fn apply_automation(
        &self,
        id: Option<Uuid>,
        instance_id: Option<Uuid>,
        name: String,
        definition: Value,
        enabled: bool,
    ) -> AutomationRule {
        let rule = AutomationRule {
            id: id.unwrap_or_else(Uuid::new_v4),
            instance_id,
            name,
            enabled,
            definition,
            updated_at_ms: now_ms(),
        };
        self.inner
            .lock()
            .expect("mutex poisoned")
            .automations
            .insert(rule.id, rule.clone());
        rule
    }

    pub fn enable_automation(&self, id: Uuid, enabled: bool) -> Option<AutomationRule> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let rule = guard.automations.get_mut(&id)?;
        rule.enabled = enabled;
        rule.updated_at_ms = now_ms();
        Some(rule.clone())
    }

    pub fn create_intent(&self, rule_id: Uuid) -> AutomationIntent {
        let intent = AutomationIntent {
            id: Uuid::new_v4(),
            rule_id,
            confirmed: false,
            executed: false,
            confirm_token: Uuid::new_v4().to_string(),
            created_at_ms: now_ms(),
        };
        self.inner
            .lock()
            .expect("mutex poisoned")
            .intents
            .insert(intent.id, intent.clone());
        intent
    }

    pub fn confirm_intent(&self, id: Uuid, token: &str) -> Result<AutomationIntent, &'static str> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let intent = guard.intents.get_mut(&id).ok_or("intent not found")?;
        if intent.confirm_token != token {
            return Err("invalid confirm_token");
        }
        intent.confirmed = true;
        Ok(intent.clone())
    }

    pub fn execute_intent(&self, id: Uuid) -> Result<AutomationIntent, &'static str> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let intent = guard.intents.get_mut(&id).ok_or("intent not found")?;
        if !intent.confirmed {
            return Err("intent must be confirmed before execution");
        }
        intent.executed = true;
        Ok(intent.clone())
    }

    pub fn test_summary(definition: &Value) -> Value {
        let valid = Self::validate_automation(definition).is_ok();
        let actions = definition
            .get("actions")
            .cloned()
            .unwrap_or_else(|| json!([]));
        let action_count = actions.as_array().map_or(0, Vec::len);
        json!({
            "valid": valid,
            "matched": valid && action_count > 0,
            "action_count": action_count,
            "actions_preview": actions,
        })
    }
}

enum DownloadErr {
    Cancelled,
    Failed(String),
}

async fn run_streaming_download(
    store: &WorkflowStore,
    task_id: Uuid,
    url: &str,
    target: &Path,
    cancel: &CancellationToken,
) -> Result<(), DownloadErr> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| DownloadErr::Failed(e.to_string()))?;
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| DownloadErr::Failed(e.to_string()))?;
    let resp = tokio::select! {
        () = cancel.cancelled() => return Err(DownloadErr::Cancelled),
        r = client.get(url).send() => r.map_err(|e| DownloadErr::Failed(e.to_string()))?,
    };
    if !resp.status().is_success() {
        return Err(DownloadErr::Failed(format!("HTTP {}", resp.status())));
    }
    let total = resp.content_length();
    let mut file = tokio::fs::File::create(target)
        .await
        .map_err(|e| DownloadErr::Failed(e.to_string()))?;
    let mut downloaded = 0u64;
    let mut stream = resp.bytes_stream();

    loop {
        tokio::select! {
            () = cancel.cancelled() => return Err(DownloadErr::Cancelled),
            chunk = stream.next() => {
                match chunk {
                    Some(Ok(bytes)) => {
                        file.write_all(&bytes)
                            .await
                            .map_err(|e| DownloadErr::Failed(e.to_string()))?;
                        downloaded += bytes.len() as u64;
                        store.record_download_progress(task_id, downloaded, total);
                    }
                    Some(Err(err)) => return Err(DownloadErr::Failed(err.to_string())),
                    None => break,
                }
            }
        }
    }
    file.flush()
        .await
        .map_err(|e| DownloadErr::Failed(e.to_string()))?;
    Ok(())
}

/// Extract a `.tar.gz` archive into `dest`, rejecting any path traversal or absolute entry (Tar-Slip protection).
fn extract_tar_gz_safely(archive_path: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let file = File::open(archive_path).map_err(|e| e.to_string())?;
    let dec = GzDecoder::new(file);
    let mut archive = Archive::new(dec);
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path: PathBuf = entry.path().map_err(|e| e.to_string())?.into_owned();
        if path.is_absolute()
            || path.components().any(|c| {
                matches!(
                    c,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            return Err(format!(
                "rejected unsafe archive entry path: {}",
                path.display()
            ));
        }
        entry.unpack(dest.join(path)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_real_tar_gz_backup_and_restores_after_confirm() {
        let root = std::env::temp_dir().join(format!("mcsl_backup_test_{}", Uuid::new_v4()));
        let inst_id = Uuid::new_v4();
        let inst_dir = root.join("instances").join(inst_id.to_string());
        fs::create_dir_all(&inst_dir).unwrap();
        let world_file = inst_dir.join("server.properties");
        fs::write(&world_file, "motd=original\n").unwrap();

        let store = WorkflowStore::new();
        let backup = store
            .create_backup(inst_id, "test-bk".into(), Some(&root))
            .unwrap();
        assert!(backup.size_bytes > 0);
        let archive_path = PathBuf::from(backup.archive_path.as_ref().unwrap());
        assert!(archive_path.exists());

        // Overwrite file, then restore.
        fs::write(&world_file, "motd=modified\n").unwrap();
        let plan = store.plan_restore(backup.id).unwrap();
        assert!(store.execute_restore(plan.id, Some(&root)).is_err());
        store.confirm_restore(plan.id, &plan.confirm_token).unwrap();
        store.execute_restore(plan.id, Some(&root)).unwrap();
        assert_eq!(fs::read_to_string(&world_file).unwrap(), "motd=original\n");

        // Delete removes the archive on disk too.
        store.delete_backup(backup.id).unwrap();
        assert!(!archive_path.exists());
        let _ = fs::remove_dir_all(&root);
    }
}
