//! Frozen MFP v2 runtime catalog (21 groups, 106 built-in RPCs) and `rpc.discover` document.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::PROTOCOL_VERSION;

/// Total number of frozen built-in RPC methods in MFP v2.
pub const BUILTIN_RPC_COUNT: usize = 106;

/// Logical group classification for the 106 built-in RPC methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RpcGroup {
    Auth,
    Daemon,
    Discovery,
    Events,
    System,
    Runtime,
    FilesAndDirectories,
    InstancesAndConsole,
    ExtensionsAndRegistry,
    HooksAndLocks,
    Operations,
    Download,
    Provisioning,
    Backup,
    Schedule,
    Audit,
    Automation,
    Monitoring,
}

/// Static descriptor for one built-in MFP v2 JSON-RPC 2.0 method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RpcMethodSpec {
    pub name: &'static str,
    pub group: RpcGroup,
    pub mutating: bool,
    pub asynchronous: bool,
}

const fn m(
    name: &'static str,
    group: RpcGroup,
    mutating: bool,
    asynchronous: bool,
) -> RpcMethodSpec {
    RpcMethodSpec {
        name,
        group,
        mutating,
        asynchronous,
    }
}

/// Complete frozen catalog of all 106 built-in MFP v2 RPC methods.
pub const BUILTIN_RPC_METHODS: [RpcMethodSpec; BUILTIN_RPC_COUNT] = [
    // 1. Auth (2)
    m("mcsl.auth.permissions.get", RpcGroup::Auth, false, false),
    m("mcsl.auth.token.issue", RpcGroup::Auth, true, false),
    // 2. Daemon (2)
    m("mcsl.daemon.ping", RpcGroup::Daemon, false, false),
    m("mcsl.daemon.shutdown.request", RpcGroup::Daemon, true, true),
    // 3. Discovery (1)
    m("rpc.discover", RpcGroup::Discovery, false, false),
    // 4. Events (5)
    m("mcsl.event.subscribe", RpcGroup::Events, false, false),
    m("mcsl.event.unsubscribe", RpcGroup::Events, false, false),
    m("mcsl.event.replay", RpcGroup::Events, false, false),
    m(
        "mcsl.instance.event-rules.get",
        RpcGroup::Events,
        false,
        false,
    ),
    m(
        "mcsl.instance.event-rules.update",
        RpcGroup::Events,
        true,
        false,
    ),
    // 5. System (1)
    m("mcsl.system.info.get", RpcGroup::System, false, false),
    // 6-9. Runtime (12)
    m("mcsl.runtime.list", RpcGroup::Runtime, false, false),
    m("mcsl.runtime.get", RpcGroup::Runtime, false, false),
    m("mcsl.runtime.detect", RpcGroup::Runtime, false, false),
    m("mcsl.runtime.register", RpcGroup::Runtime, true, false),
    m("mcsl.runtime.remove", RpcGroup::Runtime, true, false),
    m(
        "mcsl.runtime.catalog.query",
        RpcGroup::Runtime,
        false,
        false,
    ),
    m("mcsl.runtime.install.plan", RpcGroup::Runtime, false, false),
    m(
        "mcsl.runtime.install.execute",
        RpcGroup::Runtime,
        true,
        true,
    ),
    m("mcsl.runtime.default.get", RpcGroup::Runtime, false, false),
    m("mcsl.runtime.default.set", RpcGroup::Runtime, true, false),
    m("mcsl.runtime.binding.get", RpcGroup::Runtime, false, false),
    m("mcsl.runtime.binding.set", RpcGroup::Runtime, true, false),
    // 10. Files & Directories (20)
    m(
        "mcsl.directory.list",
        RpcGroup::FilesAndDirectories,
        false,
        false,
    ),
    m(
        "mcsl.directory.info.get",
        RpcGroup::FilesAndDirectories,
        false,
        false,
    ),
    m(
        "mcsl.directory.create",
        RpcGroup::FilesAndDirectories,
        true,
        false,
    ),
    m(
        "mcsl.directory.copy",
        RpcGroup::FilesAndDirectories,
        true,
        true,
    ),
    m(
        "mcsl.directory.move",
        RpcGroup::FilesAndDirectories,
        true,
        true,
    ),
    m(
        "mcsl.directory.rename",
        RpcGroup::FilesAndDirectories,
        true,
        false,
    ),
    m(
        "mcsl.directory.delete",
        RpcGroup::FilesAndDirectories,
        true,
        true,
    ),
    m(
        "mcsl.file.info.get",
        RpcGroup::FilesAndDirectories,
        false,
        false,
    ),
    m(
        "mcsl.file.read",
        RpcGroup::FilesAndDirectories,
        false,
        false,
    ),
    m(
        "mcsl.file.write",
        RpcGroup::FilesAndDirectories,
        true,
        false,
    ),
    m("mcsl.file.copy", RpcGroup::FilesAndDirectories, true, true),
    m("mcsl.file.move", RpcGroup::FilesAndDirectories, true, true),
    m(
        "mcsl.file.rename",
        RpcGroup::FilesAndDirectories,
        true,
        false,
    ),
    m(
        "mcsl.file.delete",
        RpcGroup::FilesAndDirectories,
        true,
        false,
    ),
    m(
        "mcsl.file.upload.open",
        RpcGroup::FilesAndDirectories,
        true,
        false,
    ),
    m(
        "mcsl.file.upload.close",
        RpcGroup::FilesAndDirectories,
        true,
        false,
    ),
    m(
        "mcsl.file.upload.cancel",
        RpcGroup::FilesAndDirectories,
        true,
        false,
    ),
    m(
        "mcsl.file.download.open",
        RpcGroup::FilesAndDirectories,
        false,
        false,
    ),
    m(
        "mcsl.file.download.read",
        RpcGroup::FilesAndDirectories,
        false,
        false,
    ),
    m(
        "mcsl.file.download.close",
        RpcGroup::FilesAndDirectories,
        false,
        false,
    ),
    // 11. Instances & Console (17)
    m(
        "mcsl.instance.catalog.get",
        RpcGroup::InstancesAndConsole,
        false,
        false,
    ),
    m(
        "mcsl.instance.create",
        RpcGroup::InstancesAndConsole,
        true,
        false,
    ),
    m(
        "mcsl.instance.remove",
        RpcGroup::InstancesAndConsole,
        true,
        false,
    ),
    m(
        "mcsl.instance.start",
        RpcGroup::InstancesAndConsole,
        true,
        true,
    ),
    m(
        "mcsl.instance.stop",
        RpcGroup::InstancesAndConsole,
        true,
        true,
    ),
    m(
        "mcsl.instance.restart",
        RpcGroup::InstancesAndConsole,
        true,
        true,
    ),
    m(
        "mcsl.instance.halt",
        RpcGroup::InstancesAndConsole,
        true,
        true,
    ),
    m(
        "mcsl.instance.process.get",
        RpcGroup::InstancesAndConsole,
        false,
        false,
    ),
    m(
        "mcsl.instance.command.send",
        RpcGroup::InstancesAndConsole,
        true,
        false,
    ),
    m(
        "mcsl.instance.log.get",
        RpcGroup::InstancesAndConsole,
        false,
        false,
    ),
    m(
        "mcsl.instance.report.get",
        RpcGroup::InstancesAndConsole,
        false,
        false,
    ),
    m(
        "mcsl.instance.report.list",
        RpcGroup::InstancesAndConsole,
        false,
        false,
    ),
    m(
        "mcsl.instance.settings.get",
        RpcGroup::InstancesAndConsole,
        false,
        false,
    ),
    m(
        "mcsl.instance.settings.update",
        RpcGroup::InstancesAndConsole,
        true,
        false,
    ),
    m(
        "mcsl.instance.console.open",
        RpcGroup::InstancesAndConsole,
        true,
        false,
    ),
    m(
        "mcsl.instance.console.resize",
        RpcGroup::InstancesAndConsole,
        true,
        false,
    ),
    m(
        "mcsl.instance.console.close",
        RpcGroup::InstancesAndConsole,
        true,
        false,
    ),
    // 12. Web Extensions, Declarative Providers & Registry (5)
    m(
        "mcsl.extension.frontend.get",
        RpcGroup::ExtensionsAndRegistry,
        false,
        false,
    ),
    m(
        "mcsl.provider.list",
        RpcGroup::ExtensionsAndRegistry,
        false,
        false,
    ),
    m(
        "mcsl.provider.get",
        RpcGroup::ExtensionsAndRegistry,
        false,
        false,
    ),
    m(
        "mcsl.registry.list",
        RpcGroup::ExtensionsAndRegistry,
        false,
        false,
    ),
    m(
        "mcsl.registry.update",
        RpcGroup::ExtensionsAndRegistry,
        true,
        false,
    ),
    // 13. Hooks, Webhooks & Locks (7)
    m("mcsl.hook.list", RpcGroup::HooksAndLocks, false, false),
    m("mcsl.webhook.list", RpcGroup::HooksAndLocks, false, false),
    m("mcsl.webhook.upsert", RpcGroup::HooksAndLocks, true, false),
    m("mcsl.webhook.delete", RpcGroup::HooksAndLocks, true, false),
    m("mcsl.lock.acquire", RpcGroup::HooksAndLocks, true, false),
    m("mcsl.lock.renew", RpcGroup::HooksAndLocks, true, false),
    m("mcsl.lock.release", RpcGroup::HooksAndLocks, true, false),
    // 14. Operations (3)
    m("mcsl.operation.list", RpcGroup::Operations, false, false),
    m("mcsl.operation.get", RpcGroup::Operations, false, false),
    m("mcsl.operation.cancel", RpcGroup::Operations, true, false),
    // 15. Download (4)
    m("mcsl.download.list", RpcGroup::Download, false, false),
    m("mcsl.download.create", RpcGroup::Download, true, true),
    m("mcsl.download.cancel", RpcGroup::Download, true, false),
    m("mcsl.download.retry", RpcGroup::Download, true, true),
    // 16. Provisioning (3)
    m(
        "mcsl.provisioning.resolve",
        RpcGroup::Provisioning,
        false,
        false,
    ),
    m(
        "mcsl.provisioning.get",
        RpcGroup::Provisioning,
        false,
        false,
    ),
    m(
        "mcsl.provisioning.execute",
        RpcGroup::Provisioning,
        true,
        true,
    ),
    // 17. Backup (7)
    m("mcsl.backup.list", RpcGroup::Backup, false, false),
    m("mcsl.backup.create", RpcGroup::Backup, true, true),
    m("mcsl.backup.delete", RpcGroup::Backup, true, false),
    m("mcsl.backup.prune", RpcGroup::Backup, true, true),
    m("mcsl.backup.restore.plan", RpcGroup::Backup, false, false),
    m("mcsl.backup.restore.confirm", RpcGroup::Backup, true, false),
    m("mcsl.backup.restore.execute", RpcGroup::Backup, true, true),
    // 18. Schedule (7)
    m("mcsl.schedule.list", RpcGroup::Schedule, false, false),
    m("mcsl.schedule.get", RpcGroup::Schedule, false, false),
    m("mcsl.schedule.create", RpcGroup::Schedule, true, false),
    m("mcsl.schedule.update", RpcGroup::Schedule, true, false),
    m("mcsl.schedule.enable", RpcGroup::Schedule, true, false),
    m("mcsl.schedule.delete", RpcGroup::Schedule, true, false),
    m("mcsl.schedule.trigger", RpcGroup::Schedule, true, true),
    // 19. Audit (1)
    m("mcsl.audit.query", RpcGroup::Audit, false, false),
    // 20. Automation (7)
    m("mcsl.automation.get", RpcGroup::Automation, false, false),
    m(
        "mcsl.automation.validate",
        RpcGroup::Automation,
        false,
        false,
    ),
    m("mcsl.automation.test", RpcGroup::Automation, false, false),
    m("mcsl.automation.apply", RpcGroup::Automation, true, false),
    m("mcsl.automation.enable", RpcGroup::Automation, true, false),
    m(
        "mcsl.automation.intent.confirm",
        RpcGroup::Automation,
        true,
        false,
    ),
    m(
        "mcsl.automation.intent.execute",
        RpcGroup::Automation,
        true,
        true,
    ),
    // 21. Monitoring (2)
    m(
        "mcsl.monitoring.current.get",
        RpcGroup::Monitoring,
        false,
        false,
    ),
    m("mcsl.monitoring.query", RpcGroup::Monitoring, false, false),
];

