//! Scoped short-lived access token store for `/api/v2` authentication and permission checks.

use std::collections::HashMap;
use std::sync::Mutex;

use uuid::Uuid;

/// Issued access token metadata and effective permission snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenRecord {
    pub token: String,
    pub permissions: Vec<String>,
    pub expires_at_ms: i64,
}

impl TokenRecord {
    pub const fn is_expired(&self, now_ms: i64) -> bool {
        now_ms >= self.expires_at_ms
    }

    pub fn allows(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == "*" || p == permission)
    }
}

/// Thread-safe in-memory token issuer/verifier.
#[derive(Default)]
pub struct AuthManager {
    tokens: Mutex<HashMap<String, TokenRecord>>,
}

impl AuthManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register an explicit token string (e.g. a configured bootstrap root token).
    pub fn register_token(
        &self,
        token: impl Into<String>,
        permissions: Vec<String>,
        expires_at_ms: i64,
    ) -> TokenRecord {
        let token = token.into();
        let record = TokenRecord {
            token: token.clone(),
            permissions,
            expires_at_ms,
        };
        let mut guard = self.tokens.lock().expect("mutex poisoned");
        guard.insert(token, record.clone());
        record
    }

    /// Issue a new random scoped token valid for `ttl_ms` milliseconds.
    pub fn issue(&self, permissions: Vec<String>, ttl_ms: i64, now_ms: i64) -> TokenRecord {
        let token = format!("mcsl_{}", Uuid::new_v4().simple());
        let record = TokenRecord {
            token: token.clone(),
            permissions,
            expires_at_ms: now_ms + ttl_ms.max(1_000),
        };
        let mut guard = self.tokens.lock().expect("mutex poisoned");
        guard.insert(token, record.clone());
        record
    }

    /// Verify a token string, returning its record if valid and unexpired.
    pub fn verify(&self, token: &str, now_ms: i64) -> Option<TokenRecord> {
        let mut guard = self.tokens.lock().expect("mutex poisoned");
        let rec = guard.get(token)?;
        if rec.is_expired(now_ms) {
            guard.remove(token);
            return None;
        }
        Some(rec.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_verifies_checks_permissions_and_expires() {
        let auth = AuthManager::new();
        let rec = auth.issue(vec!["mcsl.daemon.ping".into()], 5_000, 1_000);
        assert!(rec.allows("mcsl.daemon.ping"));
        assert!(!rec.allows("mcsl.file.delete"));

        assert!(auth.verify(&rec.token, 5_999).is_some());
        assert!(auth.verify(&rec.token, 6_000).is_none());
        assert!(auth.verify("unknown", 2_000).is_none());
    }
}
