import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Plus, RefreshCw, Trash2 } from "lucide-react";

import { Badge, Button, Card, EmptyState, Input, PageHeader } from "@mcslteam/mcsl-ui-kit";

import type { WebhookRecord } from "../api/types.ts";
import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

const DOWNLOAD_PROVIDERS = ["FastMirror", "MCSLSync", "MSLAPI", "PolarsMirror", "RainYun"] as const;

export function DownloadsPage() {
  const { t } = useUiStore();
  const [provider, setProvider] = useState<(typeof DOWNLOAD_PROVIDERS)[number]>("FastMirror");

  return (
    <section className="space-y-5">
      <PageHeader
        title={t("downloads.title")}
        subtitle={t("downloads.subtitle")}
        actions={
          <Button size="sm" disabled>
            <RefreshCw className="h-3.5 w-3.5" />
            {t("action.refresh")}
          </Button>
        }
      />

      {/* WPF-aligned Resource Download Provider Bar */}
      <div className="flex flex-wrap items-center gap-2">
        <span className="mr-1 text-xs font-medium text-[var(--muted)]">
          {t("downloads.provider.label")}:
        </span>
        {DOWNLOAD_PROVIDERS.map((name) => (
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

      <AnimatePresence mode="wait">
        <motion.div
          key={provider}
          initial={{ opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -4 }}
          transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
        >
          <Card>
            <EmptyState message={t("downloads.empty")} />
          </Card>
        </motion.div>
      </AnimatePresence>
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
  const [url, setUrl] = useState("");

  async function refresh() {
    if (!client) return;
    const h = await client.request<{ hooks: string[] }>("mcsl.hook.list", {});
    setHooks(h.hooks ?? []);
    const w = await client.request<{ webhooks: WebhookRecord[] }>("mcsl.webhook.list", {});
    setWebhooks(w.webhooks ?? []);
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
      <PageHeader
        title={t("extensions.title")}
        subtitle={t("extensions.subtitle")}
        actions={
          <Button size="sm" onClick={() => void refresh()} disabled={connState !== "connected"}>
            <RefreshCw className="h-3.5 w-3.5" />
            {t("action.refresh")}
          </Button>
        }
      />

      {/* WPF-aligned Extension Center Tabs */}
      <div className="flex flex-wrap gap-2 border-b border-[var(--border)] pb-2">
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

      <AnimatePresence mode="wait">
        <motion.div
          key={tab}
          initial={{ opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -4 }}
          transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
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

          {tab === "marketplace" && (
            <Card>
              <EmptyState message={t("extensions.marketplace_empty")} />
            </Card>
          )}
        </motion.div>
      </AnimatePresence>
    </section>
  );
}