/// Look up a built-in RPC method descriptor by its wire name.
pub fn find_rpc_method(name: &str) -> Option<&'static RpcMethodSpec> {
    BUILTIN_RPC_METHODS.iter().find(|spec| spec.name == name)
}

/// Build the baseline OpenRPC discovery document returned by `rpc.discover`.
pub fn discover_document() -> Value {
    let methods: Vec<Value> = BUILTIN_RPC_METHODS
        .iter()
        .map(|spec| {
            json!({
                "name": spec.name,
                "paramStructure": "by-name",
                "tags": [{ "name": spec.group }],
                "x-mcsl": {
                    "mutating": spec.mutating,
                    "asynchronous": spec.asynchronous
                },
                "params": [],
                "result": {
                    "name": "result",
                    "schema": { "type": "object" }
                }
            })
        })
        .collect();

    json!({
        "openrpc": "1.3.2",
        "info": {
            "title": "MCSL Future Protocol",
            "version": PROTOCOL_VERSION
        },
        "servers": [{
            "name": "daemon",
            "url": "/api/v2"
        }],
        "methods": methods
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_has_106_unique_methods() {
        assert_eq!(BUILTIN_RPC_METHODS.len(), 106);
        let unique: HashSet<&str> = BUILTIN_RPC_METHODS.iter().map(|s| s.name).collect();
        assert_eq!(unique.len(), 106, "RPC method names must be unique");
    }

    #[test]
    fn removed_legacy_methods_are_absent() {
        assert!(find_rpc_method("mcsl.java.list").is_none());
        assert!(find_rpc_method("mcsl.extension.dispatch").is_none());
    }

    #[test]
    fn discover_document_exposes_all_106_methods() {
        let doc = discover_document();
        assert_eq!(doc["openrpc"], "1.3.2");
        assert_eq!(doc["info"]["version"], PROTOCOL_VERSION);
        assert_eq!(doc["methods"].as_array().unwrap().len(), 106);
    }
}
