import { useEffect, useState } from "react";
import { motion } from "framer-motion";
import { Plus, RefreshCw, Trash2 } from "lucide-react";

import { Badge, Button, Card, EmptyState, Input } from "@mcslteam/mcsl-ui-kit";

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

const DOWNLOAD_PROVIDERS = ["FastMirror", "MCSLSync", "MSLAPI", "PolarsMirror", "RainYun"] as const;

export function DownloadsPage() {
  const { t } = useUiStore();
  const { client, connState } = useMfpStore();
  const [providers, setProviders] = useState<ProviderSummary[]>([]);
  const [provider, setProvider] = useState<string>("FastMirror");

  async function refreshProviders() {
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
  }

  useEffect(() => {
    if (connState === "connected") void refreshProviders();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [client, connState]);

  const providerNames = providers.length ? providers.map((p) => p.display_name) : [...DOWNLOAD_PROVIDERS];

  return (
    <section className="space-y-5">
      {/* WPF-aligned Resource Download Provider Bar */}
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
        <Button size="sm" onClick={() => void refreshProviders()} disabled={connState !== "connected"}>
          <RefreshCw className="h-3.5 w-3.5" />
          {t("action.refresh")}
        </Button>
      </div>

      <motion.div
        key={provider}
        initial={{ opacity: 0, y: 14 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.36, ease: [0.1, 0.9, 0.2, 1] }}
      >
        <Card>
          <EmptyState message={t("downloads.empty")} />
        </Card>
      </motion.div>
    </section>
  );
}

type ExtensionTab = "installed" | "webhooks" | "marketplace";

export function ExtensionsPage() {
  const { t } = useUiStore();
  const { client, connState } = useMfpStore();
  const [tab, setTab] = useState<ExtensionTab>("installed");
  const [hooks, setHooks] = useState<string[]>([]);
  const [webhooks, setWebhooks] = useState<WebhookRecord[]>([]);
  const [registryEntries, setRegistryEntries] = useState<RegistryEntryView[]>([]);
  const [url, setUrl] = useState("");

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

  return (
    <section className="space-y-5">
      {/* WPF-aligned Extension Center Tabs */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border)] pb-2">
        <div className="flex flex-wrap gap-2">
          {(
            [
              ["installed", "extensions.tab.installed"],
              ["webhooks", "extensions.tab.webhooks"],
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
        transition={{ duration: 0.36, ease: [0.1, 0.9, 0.2, 1] }}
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
