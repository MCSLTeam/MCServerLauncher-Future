import { useMemo, useState } from "react";
import { motion } from "framer-motion";
import { Plus, RefreshCw, Server, Trash2, Wifi } from "lucide-react";

import { Badge, Button, Card, EmptyState, Input, Label, PageHeader } from "@mcslteam/mcsl-ui-kit";

import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

export function DaemonsPage() {
  const { t } = useUiStore();
  const {
    nodes,
    activeNodeId,
    connState,
    connError,
    addNode,
    removeNode,
    connectNode,
    disconnect,
  } = useMfpStore();

  const [search, setSearch] = useState("");
  const [name, setName] = useState("Local Daemon");
  const [endpointUrl, setEndpointUrl] = useState("ws://127.0.0.1:11452/api/v2");
  const [token, setToken] = useState("");

  const filteredNodes = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return nodes;
    return nodes.filter(
      (n) =>
        n.name.toLowerCase().includes(q) || n.endpointUrl.toLowerCase().includes(q),
    );
  }, [nodes, search]);

  function handleAdd(e: React.FormEvent) {
    e.preventDefault();
    if (!name.trim() || !endpointUrl.trim()) return;
    addNode({ name: name.trim(), endpointUrl: endpointUrl.trim(), token: token.trim() });
    setToken("");
  }

  return (
    <section className="space-y-6">
      <PageHeader title={t("daemons.title")} subtitle={t("daemons.subtitle")} />

      {/* WPF-aligned Filter Bar */}
      <div className="flex flex-wrap items-center justify-end gap-2">
        <div className="w-56">
          <Input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t("daemons.search_placeholder")}
          />
        </div>
        {activeNodeId && (
          <Button size="sm" onClick={() => void connectNode(activeNodeId)}>
            <RefreshCw className="h-3.5 w-3.5" />
            {t("action.refresh")}
          </Button>
        )}
      </div>

      {/* WPF-aligned Daemon Card Grid */}
      {filteredNodes.length === 0 ? (
        <Card>
          <EmptyState message={t("daemons.empty")} />
        </Card>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {filteredNodes.map((node, index) => {
            const isActive = activeNodeId === node.id && connState === "connected";
            return (
              <motion.div
                key={node.id}
                initial={{ opacity: 0, y: 10 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.2, delay: Math.min(index * 0.03, 0.2) }}
              >
                <Card className="h-full gap-4 p-5">
                  <div className="flex items-start justify-between gap-3">
                    <div className="flex min-w-0 items-center gap-2.5">
                      <Server className="h-5 w-5 shrink-0 text-[var(--brand-text)]" />
                      <span className="truncate text-base font-semibold">{node.name}</span>
                    </div>
                    {isActive && <Badge tone="success">{t("daemons.active")}</Badge>}
                  </div>

                  <div className="space-y-1.5 text-xs">
                    <div className="flex items-center justify-between gap-3">
                      <span className="shrink-0 text-[var(--muted)]">{t("daemons.endpoint")}</span>
                      <span className="truncate font-mono">{node.endpointUrl}</span>
                    </div>
                    {node.tofuFingerprint && (
                      <div className="flex items-center justify-between gap-3">
                        <span className="shrink-0 text-[var(--muted)]">{t("daemons.tofu")}</span>
                        <span className="truncate font-mono text-[var(--muted)]">
                          {node.tofuFingerprint}
                        </span>
                      </div>
                    )}
                  </div>

                  <div className="mt-auto flex items-center justify-end gap-2 border-t border-[var(--border)] pt-3">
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
                    <Button
                      size="sm"
                      variant="danger"
                      isIconOnly
                      title={t("action.remove")}
                      onClick={() => removeNode(node.id)}
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </Button>
                  </div>
                </Card>
              </motion.div>
            );
          })}
        </div>
      )}

      {connError && <p className="text-sm text-rose-500">{connError}</p>}

      <form onSubmit={handleAdd}>
        <Card className="max-w-xl space-y-4 p-6">
          <h2 className="text-sm font-semibold">{t("daemons.add_title")}</h2>
          <div className="space-y-1.5">
            <Label className="text-xs font-medium">{t("daemons.name")}</Label>
            <Input value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div className="space-y-1.5">
            <Label className="text-xs font-medium">{t("daemons.endpoint")}</Label>
            <Input value={endpointUrl} onChange={(e) => setEndpointUrl(e.target.value)} />
          </div>
          <div className="space-y-1.5">
            <Label className="text-xs font-medium">{t("daemons.token")}</Label>
            <Input type="password" value={token} onChange={(e) => setToken(e.target.value)} />
          </div>
          <div>
            <Button type="submit" variant="primary">
              <Plus className="h-4 w-4" />
              {t("action.add")}
            </Button>
          </div>
        </Card>
      </form>
    </section>
  );
}
