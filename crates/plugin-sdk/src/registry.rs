use serde::{Deserialize, Serialize};

use crate::manifest::PluginManifest;

/// Signed catalog entry published in a plugin registry index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryEntry {
    pub manifest: PluginManifest,
    pub download_url: String,
    pub sha256: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub categories: Vec<String>,
}
