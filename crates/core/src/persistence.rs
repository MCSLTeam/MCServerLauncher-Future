//! Persistent repository storage for `Instance`, `Operation`, and `LeaseLock` records.
//!
//! Uses atomic temp-file + `sync_all` + rename snapshots implementing the same
//! `InstanceRepository`, `OperationRepository`, and `LeaseLockRepository` traits as
//! `InMemoryStore` (ready to be swapped with a SeaORM SQLite/PostgreSQL backend).

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::{InstanceRecord, LeaseLock, OperationRecord};
use crate::repository::{
    InstanceRepository, LeaseLockRepository, OperationRepository, RepositoryError,
};

#[derive(Debug, Default, Serialize, Deserialize)]
struct PersistedSnapshot {
    instances: Vec<InstanceRecord>,
    operations: Vec<OperationRecord>,
    locks: Vec<LeaseLock>,
    next_fencing_token: i64,
}

/// Crash-safe file-backed store enforcing CAS versioning and monotonic lease fencing tokens.
pub struct FileBackedStore {
    path: PathBuf,
    state: RwLock<PersistedSnapshot>,
}

impl FileBackedStore {
    /// Open (or create) a persistent store at `path`, loading any existing snapshot.
    pub fn open(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let snapshot = if path.exists() {
            let bytes = fs::read(&path)?;
            serde_json::from_slice(&bytes).map_err(std::io::Error::other)?
        } else {
            PersistedSnapshot::default()
        };
        Ok(Self {
            path,
            state: RwLock::new(snapshot),
        })
    }

    fn flush_locked(&self, snap: &PersistedSnapshot) -> Result<(), RepositoryError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        }
        let tmp = self.path.with_extension("tmp");
        let bytes = serde_json::to_vec_pretty(snap)
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        let mut f = File::create(&tmp).map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        f.write_all(&bytes)
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        f.sync_all()
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        drop(f);
        fs::rename(&tmp, &self.path).map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        Ok(())
    }
}

impl InstanceRepository for FileBackedStore {
    fn get(&self, id: Uuid) -> Option<InstanceRecord> {
        self.state
            .read()
            .ok()?
            .instances
            .iter()
            .find(|r| r.id == id)
            .cloned()
    }

    fn list(&self) -> Vec<InstanceRecord> {
        let guard = self.state.read().expect("rwlock poisoned");
        let mut out = guard.instances.clone();
        out.sort_by_key(|r| (r.created_at_ms, r.id));
        out
    }

    fn insert(&self, record: InstanceRecord) -> Result<InstanceRecord, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        if guard.instances.iter().any(|r| r.id == record.id) {
            return Err(RepositoryError::AlreadyExists(record.id.to_string()));
        }
        guard.instances.push(record.clone());
        self.flush_locked(&guard)?;
        Ok(record)
    }

    fn update_cas(
        &self,
        expected_version: i64,
        mut record: InstanceRecord,
    ) -> Result<InstanceRecord, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        let Some(slot) = guard.instances.iter_mut().find(|r| r.id == record.id) else {
            return Err(RepositoryError::NotFound(record.id.to_string()));
        };
        if slot.version != expected_version {
            return Err(RepositoryError::VersionConflict {
                expected: expected_version,
                actual: slot.version,
            });
        }
        record.version = expected_version + 1;
        *slot = record.clone();
        self.flush_locked(&guard)?;
        Ok(record)
    }

    fn remove(&self, id: Uuid) -> Result<InstanceRecord, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        let Some(pos) = guard.instances.iter().position(|r| r.id == id) else {
            return Err(RepositoryError::NotFound(id.to_string()));
        };
        let removed = guard.instances.remove(pos);
        self.flush_locked(&guard)?;
        Ok(removed)
    }
}

impl OperationRepository for FileBackedStore {
    fn get(&self, id: Uuid) -> Option<OperationRecord> {
        self.state
            .read()
            .ok()?
            .operations
            .iter()
            .find(|r| r.id == id)
            .cloned()
    }

    fn list(&self) -> Vec<OperationRecord> {
        let guard = self.state.read().expect("rwlock poisoned");
        let mut out = guard.operations.clone();
        out.sort_by_key(|r| (r.created_at_ms, r.id));
        out
    }

    fn upsert(&self, record: OperationRecord) -> Result<OperationRecord, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        if let Some(slot) = guard.operations.iter_mut().find(|r| r.id == record.id) {
            *slot = record.clone();
        } else {
            guard.operations.push(record.clone());
        }
        self.flush_locked(&guard)?;
        Ok(record)
    }
}

impl LeaseLockRepository for FileBackedStore {
    fn acquire(
        &self,
        resource_key: &str,
        owner: &str,
        ttl_ms: i64,
        now_ms: i64,
    ) -> Result<LeaseLock, RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        if let Some(existing) = guard.locks.iter().find(|l| l.resource_key == resource_key)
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
        guard.locks.retain(|l| l.resource_key != resource_key);
        guard.locks.push(lock.clone());
        self.flush_locked(&guard)?;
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
        let Some(existing) = guard
            .locks
            .iter_mut()
            .find(|l| l.resource_key == resource_key)
        else {
            return Err(RepositoryError::NotFound(resource_key.to_owned()));
        };
        if !existing.is_valid_holder(owner, fencing_token, now_ms) {
            return Err(RepositoryError::LockMismatch);
        }
        existing.expires_at_ms = now_ms + ttl_ms.max(1);
        let updated = existing.clone();
        self.flush_locked(&guard)?;
        Ok(updated)
    }

    fn release(
        &self,
        resource_key: &str,
        owner: &str,
        fencing_token: i64,
        now_ms: i64,
    ) -> Result<(), RepositoryError> {
        let mut guard = self.state.write().expect("rwlock poisoned");
        let Some(pos) = guard
            .locks
            .iter()
            .position(|l| l.resource_key == resource_key)
        else {
            return Err(RepositoryError::NotFound(resource_key.to_owned()));
        };
        if !guard.locks[pos].is_valid_holder(owner, fencing_token, now_ms) {
            return Err(RepositoryError::LockMismatch);
        }
        guard.locks.remove(pos);
        self.flush_locked(&guard)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::DesiredState;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn persists_instances_cas_and_fencing_across_reopen() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("mcsl_store_{nanos}/state.json"));

        let id = Uuid::new_v4();
        {
            let store = FileBackedStore::open(&path).unwrap();
            let rec = InstanceRecord::new(id, "persisted-smp", 1_000);
            store.insert(rec.clone()).unwrap();
            let mut next = rec;
            next.desired_state = DesiredState::Running;
            let saved = store.update_cas(1, next).unwrap();
            assert_eq!(saved.version, 2);

            let l1 = store.acquire("inst:p", "node-a", 5_000, 1_000).unwrap();
            assert_eq!(l1.fencing_token, 1);
        }

        // Reopen from disk and verify state survived.
        {
            let reopened = FileBackedStore::open(&path).unwrap();
            let inst = InstanceRepository::get(&reopened, id).unwrap();
            assert_eq!(inst.name, "persisted-smp");
            assert_eq!(inst.version, 2);
            assert_eq!(inst.desired_state, DesiredState::Running);

            let err = reopened.update_cas(1, inst).unwrap_err();
            assert_eq!(
                err,
                RepositoryError::VersionConflict {
                    expected: 1,
                    actual: 2
                }
            );

            let l2 = reopened.acquire("inst:p", "node-b", 5_000, 7_000).unwrap();
            assert_eq!(l2.fencing_token, 2);
        }

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
