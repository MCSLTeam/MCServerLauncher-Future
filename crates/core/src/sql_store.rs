//! SeaORM-backed persistent storage (SQLite default, dialect-neutral schema for PostgreSQL)
//! for `Instance`, `Runtime`, `Operation`, and `LeaseLock` domain records.

use sea_orm::{
    ActiveModelTrait, ConnectionTrait, Database, DatabaseConnection, DbBackend, EntityTrait, Set,
    Statement,
};
use uuid::Uuid;

use crate::domain::{
    DesiredState, InstanceRecord, LeaseLock, ObservedProcessState, OperationRecord,
    OperationStatus, ServiceHealthState,
};
use crate::repository::{
    DaemonStore, InMemoryStore, InstanceRepository, LeaseLockRepository, OperationRepository,
    RepositoryError,
};

pub mod instance_entity {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "instances")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub name: String,
        pub desired_state: String,
        pub observed_state: String,
        pub health_state: String,
        pub runtime_id: Option<String>,
        pub version: i64,
        pub created_at_ms: i64,
        pub updated_at_ms: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod runtime_entity {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "runtimes")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub kind: String,
        pub version: String,
        pub executable_path: String,
        pub is_default: bool,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod operation_entity {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "operations")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub kind: String,
        pub status: String,
        pub stage: String,
        pub progress_json: String,
        pub version: i64,
        pub error_code: Option<String>,
        pub created_at_ms: i64,
        pub updated_at_ms: i64,
        pub completed_at_ms: Option<i64>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod lease_lock_entity {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "lease_locks")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub resource_key: String,
        pub lock_id: String,
        pub owner_principal: String,
        pub fencing_token: i64,
        pub acquired_at_ms: i64,
        pub expires_at_ms: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod kv_entity {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "kv_state")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub key: String,
        pub value_json: String,
        pub updated_at_ms: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}
/// and dialect-neutral schemas compatible with PostgreSQL.
#[derive(Clone)]
pub struct SeaOrmStore {
    db: DatabaseConnection,
}

impl SeaOrmStore {
    /// Connect to `database_url` and ensure all core tables exist.
    pub async fn connect(database_url: &str) -> Result<Self, sea_orm::DbErr> {
        let db = Database::connect(database_url).await?;
        let store = Self { db };
        store.ensure_schema().await?;
        Ok(store)
    }

    /// Return a reference to the underlying [`DatabaseConnection`].
    pub fn connection(&self) -> &DatabaseConnection {
        &self.db
    }

