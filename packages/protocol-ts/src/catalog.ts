/** Frozen catalog of all 106 built-in MFP v2 JSON-RPC 2.0 method names. */
export const BUILTIN_RPC_METHODS = [
  // Auth (2)
  "mcsl.auth.permissions.get",
  "mcsl.auth.token.issue",
  // Daemon (2)
  "mcsl.daemon.ping",
  "mcsl.daemon.shutdown.request",
  // Discovery (1)
  "rpc.discover",
  // Events (5)
  "mcsl.event.subscribe",
  "mcsl.event.unsubscribe",
  "mcsl.event.replay",
  "mcsl.instance.event-rules.get",
  "mcsl.instance.event-rules.update",
  // System (1)
  "mcsl.system.info.get",
  // Runtime (12)
  "mcsl.runtime.list",
  "mcsl.runtime.get",
  "mcsl.runtime.detect",
  "mcsl.runtime.register",
  "mcsl.runtime.remove",
  "mcsl.runtime.catalog.query",
  "mcsl.runtime.install.plan",
  "mcsl.runtime.install.execute",
  "mcsl.runtime.default.get",
  "mcsl.runtime.default.set",
  "mcsl.runtime.binding.get",
  "mcsl.runtime.binding.set",
  // Files & Directories (20)
  "mcsl.directory.list",
  "mcsl.directory.info.get",
  "mcsl.directory.create",
  "mcsl.directory.copy",
  "mcsl.directory.move",
  "mcsl.directory.rename",
  "mcsl.directory.delete",
  "mcsl.file.info.get",
  "mcsl.file.read",
  "mcsl.file.write",
  "mcsl.file.copy",
  "mcsl.file.move",
  "mcsl.file.rename",
  "mcsl.file.delete",
  "mcsl.file.upload.open",
  "mcsl.file.upload.close",
  "mcsl.file.upload.cancel",
  "mcsl.file.download.open",
  "mcsl.file.download.read",
  "mcsl.file.download.close",
  // Instances & Console (17)
  "mcsl.instance.catalog.get",
  "mcsl.instance.create",
  "mcsl.instance.remove",
  "mcsl.instance.start",
  "mcsl.instance.stop",
  "mcsl.instance.restart",
  "mcsl.instance.halt",
  "mcsl.instance.process.get",
  "mcsl.instance.command.send",
  "mcsl.instance.log.get",
  "mcsl.instance.report.get",
  "mcsl.instance.report.list",
  "mcsl.instance.settings.get",
  "mcsl.instance.settings.update",
  "mcsl.instance.console.open",
  "mcsl.instance.console.resize",
  "mcsl.instance.console.close",
  // Extensions, Providers & Registry (5)
  "mcsl.extension.frontend.get",
  "mcsl.provider.list",
  "mcsl.provider.get",
  "mcsl.registry.list",
  "mcsl.registry.update",
  // Hooks, Webhooks & Locks (7)
  "mcsl.hook.list",
  "mcsl.webhook.list",
  "mcsl.webhook.upsert",
  "mcsl.webhook.delete",
  "mcsl.lock.acquire",
  "mcsl.lock.renew",
  "mcsl.lock.release",
  // Operations (3)
  "mcsl.operation.list",
  "mcsl.operation.get",
  "mcsl.operation.cancel",
  // Download (4)
  "mcsl.download.list",
  "mcsl.download.create",
  "mcsl.download.cancel",
  "mcsl.download.retry",
  // Provisioning (3)
  "mcsl.provisioning.resolve",
  "mcsl.provisioning.get",
  "mcsl.provisioning.execute",
  // Backup (7)
  "mcsl.backup.list",
  "mcsl.backup.create",
  "mcsl.backup.delete",
  "mcsl.backup.prune",
  "mcsl.backup.restore.plan",
  "mcsl.backup.restore.confirm",
  "mcsl.backup.restore.execute",
  // Schedule (7)
  "mcsl.schedule.list",
  "mcsl.schedule.get",
  "mcsl.schedule.create",
  "mcsl.schedule.update",
  "mcsl.schedule.enable",
  "mcsl.schedule.delete",
  "mcsl.schedule.trigger",
  // Audit (1)
  "mcsl.audit.query",
  // Automation (7)
  "mcsl.automation.get",
  "mcsl.automation.validate",
  "mcsl.automation.test",
  "mcsl.automation.apply",
  "mcsl.automation.enable",
  "mcsl.automation.intent.confirm",
  "mcsl.automation.intent.execute",
  // Monitoring (2)
  "mcsl.monitoring.current.get",
  "mcsl.monitoring.query",
] as const;

export type BuiltinRpcMethod = (typeof BUILTIN_RPC_METHODS)[number];

export const BUILTIN_RPC_COUNT = 106;

const METHOD_SET: ReadonlySet<string> = new Set(BUILTIN_RPC_METHODS);

export function isBuiltinRpcMethod(method: string): method is BuiltinRpcMethod {
  return METHOD_SET.has(method);
}
