//! In-process workflow managers for MFP v2 domains:
//! downloads, provisioning plans, backups & restore confirmation, schedules, and automation intents.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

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
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRecord {
    pub id: Uuid,
    pub instance_id: Uuid,
    pub label: String,
    pub size_bytes: u64,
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

/// Consolidated thread-safe store for Download, Provisioning, Backup, Schedule, and Automation workflows.
#[derive(Default)]
pub struct WorkflowStore {
    inner: Mutex<WorkflowState>,
}

#[derive(Default)]
struct WorkflowState {
    downloads: HashMap<Uuid, DownloadTask>,
    provisioning: HashMap<Uuid, ProvisioningPlan>,
    backups: HashMap<Uuid, BackupRecord>,
    restore_plans: HashMap<Uuid, RestorePlan>,
    schedules: HashMap<Uuid, ScheduleRecord>,
    automations: HashMap<Uuid, AutomationRule>,
    intents: HashMap<Uuid, AutomationIntent>,
}

impl WorkflowStore {
    pub fn new() -> Self {
        Self::default()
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

    pub fn cancel_download(&self, id: Uuid) -> Option<DownloadTask> {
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
        task.retries += 1;
        task.updated_at_ms = now_ms();
        Some(task.clone())
    }

    // --- Provisioning ---
    pub fn resolve_provisioning(&self, source: String, version: String) -> ProvisioningPlan {
        let plan = ProvisioningPlan {
            id: Uuid::new_v4(),
            source,
            version,
            status: "resolved".into(),
            steps: vec![
                "verify_runtime".into(),
                "download_artifact".into(),
                "prepare_workspace".into(),
            ],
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

    pub fn execute_provisioning(&self, id: Uuid) -> Option<ProvisioningPlan> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let plan = guard.provisioning.get_mut(&id)?;
        plan.status = "completed".into();
        Some(plan.clone())
    }

    // --- Backups ---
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

    pub fn create_backup(&self, instance_id: Uuid, label: String) -> BackupRecord {
        let rec = BackupRecord {
            id: Uuid::new_v4(),
            instance_id,
            label,
            size_bytes: 0,
            created_at_ms: now_ms(),
        };
        self.inner
            .lock()
            .expect("mutex poisoned")
            .backups
            .insert(rec.id, rec.clone());
        rec
    }

    pub fn delete_backup(&self, id: Uuid) -> Option<BackupRecord> {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .backups
            .remove(&id)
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
            guard.backups.remove(&id);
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

    pub fn execute_restore(&self, plan_id: Uuid) -> Result<RestorePlan, &'static str> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let plan = guard
            .restore_plans
            .get_mut(&plan_id)
            .ok_or("restore plan not found")?;
        if !plan.confirmed {
            return Err("restore plan must be confirmed before execution");
        }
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
    ) -> ScheduleRecord {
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
        rec
    }

    pub fn update_schedule(
        &self,
        id: Uuid,
        name: Option<String>,
        cron: Option<String>,
        action: Option<String>,
    ) -> Option<ScheduleRecord> {
        let mut guard = self.inner.lock().expect("mutex poisoned");
        let rec = guard.schedules.get_mut(&id)?;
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
        Some(rec.clone())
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

    // --- Automation ---
    pub fn get_automation(&self, id: Uuid) -> Option<AutomationRule> {
        self.inner
            .lock()
            .expect("mutex poisoned")
            .automations
            .get(&id)
            .cloned()
    }

    pub fn validate_automation(definition: &Value) -> Result<(), &'static str> {
        if !definition.is_object() {
            return Err("automation definition must be a JSON object");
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
        json!({
            "valid": definition.is_object(),
            "matched": definition.is_object(),
            "actions_preview": definition.get("actions").cloned().unwrap_or_else(|| json!([])),
        })
    }
}
