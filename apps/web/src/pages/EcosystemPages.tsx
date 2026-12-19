import { Suspense, lazy, useEffect, useState } from "react";
import { motion } from "framer-motion";
import { CheckCircle2, Play, Plus, RefreshCw, RotateCcw, Trash2, XCircle } from "lucide-react";

import { Badge, Button, Card, EmptyState, Input, Label } from "@mcslteam/mcsl-ui-kit";

const CodeEditor = lazy(() => import("../components/CodeEditor.tsx"));

import type { WebhookRecord } from "../api/types.ts";
import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

interface RegistryEntryView {
  manifest: {
    id: string;
    name: string;
    version: string;
    description?: string;
  };
  verified: boolean;
  categories: string[];
}

interface ProviderSummary {
  id: string;
  display_name: string;
  kind: string;
  description: string;
}

interface DownloadTask {
  id: string;
  url: string;
  destination: string;
  status: string;
  bytes_downloaded: number;
  total_bytes?: number | null;
  retries: number;
  error?: string | null;
}

const DOWNLOAD_PROVIDERS = ["FastMirror", "MCSLSync", "MSLAPI", "PolarsMirror", "RainYun"] as const;

export function DownloadsPage() {
  const { t } = useUiStore();
  const { client, connState } = useMfpStore();
  const [providers, setProviders] = useState<ProviderSummary[]>([]);
  const [provider, setProvider] = useState<string>("FastMirror");
  const [tasks, setTasks] = useState<DownloadTask[]>([]);
  const [url, setUrl] = useState("");
  const [dest, setDest] = useState("downloads/server.jar");

  async function refreshAll() {
    if (!client) return;
    try {
      const res = await client.request<{ providers: ProviderSummary[] }>("mcsl.provider.list", {
        kind: "download_source",
      });
      if (res.providers?.length) {
        setProviders(res.providers);
        setProvider(res.providers[0].display_name);
      }
    } catch {
      // keep fallback provider list
    }
    try {
      const dl = await client.request<{ downloads: DownloadTask[] }>("mcsl.download.list", {});
      setTasks(dl.downloads ?? []);
    } catch {
      setTasks([]);
    }
  }

  useEffect(() => {
    if (connState === "connected") void refreshAll();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [client, connState]);

  async function handleQueueDownload(e: React.FormEvent) {
    e.preventDefault();
    if (!client || !url.trim()) return;
    await client.request("mcsl.download.create", {
      url: url.trim(),
      destination: dest.trim() || "downloads/artifact.bin",
    });
    setUrl("");
    await refreshAll();
  }

  async function handleCancel(id: string) {
    if (!client) return;
    await client.request("mcsl.download.cancel", { id });
    await refreshAll();
  }

  async function handleRetry(id: string) {
    if (!client) return;
    await client.request("mcsl.download.retry", { id });
    await refreshAll();
  }

  const providerNames = providers.length ? providers.map((p) => p.display_name) : [...DOWNLOAD_PROVIDERS];

  return (
    <section className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <span className="mr-1 text-xs font-medium text-[var(--muted)]">
            {t("downloads.provider.label")}:
          </span>
          {providerNames.map((name) => (
            <Button
              key={name}
              size="sm"
              variant={provider === name ? "primary" : "ghost"}
              onClick={() => setProvider(name)}
            >
              {name}
            </Button>
          ))}
        </div>
        <Button size="sm" onClick={() => void refreshAll()} disabled={connState !== "connected"}>
          <RefreshCw className="h-3.5 w-3.5" />
          {t("action.refresh")}
        </Button>
      </div>

      <form onSubmit={(e) => void handleQueueDownload(e)}>
        <Card className="grid grid-cols-1 gap-3 p-5 md:grid-cols-12 md:items-end">
          <div className="space-y-1.5 md:col-span-6">
            <Label className="text-xs font-medium">{t("downloads.queue.url")}</Label>
            <Input
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              placeholder="https://example.com/server.jar"
            />
          </div>
          <div className="space-y-1.5 md:col-span-4">
            <Label className="text-xs font-medium">{t("downloads.queue.dest")}</Label>
            <Input value={dest} onChange={(e) => setDest(e.target.value)} />
          </div>
          <div className="md:col-span-2">
            <Button
              type="submit"
              variant="primary"
              className="w-full"
              disabled={connState !== "connected" || !url.trim()}
            >
              <Plus className="h-4 w-4" />
              {t("downloads.queue.create")}
            </Button>
          </div>
        </Card>
      </form>

      <motion.div
        key={provider}
        initial={{ opacity: 0, y: 14 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      >
        <Card className="space-y-3 p-5">
          <h2 className="text-sm font-semibold">{t("downloads.queue.title")}</h2>
          {tasks.length === 0 ? (
            <EmptyState message={t("downloads.queue.empty")} />
          ) : (
            <ul className="divide-y divide-[var(--border)]">
              {tasks.map((task) => (
                <li
                  key={task.id}
                  className="flex flex-wrap items-center justify-between gap-3 py-3 text-sm"
                >
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex items-center gap-2">
                      <Badge
                        tone={
                          task.status === "completed"
                            ? "success"
                            : task.status === "failed"
                              ? "danger"
                              : task.status === "cancelled"
                                ? "warning"
                                : "primary"
                        }
                      >
                        {task.status}
                      </Badge>
                      <span className="truncate font-mono text-xs">{task.destination}</span>
                    </div>
                    <div className="truncate text-xs text-[var(--muted)]">{task.url}</div>
                    <div className="text-xs text-[var(--muted)]">
                      {task.bytes_downloaded}
                      {task.total_bytes ? ` / ${task.total_bytes}` : ""} B
                      {task.error ? ` — ${task.error}` : ""}
                    </div>
                  </div>
                  <div className="flex shrink-0 gap-1.5">
                    {(task.status === "queued" || task.status === "downloading") && (
                      <Button size="sm" variant="danger" onClick={() => void handleCancel(task.id)}>
                        <XCircle className="h-3.5 w-3.5" />
                        {t("action.cancel")}
                      </Button>
                    )}
                    {(task.status === "failed" || task.status === "cancelled") && (
                      <Button size="sm" onClick={() => void handleRetry(task.id)}>
                        <RotateCcw className="h-3.5 w-3.5" />
                        {t("downloads.queue.retry")}
                      </Button>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          )}
        </Card>
      </motion.div>
    </section>
  );
}

type ExtensionTab = "installed" | "webhooks" | "automation" | "marketplace";

export function ExtensionsPage() {
  const { t } = useUiStore();
  const { client, connState } = useMfpStore();
  const [tab, setTab] = useState<ExtensionTab>("installed");
  const [hooks, setHooks] = useState<string[]>([]);
  const [webhooks, setWebhooks] = useState<WebhookRecord[]>([]);
  const [registryEntries, setRegistryEntries] = useState<RegistryEntryView[]>([]);
  const [url, setUrl] = useState("");

  // Automation rule state
  const [autoName, setAutoName] = useState("nightly-backup-intent");
  const [autoDef, setAutoDef] = useState(
    JSON.stringify({ actions: ["notify"] }, null, 2),
  );
  const [autoStatus, setAutoStatus] = useState<string | null>(null);
  const [autoError, setAutoError] = useState<string | null>(null);

  async function refresh() {
    if (!client) return;
    const h = await client.request<{ hooks: string[] }>("mcsl.hook.list", {});
    setHooks(h.hooks ?? []);
    const w = await client.request<{ webhooks: WebhookRecord[] }>("mcsl.webhook.list", {});
    setWebhooks(w.webhooks ?? []);
    try {
      const r = await client.request<{ entries: RegistryEntryView[] }>("mcsl.registry.list", {});
      setRegistryEntries(r.entries ?? []);
    } catch {
      // ignore if daemon does not expose registry yet
    }
  }

  useEffect(() => {
    if (connState === "connected") void refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [client, connState]);

  async function handleAddWebhook(e: React.FormEvent) {
    e.preventDefault();
    if (!client || !url.trim()) return;
    await client.request("mcsl.webhook.upsert", {
      url: url.trim(),
      events: hooks,
      enabled: true,
    });
    setUrl("");
    await refresh();
  }

  async function handleDeleteWebhook(id: string) {
    if (!client) return;
    await client.request("mcsl.webhook.delete", { id });
    await refresh();
  }

  async function handleValidateAutomation() {
    if (!client) return;
    setAutoError(null);
    setAutoStatus(null);
    try {
      const parsed = JSON.parse(autoDef) as Record<string, unknown>;
      const res = await client.request<{ valid: boolean; error?: string }>(
        "mcsl.automation.validate",
        { definition: parsed },
      );
      if (res.valid) {
        setAutoStatus(t("extensions.automation.valid"));
      } else {
        setAutoError(res.error ?? t("common.error"));
      }
    } catch (err) {
      setAutoError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleApplyAutomation() {
    if (!client) return;
    setAutoError(null);
    setAutoStatus(null);
    try {
      const parsed = JSON.parse(autoDef) as Record<string, unknown>;
      const applied = await client.request<{
        intent: { id: string; confirm_token: string };
      }>("mcsl.automation.apply", {
        name: autoName.trim() || "automation",
        definition: parsed,
        enabled: true,
      });
      await client.request("mcsl.automation.intent.confirm", {
        intent_id: applied.intent.id,
        confirm_token: applied.intent.confirm_token,
      });
      await client.request("mcsl.automation.intent.execute", {
        intent_id: applied.intent.id,
      });
      setAutoStatus(t("extensions.automation.executed"));
    } catch (err) {
      setAutoError(err instanceof Error ? err.message : String(err));
    }
  }

  return (
    <section className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border)] pb-2">
        <div className="flex flex-wrap gap-2">
          {(
            [
              ["installed", "extensions.tab.installed"],
              ["webhooks", "extensions.tab.webhooks"],
              ["automation", "extensions.tab.automation"],
              ["marketplace", "extensions.tab.marketplace"],
            ] as const
          ).map(([id, labelKey]) => (
            <Button
              key={id}
              size="sm"
              variant={tab === id ? "primary" : "ghost"}
              onClick={() => setTab(id)}
            >
              {t(labelKey)}
            </Button>
          ))}
        </div>
        <Button size="sm" onClick={() => void refresh()} disabled={connState !== "connected"}>
          <RefreshCw className="h-3.5 w-3.5" />
          {t("action.refresh")}
        </Button>
      </div>

      <motion.div
        key={tab}
        initial={{ opacity: 0, y: 14 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      >
        {tab === "installed" && (
          <Card className="p-5">
            <h2 className="text-sm font-semibold">{t("extensions.hooks_title")}</h2>
            {hooks.length === 0 ? (
              <EmptyState message={t("extensions.empty")} />
            ) : (
              <div className="mt-3 flex flex-wrap gap-2">
                {hooks.map((hook) => (
                  <Badge key={hook} tone="primary">
                    {hook}
                  </Badge>
                ))}
              </div>
            )}
          </Card>
        )}

        {tab === "webhooks" && (
          <Card className="space-y-4 p-5">
            <h2 className="text-sm font-semibold">{t("extensions.webhooks_title")}</h2>
            <form onSubmit={(e) => void handleAddWebhook(e)} className="flex gap-2">
              <Input
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                placeholder={t("extensions.webhook_url")}
              />
              <Button
                type="submit"
                variant="primary"
                disabled={connState !== "connected" || !url.trim()}
              >
                <Plus className="h-4 w-4" />
                {t("action.add")}
              </Button>
            </form>
            {webhooks.length === 0 ? (
              <EmptyState message={t("extensions.webhooks_empty")} />
            ) : (
              <ul className="divide-y divide-[var(--border)]">
                {webhooks.map((w) => (
                  <li key={w.id} className="flex items-center justify-between py-2.5 text-sm">
                    <span className="font-mono text-xs">{w.url}</span>
                    <Button
                      size="sm"
                      variant="danger"
                      isIconOnly
                      title={t("action.delete")}
                      onClick={() => void handleDeleteWebhook(w.id)}
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </Button>
                  </li>
                ))}
              </ul>
            )}
          </Card>
        )}

        {tab === "automation" && (
          <Card className="space-y-4 p-5">
            <p className="text-xs text-[var(--muted)]">{t("extensions.automation.empty")}</p>
            <div className="space-y-1.5">
              <Label className="text-xs font-medium">{t("extensions.automation.name")}</Label>
              <Input value={autoName} onChange={(e) => setAutoName(e.target.value)} />
            </div>
            <div className="space-y-1.5">
              <Label className="text-xs font-medium">{t("extensions.automation.definition")}</Label>
              <Suspense
                fallback={
                  <div className="p-8 text-center text-xs text-[var(--muted)]">
                    {t("detail.files.editor_loading")}
                  </div>
                }
              >
                <CodeEditor
                  language="json"
                  value={autoDef}
                  onChange={setAutoDef}
                  height="260px"
                />
              </Suspense>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <Button
                size="sm"
                onClick={() => void handleValidateAutomation()}
                disabled={connState !== "connected"}
              >
                <CheckCircle2 className="h-3.5 w-3.5" />
                {t("extensions.automation.validate")}
              </Button>
              <Button
                size="sm"
                variant="primary"
                onClick={() => void handleApplyAutomation()}
                disabled={connState !== "connected"}
              >
                <Play className="h-3.5 w-3.5" />
                {t("extensions.automation.apply")}
              </Button>
            </div>
            {autoStatus && <p className="text-xs text-[var(--brand-text)]">{autoStatus}</p>}
            {autoError && <p className="text-xs text-rose-500">{autoError}</p>}
          </Card>
        )}

        {tab === "marketplace" &&
          (registryEntries.length === 0 ? (
            <Card>
              <EmptyState message={t("extensions.marketplace_empty")} />
            </Card>
          ) : (
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
              {registryEntries.map((entry) => (
                <Card key={entry.manifest.id} className="space-y-2 p-5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-semibold">{entry.manifest.name}</span>
                    <Badge tone={entry.verified ? "success" : "neutral"}>
                      v{entry.manifest.version}
                    </Badge>
                  </div>
                  <div className="font-mono text-xs text-[var(--muted)]">{entry.manifest.id}</div>
                  {entry.manifest.description && (
                    <p className="text-sm text-[var(--muted)]">{entry.manifest.description}</p>
                  )}
                </Card>
              ))}
            </div>
          ))}
      </motion.div>
    </section>
  );
}
