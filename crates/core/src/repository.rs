//! Repository traits enforcing CAS versioning and TTL lease lock invariants,
//! plus a thread-safe in-memory implementation for unit testing and early wiring.

use std::collections::HashMap;
use std::sync::RwLock;

use thiserror::Error;
use uuid::Uuid;

use crate::domain::{InstanceRecord, LeaseLock, OperationRecord};

/// Storage-layer error categories returned by domain repositories.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RepositoryError {
    #[error("resource not found: {0}")]
    NotFound(String),
    #[error("version conflict: expected {expected}, actual {actual}")]
    VersionConflict { expected: i64, actual: i64 },
    #[error("resource already exists: {0}")]
    AlreadyExists(String),
    #[error("resource is currently locked by {owner} until {expires_at_ms}")]
    LockHeld { owner: String, expires_at_ms: i64 },
    #[error("lease lock ownership or fencing token mismatch")]
    LockMismatch,
}

/// Persistence contract for [`InstanceRecord`].
pub trait InstanceRepository: Send + Sync {
    fn get(&self, id: Uuid) -> Option<InstanceRecord>;
    fn list(&self) -> Vec<InstanceRecord>;
    fn insert(&self, record: InstanceRecord) -> Result<InstanceRecord, RepositoryError>;
    fn update_cas(
        &self,
        expected_version: i64,
        record: InstanceRecord,
    ) -> Result<InstanceRecord, RepositoryError>;
    fn remove(&self, id: Uuid) -> Result<InstanceRecord, RepositoryError>;
}

/// Persistence contract for [`OperationRecord`].
pub trait OperationRepository: Send + Sync {
    fn get(&self, id: Uuid) -> Option<OperationRecord>;
    fn list(&self) -> Vec<OperationRecord>;
    fn upsert(&self, record: OperationRecord) -> Result<OperationRecord, RepositoryError>;
}

/// Persistence contract for TTL-bounded [`LeaseLock`] coordination.
pub trait LeaseLockRepository: Send + Sync {
    fn acquire(
        &self,
        resource_key: &str,
        owner: &str,
        ttl_ms: i64,
        now_ms: i64,
    ) -> Result<LeaseLock, RepositoryError>;
    fn renew(
        &self,
        resource_key: &str,
        owner: &str,
        fencing_token: i64,
        ttl_ms: i64,
        now_ms: i64,
    ) -> Result<LeaseLock, RepositoryError>;
    fn release(
        &self,
        resource_key: &str,
        owner: &str,
        fencing_token: i64,
        now_ms: i64,
    ) -> Result<(), RepositoryError>;
}

/// Unified repository + key-value persistence contract used by `mcsl-daemon`.
pub trait DaemonStore: InstanceRepository + OperationRepository + LeaseLockRepository {
    /// Persist an arbitrary JSON document under `key` (no-op for ephemeral stores).
    fn set_kv(&self, _key: &str, _value: &str) -> Result<(), RepositoryError> {
        Ok(())
    }

    /// Retrieve a previously persisted JSON document by `key`.
    fn get_kv(&self, _key: &str) -> Option<String> {
        None
    }

    /// Delete a persisted key.
    fn delete_kv(&self, _key: &str) -> Result<(), RepositoryError> {
        Ok(())
    }
}

impl DaemonStore for InMemoryStore {}

#[derive(Default)]
struct MemoryState {
    instances: HashMap<Uuid, InstanceRecord>,
    operations: HashMap<Uuid, OperationRecord>,
    locks: HashMap<String, LeaseLock>,
    next_fencing_token: i64,
}

/// Thread-safe in-memory store implementing all core repositories.
#[derive(Default)]
pub struct InMemoryStore {
    state: RwLock<MemoryState>,
}

impl InMemoryStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl InstanceRepository for InMemoryStore {
    fn get(&self, id: Uuid) -> Option<InstanceRecord> {
        self.state.read().ok()?.instances.get(&id).cloned()
    }

    fn list(&self) -> Vec<InstanceRecord> {
        let guard = self.state.read().expect("rwlock poisoned");
        let mut items: Vec<_> = guard.instances.values().cloned().collect();
        items.sort_by_key(|r| (r.created_at_ms, r.id));
        items
    }

    fn insert(&self, record: InstanceRecord) -> Result<InstanceRecord, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        if guard.instances.contains_key(&record.id) {
            return Err(RepositoryError::AlreadyExists(record.id.to_string()));
        }
        guard.instances.insert(record.id, record.clone());
        Ok(record)
    }

    fn update_cas(
        &self,
        expected_version: i64,
        mut record: InstanceRecord,
    ) -> Result<InstanceRecord, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        let Some(existing) = guard.instances.get(&record.id) else {
            return Err(RepositoryError::NotFound(record.id.to_string()));
        };
        if existing.version != expected_version {
            return Err(RepositoryError::VersionConflict {
                expected: expected_version,
                actual: existing.version,
            });
        }
        record.version = expected_version + 1;
        guard.instances.insert(record.id, record.clone());
        Ok(record)
    }

    fn remove(&self, id: Uuid) -> Result<InstanceRecord, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        guard
            .instances
            .remove(&id)
            .ok_or_else(|| RepositoryError::NotFound(id.to_string()))
    }
}

