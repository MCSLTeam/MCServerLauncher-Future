//! Core domain models enforcing three-state separation, CAS versioning, and lease lock invariants.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Intended state requested by operators or automation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesiredState {
    Stopped,
    Running,
}

/// Actual OS process state observed by `mcsl-daemon`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservedProcessState {
    Stopped,
    Starting,
    Running,
    Stopping,
    Crashed,
    /// Surviving child process discovered after a daemon restart without PTY/stdin handles.
    OrphanedLogOnly,
}

impl ObservedProcessState {
    /// Whether an interactive PTY console can be attached to this process.
    pub const fn is_console_attachable(self) -> bool {
        matches!(self, Self::Starting | Self::Running | Self::Stopping)
    }

    /// Whether the process is currently running in log-only degraded mode after daemon restart.
    pub const fn is_log_only_after_restart(self) -> bool {
        matches!(self, Self::OrphanedLogOnly)
    }
}

/// Application-level health reported by a service adapter probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceHealthState {
    Unknown,
    Starting,
    Healthy,
    Degraded,
    Unhealthy,
}

/// Persistent summary of a managed instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceRecord {
    pub id: Uuid,
    pub name: String,
    pub desired_state: DesiredState,
    pub observed_state: ObservedProcessState,
    pub health_state: ServiceHealthState,
    pub runtime_id: Option<Uuid>,
    pub version: i64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

impl InstanceRecord {
    pub fn new(id: Uuid, name: impl Into<String>, now_ms: i64) -> Self {
        Self {
            id,
            name: name.into(),
            desired_state: DesiredState::Stopped,
            observed_state: ObservedProcessState::Stopped,
            health_state: ServiceHealthState::Unknown,
            runtime_id: None,
            version: 1,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
        }
    }
}

/// Supported runtime ecosystems under the unified `Runtime` domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeKind {
    Java,
    Dotnet,
    Node,
    Python,
}

/// Registered runtime entry (JDK, .NET, Node.js, Python).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeRecord {
    pub id: Uuid,
    pub kind: RuntimeKind,
    pub version: String,
    pub executable_path: String,
    pub is_default: bool,
}

/// Lifecycle state of an asynchronous `Operation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl OperationStatus {
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}

/// Progress snapshot for an asynchronous `Operation`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationProgress {
    pub current: u64,
    pub total: Option<u64>,
    pub message: Option<String>,
}

/// Tracked asynchronous operation record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationRecord {
    pub id: Uuid,
    pub kind: String,
    pub status: OperationStatus,
    pub stage: String,
    pub progress: OperationProgress,
    pub version: i64,
    pub error_code: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub completed_at_ms: Option<i64>,
}

/// TTL-bounded advisory lease lock with monotonic fencing token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseLock {
    pub lock_id: Uuid,
    pub resource_key: String,
    pub owner_principal: String,
    pub fencing_token: i64,
    pub acquired_at_ms: i64,
    pub expires_at_ms: i64,
}

impl LeaseLock {
    /// Returns `true` when the lease has expired at `now_ms`.
    pub const fn is_expired(&self, now_ms: i64) -> bool {
        now_ms >= self.expires_at_ms
    }

    /// Returns `true` if `owner` holds a live (non-expired) lease matching `fencing_token`.
    pub fn is_valid_holder(&self, owner: &str, fencing_token: i64, now_ms: i64) -> bool {
        !self.is_expired(now_ms)
            && self.owner_principal == owner
            && self.fencing_token == fencing_token
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orphaned_log_only_is_not_console_attachable() {
        assert!(!ObservedProcessState::OrphanedLogOnly.is_console_attachable());
        assert!(ObservedProcessState::OrphanedLogOnly.is_log_only_after_restart());
        assert!(ObservedProcessState::Running.is_console_attachable());
        assert!(!ObservedProcessState::Running.is_log_only_after_restart());
        assert!(!ObservedProcessState::Stopped.is_console_attachable());
    }

    #[test]
    fn operation_terminal_states() {
        assert!(!OperationStatus::Pending.is_terminal());
        assert!(!OperationStatus::Running.is_terminal());
        assert!(OperationStatus::Succeeded.is_terminal());
        assert!(OperationStatus::Failed.is_terminal());
        assert!(OperationStatus::Cancelled.is_terminal());
    }

    #[test]
    fn lease_lock_checks_expiry_owner_and_fencing_token() {
        let lock = LeaseLock {
            lock_id: Uuid::new_v4(),
            resource_key: "instance:abc".into(),
            owner_principal: "plugin:backup".into(),
            fencing_token: 7,
            acquired_at_ms: 1_000,
            expires_at_ms: 10_000,
        };
        assert!(lock.is_valid_holder("plugin:backup", 7, 9_999));
        assert!(!lock.is_valid_holder("plugin:backup", 7, 10_000));
        assert!(!lock.is_valid_holder("plugin:backup", 6, 5_000));
        assert!(!lock.is_valid_holder("plugin:other", 7, 5_000));
    }
}
