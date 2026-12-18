use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::manifest::PluginError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    DownloadSource,
    InstanceTemplate,
    RuntimeDetector,
    ExtensionWidget,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderField {
    pub key: String,
    pub label: String,
    pub field_type: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default_value: Option<Value>,
}

/// Declarative provider schema served through `mcsl.provider.{list, get}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclarativeProvider {
    pub id: String,
    pub plugin_id: String,
    pub kind: ProviderKind,
    pub display_name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub fields: Vec<ProviderField>,
    #[serde(default)]
    pub metadata: Value,
}

impl DeclarativeProvider {
    pub fn validate(&self) -> Result<(), PluginError> {
        if self.id.trim().is_empty() {
            return Err(PluginError::EmptyProviderId);
        }
        Ok(())
    }
}