impl OperationRepository for InMemoryStore {
    fn get(&self, id: Uuid) -> Option<OperationRecord> {
        self.state.read().ok()?.operations.get(&id).cloned()
    }

    fn list(&self) -> Vec<OperationRecord> {
        let guard = self.state.read().expect("rwlock poisoned");
        let mut items: Vec<_> = guard.operations.values().cloned().collect();
        items.sort_by_key(|r| (r.created_at_ms, r.id));
        items
    }

    fn upsert(&self, record: OperationRecord) -> Result<OperationRecord, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        guard.operations.insert(record.id, record.clone());
        Ok(record)
    }
}

impl LeaseLockRepository for InMemoryStore {
    fn acquire(
        &self,
        resource_key: &str,
        owner: &str,
        ttl_ms: i64,
        now_ms: i64,
    ) -> Result<LeaseLock, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        if let Some(existing) = guard.locks.get(resource_key)
            && !existing.is_expired(now_ms)
            && existing.owner_principal != owner
        {
            return Err(RepositoryError::LockHeld {
                owner: existing.owner_principal.clone(),
                expires_at_ms: existing.expires_at_ms,
            });
        }

        guard.next_fencing_token += 1;
        let lock = LeaseLock {
            lock_id: Uuid::new_v4(),
            resource_key: resource_key.to_owned(),
            owner_principal: owner.to_owned(),
            fencing_token: guard.next_fencing_token,
            acquired_at_ms: now_ms,
            expires_at_ms: now_ms + ttl_ms.max(1),
        };
        guard.locks.insert(resource_key.to_owned(), lock.clone());
        Ok(lock)
    }

    fn renew(
        &self,
        resource_key: &str,
        owner: &str,
        fencing_token: i64,
        ttl_ms: i64,
        now_ms: i64,
    ) -> Result<LeaseLock, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        let Some(existing) = guard.locks.get_mut(resource_key) else {
            return Err(RepositoryError::NotFound(resource_key.to_owned()));
        };
        if !existing.is_valid_holder(owner, fencing_token, now_ms) {
            return Err(RepositoryError::LockMismatch);
        }
        existing.expires_at_ms = now_ms + ttl_ms.max(1);
        Ok(existing.clone())
    }

    fn release(
        &self,
        resource_key: &str,
        owner: &str,
        fencing_token: i64,
        now_ms: i64,
    ) -> Result<(), RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        let Some(existing) = guard.locks.get(resource_key) else {
            return Err(RepositoryError::NotFound(resource_key.to_owned()));
        };
        if !existing.is_valid_holder(owner, fencing_token, now_ms) {
            return Err(RepositoryError::LockMismatch);
        }
        guard.locks.remove(resource_key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::DesiredState;

    #[test]
    fn instance_cas_updates_and_rejects_stale_version() {
        let store = InMemoryStore::new();
        let id = Uuid::new_v4();
        let rec = InstanceRecord::new(id, "survival", 1_000);
        store.insert(rec.clone()).unwrap();

        let mut updated = rec;
        updated.desired_state = DesiredState::Running;
        let saved = store.update_cas(1, updated.clone()).unwrap();
        assert_eq!(saved.version, 2);

        let err = store.update_cas(1, updated).unwrap_err();
        assert_eq!(
            err,
            RepositoryError::VersionConflict {
                expected: 1,
                actual: 2
            }
        );
    }

    #[test]
    fn lease_lock_lifecycle_and_monotonic_fencing() {
        let store = InMemoryStore::new();
        let l1 = store.acquire("inst:1", "worker-a", 5_000, 1_000).unwrap();
        assert_eq!(l1.fencing_token, 1);

        let err = store
            .acquire("inst:1", "worker-b", 5_000, 2_000)
            .unwrap_err();
        assert!(matches!(err, RepositoryError::LockHeld { .. }));

        let renewed = store
            .renew("inst:1", "worker-a", l1.fencing_token, 5_000, 4_000)
            .unwrap();
        assert_eq!(renewed.expires_at_ms, 9_000);

        // After expiry, worker-b can acquire with a strictly higher fencing token.
        let l2 = store.acquire("inst:1", "worker-b", 5_000, 9_000).unwrap();
        assert!(l2.fencing_token > l1.fencing_token);

        assert_eq!(
            store.release("inst:1", "worker-a", l1.fencing_token, 9_100),
            Err(RepositoryError::LockMismatch)
        );
        store
            .release("inst:1", "worker-b", l2.fencing_token, 9_100)
            .unwrap();
    }
}
