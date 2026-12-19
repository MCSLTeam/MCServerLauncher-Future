//! Node registry and Trust-On-First-Use (TOFU) certificate fingerprint pinning for `mcsl-client`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Registered remote or local `mcsl-daemon` node entry (credential-free projection).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonNode {
    pub id: Uuid,
    pub name: String,
    /// Upstream WebSocket base URL, e.g. `ws://127.0.0.1:11452/api/v2`.
    pub endpoint_url: String,
    /// Pinned SHA-256 TLS certificate fingerprint established via TOFU.
    pub tofu_fingerprint: Option<String>,
}

impl DaemonNode {
    pub fn new(id: Uuid, name: impl Into<String>, endpoint_url: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            endpoint_url: endpoint_url.into(),
            tofu_fingerprint: None,
        }
    }
}

/// Result of checking a daemon's presented TLS fingerprint against TOFU state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TofuDecision {
    /// No fingerprint was previously pinned; the presented fingerprint has now been pinned.
    TrustedNew,
    /// Presented fingerprint matches the pinned value.
    Matched,
    /// Presented fingerprint differs from the pinned value (possible MITM or cert rotation).
    Mismatch { expected: String, actual: String },
    /// Node ID is not registered in this client.
    NodeNotFound,
}

/// Thread-safe registry of known `mcsl-daemon` nodes with optional atomic JSON file persistence.
#[derive(Debug, Default)]
pub struct NodeRegistry {
    nodes: RwLock<HashMap<Uuid, DaemonNode>>,
    persist_path: Option<PathBuf>,
}

impl NodeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Open or create a persistently backed node registry stored as JSON at `path`.
    pub fn open(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let mut map = HashMap::new();
        if path.exists() {
            let raw = std::fs::read_to_string(&path)?;
            if !raw.trim().is_empty() {
                let items: Vec<DaemonNode> = serde_json::from_str(&raw).map_err(|e| {
                    std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string())
                })?;
                for node in items {
                    map.insert(node.id, node);
                }
            }
        }
        Ok(Self {
            nodes: RwLock::new(map),
            persist_path: Some(path),
        })
    }

    fn persist_snapshot(&self, guard: &HashMap<Uuid, DaemonNode>) {
        let Some(path) = &self.persist_path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut items: Vec<_> = guard.values().cloned().collect();
        items.sort_by_key(|n| (n.name.clone(), n.id));
        let Ok(json) = serde_json::to_string_pretty(&items) else {
            return;
        };
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }

    pub fn upsert(&self, node: DaemonNode) -> DaemonNode {
        let mut guard = self.nodes.write().expect("rwlock poisoned");
        guard.insert(node.id, node.clone());
        self.persist_snapshot(&guard);
        node
    }

    pub fn get(&self, id: Uuid) -> Option<DaemonNode> {
        self.nodes
            .read()
            .expect("rwlock poisoned")
            .get(&id)
            .cloned()
    }

    pub fn list(&self) -> Vec<DaemonNode> {
        let guard = self.nodes.read().expect("rwlock poisoned");
        let mut items: Vec<_> = guard.values().cloned().collect();
        items.sort_by_key(|n| (n.name.clone(), n.id));
        items
    }

    pub fn remove(&self, id: Uuid) -> Option<DaemonNode> {
        let mut guard = self.nodes.write().expect("rwlock poisoned");
        let removed = guard.remove(&id);
        if removed.is_some() {
            self.persist_snapshot(&guard);
        }
        removed
    }

    /// Verify a presented TLS fingerprint against the node's pinned TOFU fingerprint.
    ///
    /// Pins the fingerprint on first contact if none is stored yet.
    pub fn verify_or_pin_tofu(&self, id: Uuid, fingerprint: &str) -> TofuDecision {
        let mut guard = self.nodes.write().expect("rwlock poisoned");
        let Some(node) = guard.get_mut(&id) else {
            return TofuDecision::NodeNotFound;
        };

        match &node.tofu_fingerprint {
            None => {
                node.tofu_fingerprint = Some(fingerprint.to_owned());
                self.persist_snapshot(&guard);
                TofuDecision::TrustedNew
            }
            Some(expected) if expected == fingerprint => TofuDecision::Matched,
            Some(expected) => TofuDecision::Mismatch {
                expected: expected.clone(),
                actual: fingerprint.to_owned(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tofu_pins_first_fingerprint_and_detects_mismatch() {
        let registry = NodeRegistry::new();
        let id = Uuid::new_v4();
        registry.upsert(DaemonNode::new(id, "local", "ws://127.0.0.1:11452/api/v2"));

        assert_eq!(
            registry.verify_or_pin_tofu(id, "sha256:aaa"),
            TofuDecision::TrustedNew
        );
        assert_eq!(
            registry.verify_or_pin_tofu(id, "sha256:aaa"),
            TofuDecision::Matched
        );
        assert_eq!(
            registry.verify_or_pin_tofu(id, "sha256:bbb"),
            TofuDecision::Mismatch {
                expected: "sha256:aaa".into(),
                actual: "sha256:bbb".into(),
            }
        );
        assert_eq!(
            registry.verify_or_pin_tofu(Uuid::new_v4(), "sha256:aaa"),
            TofuDecision::NodeNotFound
        );
    }

    #[test]
    fn persists_nodes_and_tofu_pin_across_reopen() {
        let dir = std::env::temp_dir().join(format!("mcsl_client_reg_{}", Uuid::new_v4()));
        let file = dir.join("nodes.json");
        let id = Uuid::new_v4();

        {
            let reg = NodeRegistry::open(&file).unwrap();
            reg.upsert(DaemonNode::new(
                id,
                "prod",
                "wss://example.com:11452/api/v2",
            ));
            assert_eq!(
                reg.verify_or_pin_tofu(id, "sha256:deadbeef"),
                TofuDecision::TrustedNew
            );
        }

        let reopened = NodeRegistry::open(&file).unwrap();
        let node = reopened.get(id).expect("node should persist");
        assert_eq!(node.name, "prod");
        assert_eq!(node.tofu_fingerprint.as_deref(), Some("sha256:deadbeef"));
        assert_eq!(
            reopened.verify_or_pin_tofu(id, "sha256:deadbeef"),
            TofuDecision::Matched
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
