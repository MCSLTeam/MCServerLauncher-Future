use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionMount {
    Page,
    InstanceTab,
    SettingsSection,
    HomeWidget,
}

/// Frontend extension bundle descriptor returned by `mcsl.extension.frontend.get`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontendExtension {
    pub plugin_id: String,
    pub title: String,
    pub entry_url: String,
    pub mount: ExtensionMount,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub integrity: Option<String>,
}