    /// Apply dialect-neutral idempotent table creation DDL.
    pub async fn ensure_schema(&self) -> Result<(), sea_orm::DbErr> {
        let backend = self.db.get_database_backend();
        let statements = [
            "CREATE TABLE IF NOT EXISTS instances (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                desired_state TEXT NOT NULL,
                observed_state TEXT NOT NULL,
                health_state TEXT NOT NULL,
                runtime_id TEXT,
                version BIGINT NOT NULL,
                created_at_ms BIGINT NOT NULL,
                updated_at_ms BIGINT NOT NULL
            )",
            "CREATE TABLE IF NOT EXISTS runtimes (
                id TEXT PRIMARY KEY NOT NULL,
                kind TEXT NOT NULL,
                version TEXT NOT NULL,
                executable_path TEXT NOT NULL,
                is_default BOOLEAN NOT NULL
            )",
            "CREATE TABLE IF NOT EXISTS operations (
                id TEXT PRIMARY KEY NOT NULL,
                kind TEXT NOT NULL,
                status TEXT NOT NULL,
                stage TEXT NOT NULL,
                progress_json TEXT NOT NULL,
                version BIGINT NOT NULL,
                error_code TEXT,
                created_at_ms BIGINT NOT NULL,
                updated_at_ms BIGINT NOT NULL,
                completed_at_ms BIGINT
            )",
            "CREATE TABLE IF NOT EXISTS lease_locks (
                resource_key TEXT PRIMARY KEY NOT NULL,
                lock_id TEXT NOT NULL,
                owner_principal TEXT NOT NULL,
                fencing_token BIGINT NOT NULL,
                acquired_at_ms BIGINT NOT NULL,
                expires_at_ms BIGINT NOT NULL
            )",
            "CREATE TABLE IF NOT EXISTS kv_state (
                key TEXT PRIMARY KEY NOT NULL,
                value_json TEXT NOT NULL,
                updated_at_ms BIGINT NOT NULL
            )",
        ];
        for sql in statements {
            self.db
                .execute(Statement::from_string(backend, sql.to_owned()))
                .await?;
        }
        Ok(())
    }

    /// Insert a new instance record.
    pub async fn insert_instance(
        &self,
        record: &InstanceRecord,
    ) -> Result<InstanceRecord, RepositoryError> {
        if instance_entity::Entity::find_by_id(record.id.to_string())
            .one(&self.db)
            .await
            .ok()
            .flatten()
            .is_some()
        {
            return Err(RepositoryError::AlreadyExists(record.id.to_string()));
        }
        let active = instance_entity::ActiveModel {
            id: Set(record.id.to_string()),
            name: Set(record.name.clone()),
            desired_state: Set(enum_to_str(&record.desired_state)),
            observed_state: Set(enum_to_str(&record.observed_state)),
            health_state: Set(enum_to_str(&record.health_state)),
            runtime_id: Set(record.runtime_id.map(|u| u.to_string())),
            version: Set(record.version),
            created_at_ms: Set(record.created_at_ms),
            updated_at_ms: Set(record.updated_at_ms),
        };
        active
            .insert(&self.db)
            .await
            .map_err(|e| RepositoryError::AlreadyExists(e.to_string()))?;
        Ok(record.clone())
    }

    /// Fetch an instance record by ID.
    pub async fn get_instance(&self, id: Uuid) -> Option<InstanceRecord> {
        let model = instance_entity::Entity::find_by_id(id.to_string())
            .one(&self.db)
            .await
            .ok()??;
        model_to_instance(model)
    }

    /// Update an instance record enforcing optimistic CAS on `expected_version`.
    pub async fn update_instance_cas(
        &self,
        expected_version: i64,
        mut record: InstanceRecord,
    ) -> Result<InstanceRecord, RepositoryError> {
        let Some(existing) = instance_entity::Entity::find_by_id(record.id.to_string())
            .one(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?
        else {
            return Err(RepositoryError::NotFound(record.id.to_string()));
        };

        if existing.version != expected_version {
            return Err(RepositoryError::VersionConflict {
                expected: expected_version,
                actual: existing.version,
            });
        }

        record.version = expected_version + 1;
        let mut active: instance_entity::ActiveModel = existing.into();
        active.name = Set(record.name.clone());
        active.desired_state = Set(enum_to_str(&record.desired_state));
        active.observed_state = Set(enum_to_str(&record.observed_state));
        active.health_state = Set(enum_to_str(&record.health_state));
        active.runtime_id = Set(record.runtime_id.map(|u| u.to_string()));
        active.version = Set(record.version);
        active.updated_at_ms = Set(record.updated_at_ms);
        active
            .update(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        Ok(record)
    }

    /// Acquire or re-acquire an expired TTL lease lock with a strictly monotonic fencing token.
    pub async fn acquire_lock(
        &self,
        resource_key: &str,
        owner: &str,
        ttl_ms: i64,
        now_ms: i64,
    ) -> Result<LeaseLock, RepositoryError> {
        let existing = lease_lock_entity::Entity::find_by_id(resource_key.to_owned())
            .one(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?;

        let next_token = match &existing {
            Some(row) => {
                if now_ms < row.expires_at_ms && row.owner_principal != owner {
                    return Err(RepositoryError::LockHeld {
                        owner: row.owner_principal.clone(),
                        expires_at_ms: row.expires_at_ms,
                    });
                }
                row.fencing_token + 1
            }
            None => 1,
        };

        let lock = LeaseLock {
            lock_id: Uuid::new_v4(),
            resource_key: resource_key.to_owned(),
            owner_principal: owner.to_owned(),
            fencing_token: next_token,
            acquired_at_ms: now_ms,
            expires_at_ms: now_ms + ttl_ms.max(1),
        };

        match existing {
            Some(row) => {
                let mut active: lease_lock_entity::ActiveModel = row.into();
                active.lock_id = Set(lock.lock_id.to_string());
                active.owner_principal = Set(lock.owner_principal.clone());
                active.fencing_token = Set(lock.fencing_token);
                active.acquired_at_ms = Set(lock.acquired_at_ms);
                active.expires_at_ms = Set(lock.expires_at_ms);
                active
                    .update(&self.db)
                    .await
                    .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
            }
            None => {
                let active = lease_lock_entity::ActiveModel {
                    resource_key: Set(lock.resource_key.clone()),
                    lock_id: Set(lock.lock_id.to_string()),
                    owner_principal: Set(lock.owner_principal.clone()),
                    fencing_token: Set(lock.fencing_token),
                    acquired_at_ms: Set(lock.acquired_at_ms),
                    expires_at_ms: Set(lock.expires_at_ms),
                };
                active
                    .insert(&self.db)
                    .await
                    .map_err(|e| RepositoryError::AlreadyExists(e.to_string()))?;
            }
        }
        Ok(lock)
    }

    /// Expose backend kind (useful for tests asserting SQLite/Postgres neutrality).
    pub fn backend(&self) -> DbBackend {
        self.db.get_database_backend()
    }

    pub async fn list_instances(&self) -> Vec<InstanceRecord> {
        let mut items: Vec<_> = instance_entity::Entity::find()
            .all(&self.db)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter_map(model_to_instance)
            .collect();
        items.sort_by_key(|r| r.id);
        items
    }

    pub async fn remove_instance(&self, id: Uuid) -> Result<InstanceRecord, RepositoryError> {
        let Some(existing) = instance_entity::Entity::find_by_id(id.to_string())
            .one(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?
        else {
            return Err(RepositoryError::NotFound(id.to_string()));
        };
        let record = model_to_instance(existing.clone())
            .ok_or_else(|| RepositoryError::NotFound(id.to_string()))?;
        let active: instance_entity::ActiveModel = existing.into();
        active
            .delete(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        Ok(record)
    }

    pub async fn get_operation(&self, id: Uuid) -> Option<OperationRecord> {
        let model = operation_entity::Entity::find_by_id(id.to_string())
            .one(&self.db)
            .await
            .ok()??;
        model_to_operation(model)
    }

    pub async fn list_operations(&self) -> Vec<OperationRecord> {
        let mut items: Vec<_> = operation_entity::Entity::find()
            .all(&self.db)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter_map(model_to_operation)
            .collect();
        items.sort_by_key(|r| r.id);
        items
    }

    pub async fn upsert_operation(
        &self,
        record: &OperationRecord,
    ) -> Result<OperationRecord, RepositoryError> {
        let progress_json =
            serde_json::to_string(&record.progress).unwrap_or_else(|_| "{}".to_owned());
        match operation_entity::Entity::find_by_id(record.id.to_string())
            .one(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?
        {
            Some(existing) => {
                let mut active: operation_entity::ActiveModel = existing.into();
                active.kind = Set(record.kind.clone());
                active.status = Set(enum_to_str(&record.status));
                active.stage = Set(record.stage.clone());
                active.progress_json = Set(progress_json);
                active.version = Set(record.version);
                active.error_code = Set(record.error_code.clone());
                active.updated_at_ms = Set(record.updated_at_ms);
                active.completed_at_ms = Set(record.completed_at_ms);
                active
                    .update(&self.db)
                    .await
                    .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
            }
            None => {
                let active = operation_entity::ActiveModel {
                    id: Set(record.id.to_string()),
                    kind: Set(record.kind.clone()),
                    status: Set(enum_to_str(&record.status)),
                    stage: Set(record.stage.clone()),
                    progress_json: Set(progress_json),
                    version: Set(record.version),
                    error_code: Set(record.error_code.clone()),
                    created_at_ms: Set(record.created_at_ms),
                    updated_at_ms: Set(record.updated_at_ms),
                    completed_at_ms: Set(record.completed_at_ms),
                };
                active
                    .insert(&self.db)
                    .await
                    .map_err(|e| RepositoryError::AlreadyExists(e.to_string()))?;
            }
        }
        Ok(record.clone())
    }

    pub async fn renew_lock(
        &self,
        resource_key: &str,
        owner: &str,
        fencing_token: i64,
        ttl_ms: i64,
        now_ms: i64,
    ) -> Result<LeaseLock, RepositoryError> {
        let Some(existing) = lease_lock_entity::Entity::find_by_id(resource_key.to_owned())
            .one(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?
        else {
            return Err(RepositoryError::NotFound(resource_key.to_owned()));
        };
        if existing.owner_principal != owner
            || existing.fencing_token != fencing_token
            || now_ms >= existing.expires_at_ms
        {
            return Err(RepositoryError::LockMismatch);
        }
        let mut lock = model_to_lock(existing.clone())
            .ok_or_else(|| RepositoryError::NotFound(resource_key.to_owned()))?;
        lock.expires_at_ms = now_ms + ttl_ms.max(1);
        let mut active: lease_lock_entity::ActiveModel = existing.into();
        active.expires_at_ms = Set(lock.expires_at_ms);
        active
            .update(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        Ok(lock)
    }

    pub async fn release_lock(
        &self,
        resource_key: &str,
        owner: &str,
        fencing_token: i64,
        now_ms: i64,
    ) -> Result<(), RepositoryError> {
        let Some(existing) = lease_lock_entity::Entity::find_by_id(resource_key.to_owned())
            .one(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?
        else {
            return Err(RepositoryError::NotFound(resource_key.to_owned()));
        };
        if existing.owner_principal != owner
            || existing.fencing_token != fencing_token
            || now_ms >= existing.expires_at_ms
        {
            return Err(RepositoryError::LockMismatch);
        }
        let active: lease_lock_entity::ActiveModel = existing.into();
        active
            .delete(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        Ok(())
    }

    pub async fn set_kv(&self, key: &str, value_json: &str) -> Result<(), RepositoryError> {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        match kv_entity::Entity::find_by_id(key.to_owned())
            .one(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?
        {
            Some(existing) => {
                let mut active: kv_entity::ActiveModel = existing.into();
                active.value_json = Set(value_json.to_owned());
                active.updated_at_ms = Set(now_ms);
                active
                    .update(&self.db)
                    .await
                    .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
            }
            None => {
                let active = kv_entity::ActiveModel {
                    key: Set(key.to_owned()),
                    value_json: Set(value_json.to_owned()),
                    updated_at_ms: Set(now_ms),
                };
                active
                    .insert(&self.db)
                    .await
                    .map_err(|e| RepositoryError::AlreadyExists(e.to_string()))?;
            }
        }
        Ok(())
    }

    pub async fn get_kv(&self, key: &str) -> Option<String> {
        kv_entity::Entity::find_by_id(key.to_owned())
            .one(&self.db)
            .await
            .ok()??
            .value_json
            .into()
    }

    pub async fn delete_kv(&self, key: &str) -> Result<(), RepositoryError> {
        if let Some(existing) = kv_entity::Entity::find_by_id(key.to_owned())
            .one(&self.db)
            .await
            .map_err(|e| RepositoryError::NotFound(e.to_string()))?
        {
            let active: kv_entity::ActiveModel = existing.into();
            active
                .delete(&self.db)
                .await
                .map_err(|e| RepositoryError::NotFound(e.to_string()))?;
        }
        Ok(())
    }
}

fn model_to_operation(m: operation_entity::Model) -> Option<OperationRecord> {
    let progress: crate::domain::OperationProgress = serde_json::from_str(&m.progress_json).ok()?;
    Some(OperationRecord {
        id: Uuid::parse_str(&m.id).ok()?,
        kind: m.kind,
        status: str_to_enum::<OperationStatus>(&m.status)?,
        stage: m.stage,
        progress,
        version: m.version,
        error_code: m.error_code,
        created_at_ms: m.created_at_ms,
        updated_at_ms: m.updated_at_ms,
        completed_at_ms: m.completed_at_ms,
    })
}

fn model_to_lock(m: lease_lock_entity::Model) -> Option<LeaseLock> {
    Some(LeaseLock {
        lock_id: Uuid::parse_str(&m.lock_id).ok()?,
        resource_key: m.resource_key,
        owner_principal: m.owner_principal,
        fencing_token: m.fencing_token,
        acquired_at_ms: m.acquired_at_ms,
        expires_at_ms: m.expires_at_ms,
    })
}

/// Synchronous [`DaemonStore`] backed durably by a dedicated single-thread SQLite [`SeaOrmStore`] runtime.
pub struct SqliteStore {
    rt: tokio::runtime::Runtime,
    inner: SeaOrmStore,
}

impl SqliteStore {
    /// Open or create a SQLite database at `database_url` (e.g. `sqlite:///path/mcsl.db?mode=rwc`).
    pub fn open(database_url: &str) -> Result<Self, sea_orm::DbErr> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| sea_orm::DbErr::Custom(e.to_string()))?;
        let inner = if tokio::runtime::Handle::try_current().is_ok() {
            let url = database_url.to_owned();
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            std::thread::spawn(move || {
                let helper_rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| sea_orm::DbErr::Custom(e.to_string()));
                let res = helper_rt.and_then(|r| r.block_on(SeaOrmStore::connect(&url)));
                let _ = tx.send(res);
            });
            rx.recv()
                .map_err(|e| sea_orm::DbErr::Custom(e.to_string()))??
        } else {
            rt.block_on(SeaOrmStore::connect(database_url))?
        };
        Ok(Self { rt, inner })
    }

    /// Run a future on the dedicated SQLite thread.
    ///
    /// Uses a dedicated OS thread if currently inside a Tokio runtime to avoid nested `block_on`.
    fn exec<T: Send + 'static>(
        &self,
        op: impl FnOnce(SeaOrmStore) -> std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send>>
        + Send
        + 'static,
    ) -> T {
        let store = self.inner.clone();
        if tokio::runtime::Handle::try_current().is_ok() {
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("sqlite helper runtime");
                let res = rt.block_on(op(store));
                let _ = tx.send(res);
            });
            rx.recv().expect("sqlite worker panicked")
        } else {
            self.rt.block_on(op(store))
        }
    }
}

impl InstanceRepository for SqliteStore {
    fn get(&self, id: Uuid) -> Option<InstanceRecord> {
        self.exec(move |s| Box::pin(async move { s.get_instance(id).await }))
    }

    fn list(&self) -> Vec<InstanceRecord> {
        self.exec(move |s| Box::pin(async move { s.list_instances().await }))
    }

    fn insert(&self, record: InstanceRecord) -> Result<InstanceRecord, RepositoryError> {
        self.exec(move |s| Box::pin(async move { s.insert_instance(&record).await }))
    }

    fn update_cas(
        &self,
        expected_version: i64,
        record: InstanceRecord,
    ) -> Result<InstanceRecord, RepositoryError> {
        self.exec(move |s| {
            Box::pin(async move { s.update_instance_cas(expected_version, record).await })
        })
    }

    fn remove(&self, id: Uuid) -> Result<InstanceRecord, RepositoryError> {
        self.exec(move |s| Box::pin(async move { s.remove_instance(id).await }))
    }
}

impl OperationRepository for SqliteStore {
    fn get(&self, id: Uuid) -> Option<OperationRecord> {
        self.exec(move |s| Box::pin(async move { s.get_operation(id).await }))
    }

    fn list(&self) -> Vec<OperationRecord> {
        self.exec(move |s| Box::pin(async move { s.list_operations().await }))
    }

    fn upsert(&self, record: OperationRecord) -> Result<OperationRecord, RepositoryError> {
        self.exec(move |s| Box::pin(async move { s.upsert_operation(&record).await }))
    }
}

impl LeaseLockRepository for SqliteStore {
    fn acquire(
        &self,
        resource_key: &str,
        owner: &str,
        ttl_ms: i64,
        now_ms: i64,
    ) -> Result<LeaseLock, RepositoryError> {
        let key = resource_key.to_owned();
        let own = owner.to_owned();
        self.exec(move |s| {
            Box::pin(async move { s.acquire_lock(&key, &own, ttl_ms, now_ms).await })
        })
    }

    fn renew(
        &self,
        resource_key: &str,
        owner: &str,
        fencing_token: i64,
        ttl_ms: i64,
        now_ms: i64,
    ) -> Result<LeaseLock, RepositoryError> {
        let key = resource_key.to_owned();
        let own = owner.to_owned();
        self.exec(move |s| {
            Box::pin(async move {
                s.renew_lock(&key, &own, fencing_token, ttl_ms, now_ms)
                    .await
            })
        })
    }

    fn release(
        &self,
        resource_key: &str,
        owner: &str,
        fencing_token: i64,
        now_ms: i64,
    ) -> Result<(), RepositoryError> {
        let key = resource_key.to_owned();
        let own = owner.to_owned();
        self.exec(move |s| {
            Box::pin(async move { s.release_lock(&key, &own, fencing_token, now_ms).await })
        })
    }
}

impl DaemonStore for SqliteStore {
    fn set_kv(&self, key: &str, value: &str) -> Result<(), RepositoryError> {
        let k = key.to_owned();
        let v = value.to_owned();
        self.exec(move |s| Box::pin(async move { s.set_kv(&k, &v).await }))
    }

    fn get_kv(&self, key: &str) -> Option<String> {
        let k = key.to_owned();
        self.exec(move |s| Box::pin(async move { s.get_kv(&k).await }))
    }

    fn delete_kv(&self, key: &str) -> Result<(), RepositoryError> {
        let k = key.to_owned();
        self.exec(move |s| Box::pin(async move { s.delete_kv(&k).await }))
    }
}

/// Also keep `InMemoryStore` usable anywhere a generic `DaemonStore` is expected.
#[allow(dead_code)]
fn _assert_in_memory_impls_daemon_store() {
    fn assert_store<T: DaemonStore>() {}
    assert_store::<InMemoryStore>();
    assert_store::<SqliteStore>();
}

fn enum_to_str<T: serde::Serialize>(val: &T) -> String {
    serde_json::to_value(val)
        .ok()
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .unwrap_or_default()
}

fn str_to_enum<T: serde::de::DeserializeOwned>(s: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(s.to_owned())).ok()
}

fn model_to_instance(m: instance_entity::Model) -> Option<InstanceRecord> {
    Some(InstanceRecord {
        id: Uuid::parse_str(&m.id).ok()?,
        name: m.name,
        desired_state: str_to_enum::<DesiredState>(&m.desired_state)?,
        observed_state: str_to_enum::<ObservedProcessState>(&m.observed_state)?,
        health_state: str_to_enum::<ServiceHealthState>(&m.health_state)?,
        runtime_id: m.runtime_id.and_then(|s| Uuid::parse_str(&s).ok()),
        version: m.version,
        created_at_ms: m.created_at_ms,
        updated_at_ms: m.updated_at_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sqlite_in_memory_enforces_cas_and_monotonic_fencing() {
        let store = SeaOrmStore::connect("sqlite::memory:").await.unwrap();
        let id = Uuid::new_v4();
        let rec = InstanceRecord::new(id, "survival-sql", 1_000);
        store.insert_instance(&rec).await.unwrap();

        let fetched = store.get_instance(id).await.unwrap();
        assert_eq!(fetched.name, "survival-sql");
        assert_eq!(fetched.version, 1);

        let mut next = fetched;
        next.desired_state = DesiredState::Running;
        let saved = store.update_instance_cas(1, next.clone()).await.unwrap();
        assert_eq!(saved.version, 2);

        let err = store.update_instance_cas(1, next).await.unwrap_err();
        assert_eq!(
            err,
            RepositoryError::VersionConflict {
                expected: 1,
                actual: 2
            }
        );

        let l1 = store
            .acquire_lock("inst:sql", "worker-a", 5_000, 1_000)
            .await
            .unwrap();
        assert_eq!(l1.fencing_token, 1);
        assert!(
            store
                .acquire_lock("inst:sql", "worker-b", 5_000, 2_000)
                .await
                .is_err()
        );
        let l2 = store
            .acquire_lock("inst:sql", "worker-b", 5_000, 6_000)
            .await
            .unwrap();
        assert!(l2.fencing_token > l1.fencing_token);
    }

    #[test]
    fn sqlite_store_persists_instances_and_kv_across_reopen() {
        let dir = std::env::temp_dir().join(format!("mcsl_sqlite_store_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("mcsl.db");
        let url = format!("sqlite://{}?mode=rwc", db_path.display());
        let id = Uuid::new_v4();

        {
            let store = SqliteStore::open(&url).unwrap();
            InstanceRepository::insert(&store, InstanceRecord::new(id, "lobby", 1_000)).unwrap();
            store.set_kv("workflows", r#"{"count":1}"#).unwrap();
        }

        let reopened = SqliteStore::open(&url).unwrap();
        let fetched = InstanceRepository::get(&reopened, id).expect("instance should persist");
        assert_eq!(fetched.name, "lobby");
        assert_eq!(
            reopened.get_kv("workflows").as_deref(),
            Some(r#"{"count":1}"#)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
