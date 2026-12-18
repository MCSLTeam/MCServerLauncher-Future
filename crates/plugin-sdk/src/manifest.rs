use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const PLUGIN_PROTOCOL_VERSION: &str = mcsl_protocol::PROTOCOL_VERSION;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PluginError {
    #[error(
        "plugin id must not be empty and may only contain lowercase ASCII letters, digits, '-', '_', or '.'"
    )]
    InvalidId,
    #[error("plugin name must not be empty")]
    EmptyName,
    #[error("plugin version must not be empty")]
    EmptyVersion,
    #[error("protocol version mismatch: expected {expected}, got {actual}")]
    IncompatibleProtocol { expected: String, actual: String },
    #[error("provider id must not be empty")]
    EmptyProviderId,
}

/// Declarative manifest describing an out-of-process MCSL Future plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default = "default_protocol_version")]
    pub protocol_version: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub hooks: Vec<String>,
    #[serde(default)]
    pub frontend_entry: Option<String>,
}

fn default_protocol_version() -> String {
    PLUGIN_PROTOCOL_VERSION.to_string()
}

impl PluginManifest {
    pub fn validate(&self) -> Result<(), PluginError> {
        let valid_id = !self.id.is_empty()
            && self.id.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.')
            });
        if !valid_id {
            return Err(PluginError::InvalidId);
        }
        if self.name.trim().is_empty() {
            return Err(PluginError::EmptyName);
        }
        if self.version.trim().is_empty() {
            return Err(PluginError::EmptyVersion);
        }
        let expected_major = PLUGIN_PROTOCOL_VERSION.split('.').next().unwrap_or("2");
        let actual_major = self.protocol_version.split('.').next().unwrap_or("");
        if actual_major != expected_major {
            return Err(PluginError::IncompatibleProtocol {
                expected: PLUGIN_PROTOCOL_VERSION.to_string(),
                actual: self.protocol_version.clone(),
            });
        }
        Ok(())
    }
}
