//! Node registry and Trust-On-First-Use (TOFU) certificate fingerprint pinning for `mcsl-client`.

use std::collections::HashMap;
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

/// Thread-safe registry of known `mcsl-daemon` nodes.
#[derive(Debug, Default)]
pub struct NodeRegistry {
    nodes: RwLock<HashMap<Uuid, DaemonNode>>,
}

impl NodeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert(&self, node: DaemonNode) -> DaemonNode {
        let mut guard = self.nodes.write().expect("rwlock poisoned");
        guard.insert(node.id, node.clone());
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
        self.nodes.write().expect("rwlock poisoned").remove(&id)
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
}
