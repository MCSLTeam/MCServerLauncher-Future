//! Official thin Rust SDK for out-of-process MCSL Future plugins.

pub mod extension;
pub mod manifest;
pub mod provider;
pub mod registry;

pub use extension::{ExtensionMount, FrontendExtension};
pub use manifest::{PLUGIN_PROTOCOL_VERSION, PluginError, PluginManifest};
pub use mcsl_protocol::PROTOCOL_VERSION;
pub use provider::{DeclarativeProvider, ProviderField, ProviderKind};
pub use registry::RegistryEntry;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_plugin_manifest_and_rejects_bad_ids() {
        let valid = PluginManifest {
            id: "mcsl.example-plugin".into(),
            name: "Example Plugin".into(),
            version: "1.0.0".into(),
            description: "Demo".into(),
            authors: vec!["MCSLTeam".into()],
            protocol_version: PROTOCOL_VERSION.into(),
            permissions: vec!["instance.read".into()],
            hooks: vec!["instance.started".into()],
            frontend_entry: Some("/extensions/example/index.js".into()),
        };
        assert!(valid.validate().is_ok());

        let mut bad_id = valid.clone();
        bad_id.id = "Bad ID!".into();
        assert_eq!(bad_id.validate(), Err(PluginError::InvalidId));

        let mut bad_proto = valid;
        bad_proto.protocol_version = "1.0.0".into();
        assert!(matches!(
            bad_proto.validate(),
            Err(PluginError::IncompatibleProtocol { .. })
        ));
    }

    #[test]
    fn round_trips_provider_extension_and_registry_entry() {
        let provider = DeclarativeProvider {
            id: "fastmirror".into(),
            plugin_id: "mcsl.downloads".into(),
            kind: ProviderKind::DownloadSource,
            display_name: "FastMirror".into(),
            description: "Minecraft core mirror".into(),
            fields: vec![ProviderField {
                key: "channel".into(),
                label: "Channel".into(),
                field_type: "select".into(),
                required: true,
                default_value: Some(json!("release")),
            }],
            metadata: json!({ "region": "cn" }),
        };
        assert!(provider.validate().is_ok());
        let json = serde_json::to_string(&provider).expect("serialize");
        let parsed: DeclarativeProvider = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, provider);

        let ext = FrontendExtension {
            plugin_id: "mcsl.downloads".into(),
            title: "Downloads".into(),
            entry_url: "https://example.com/ext.js".into(),
            mount: ExtensionMount::Page,
            version: "1.0.0".into(),
            integrity: None,
        };
        let ext_json = serde_json::to_string(&ext).expect("serialize");
        let parsed_ext: FrontendExtension = serde_json::from_str(&ext_json).expect("deserialize");
        assert_eq!(parsed_ext, ext);
    }
}
