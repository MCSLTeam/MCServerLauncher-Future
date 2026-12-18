import { useEffect, useState } from "react";
import { Plus, Trash2 } from "lucide-react";

import { Badge, Button, Card, EmptyState, Input, PageHeader } from "@mcslteam/mcsl-ui-kit";

import type { WebhookRecord } from "../api/types.ts";
import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

export function DownloadsPage() {
  const { t } = useUiStore();
  return (
    <section className="space-y-5">
      <PageHeader title={t("downloads.title")} subtitle={t("downloads.subtitle")} />
      <Card>
        <EmptyState message={t("downloads.empty")} />
      </Card>
    </section>
  );
}

export function ExtensionsPage() {
  const { t } = useUiStore();
  const { client, connState } = useMfpStore();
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
    <section className="space-y-6">
      <PageHeader title={t("extensions.title")} subtitle={t("extensions.subtitle")} />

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

      <Card className="space-y-4 p-5">
        <h2 className="text-sm font-semibold">{t("extensions.webhooks_title")}</h2>
        <form onSubmit={(e) => void handleAddWebhook(e)} className="flex gap-2">
          <Input
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            placeholder={t("extensions.webhook_url")}
          />
          <Button type="submit" variant="primary" disabled={connState !== "connected" || !url.trim()}>
            <Plus className="h-4 w-4" />
            {t("action.add")}
          </Button>
        </form>
        {webhooks.length === 0 ? (
          <EmptyState message={t("extensions.webhooks_empty")} />
        ) : (
          <ul className="divide-y divide-slate-200 dark:divide-slate-800">
            {webhooks.map((w) => (
              <li key={w.id} className="flex items-center justify-between py-2.5 text-sm">
                <span className="font-mono text-xs">{w.url}</span>
                <Button size="sm" variant="danger" onClick={() => void handleDeleteWebhook(w.id)}>
                  <Trash2 className="h-3.5 w-3.5" />
                </Button>
              </li>
            ))}
          </ul>
        )}
      </Card>
    </section>
  );
}
