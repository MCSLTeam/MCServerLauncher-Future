import { useState } from "react";
import { Plus, Trash2, Wifi } from "lucide-react";

import { Badge, Button, Card, EmptyState, Input, PageHeader } from "@mcslteam/mcsl-ui-kit";

import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

export function DaemonsPage() {
  const { t } = useUiStore();
  const { nodes, activeNodeId, connState, connError, addNode, removeNode, connectNode, disconnect } =
    useMfpStore();

  const [name, setName] = useState("Local Daemon");
  const [endpointUrl, setEndpointUrl] = useState("ws://127.0.0.1:11452/api/v2");
  const [token, setToken] = useState("");

  function handleAdd(e: React.FormEvent) {
    e.preventDefault();
    if (!name.trim() || !endpointUrl.trim()) return;
    addNode({ name: name.trim(), endpointUrl: endpointUrl.trim(), token: token.trim() });
    setToken("");
  }

  return (
    <section className="space-y-6">
      <PageHeader title={t("daemons.title")} subtitle={t("daemons.subtitle")} />

      <Card className="p-0">
        {nodes.length === 0 ? (
          <EmptyState message={t("daemons.empty")} />
        ) : (
          <ul className="divide-y divide-slate-200 dark:divide-slate-800">
            {nodes.map((node) => {
              const isActive = activeNodeId === node.id && connState === "connected";
              return (
                <li key={node.id} className="flex flex-wrap items-center justify-between gap-4 p-4">
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="font-semibold">{node.name}</span>
                      {isActive && <Badge tone="success">{t("daemons.active")}</Badge>}
                    </div>
                    <div className="truncate font-mono text-xs text-slate-500 dark:text-slate-400">
                      {node.endpointUrl}
                    </div>
                    {node.tofuFingerprint && (
                      <div className="mt-1 font-mono text-[11px] text-slate-400">
                        {t("daemons.tofu")}: {node.tofuFingerprint}
                      </div>
                    )}
                  </div>
                  <div className="flex items-center gap-2">
                    {isActive ? (
                      <Button size="sm" onClick={disconnect}>
                        {t("action.disconnect")}
                      </Button>
                    ) : (
                      <Button size="sm" variant="primary" onClick={() => void connectNode(node.id)}>
                        <Wifi className="h-3.5 w-3.5" />
                        {t("action.connect")}
                      </Button>
                    )}
                    <Button size="sm" variant="danger" isIconOnly title={t("action.remove")} onClick={() => removeNode(node.id)}>
                      <Trash2 className="h-3.5 w-3.5" />
                    </Button>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
      </Card>

      {connError && <p className="text-sm text-rose-500">{connError}</p>}

      <form onSubmit={handleAdd}>
        <Card className="max-w-xl space-y-4 p-6">
          <h2 className="text-sm font-semibold">{t("daemons.add_title")}</h2>
          <div className="space-y-1.5">
            <label className="text-xs font-medium">{t("daemons.name")}</label>
            <Input value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div className="space-y-1.5">
            <label className="text-xs font-medium">{t("daemons.endpoint")}</label>
            <Input value={endpointUrl} onChange={(e) => setEndpointUrl(e.target.value)} />
          </div>
          <div className="space-y-1.5">
            <label className="text-xs font-medium">{t("daemons.token")}</label>
            <Input type="password" value={token} onChange={(e) => setToken(e.target.value)} />
          </div>
          <Button type="submit" variant="primary">
            <Plus className="h-4 w-4" />
            {t("action.add")}
          </Button>
        </Card>
      </form>
    </section>
  );
}
