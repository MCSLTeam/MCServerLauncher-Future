import { useMemo, useState } from "react";
import { motion } from "framer-motion";
import { KeyRound, Plus, RefreshCw, Server, Trash2, Wifi } from "lucide-react";

import { Badge, Button, Card, EmptyState, Input, Label } from "@mcslteam/mcsl-ui-kit";

import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

export function DaemonsPage() {
  const { t } = useUiStore();
  const {
    nodes,
    connections,
    activeNodeId,
    connState,
    connError,
    addNode,
    removeNode,
    setActiveNode,
    connectNode,
    disconnectNode,
    client,
  } = useMfpStore();

  const [search, setSearch] = useState("");
  const [name, setName] = useState("Local Daemon");
  const [endpointUrl, setEndpointUrl] = useState("ws://127.0.0.1:11452/api/v2");
  const [token, setToken] = useState("");

  // Token issuance state
  const [permsText, setPermsText] = useState("mcsl.instance.catalog.get,mcsl.monitoring.current.get");
  const [ttlSeconds, setTtlSeconds] = useState("3600");
  const [issuedToken, setIssuedToken] = useState<string | null>(null);
  const [issueError, setIssueError] = useState<string | null>(null);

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

  async function handleIssueToken(e: React.FormEvent) {
    e.preventDefault();
    if (!client) return;
    setIssueError(null);
    try {
      const permissions = permsText
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);
      const res = await client.request<{ token: string }>("mcsl.auth.token.issue", {
        permissions,
        ttl_seconds: Number(ttlSeconds) || 3600,
      });
      setIssuedToken(res.token);
    } catch (err) {
      setIssueError(err instanceof Error ? err.message : String(err));
    }
  }

  return (
    <section className="space-y-6">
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

      {filteredNodes.length === 0 ? (
        <Card>
          <EmptyState message={t("daemons.empty")} />
        </Card>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {filteredNodes.map((node, index) => {
            const nodeConn = connections[node.id];
            const nodeState = nodeConn?.connState ?? "disconnected";
            const isConnected = nodeState === "connected";
            const isActive = activeNodeId === node.id;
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
                    <div className="flex shrink-0 items-center gap-1.5">
                      {isConnected && (
                        <Badge tone="success">{t("status.connected")}</Badge>
                      )}
                      {nodeState === "reconnecting" && (
                        <Badge tone="warning">{t("status.reconnecting")}</Badge>
                      )}
                      {isActive && <Badge tone="primary">{t("daemons.active")}</Badge>}
                    </div>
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
                    {nodeConn?.connError && (
                      <p className="text-xs text-rose-500">{nodeConn.connError}</p>
                    )}
                  </div>

                  <div className="mt-auto flex flex-wrap items-center justify-end gap-2 border-t border-[var(--border)] pt-3">
                    {isConnected && !isActive && (
                      <Button size="sm" variant="ghost" onClick={() => setActiveNode(node.id)}>
                        {t("daemons.set_active")}
                      </Button>
                    )}
                    {isConnected ? (
                      <Button size="sm" onClick={() => disconnectNode(node.id)}>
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

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <form onSubmit={handleAdd}>
          <Card className="h-full space-y-4 p-6">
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

        <form onSubmit={(e) => void handleIssueToken(e)}>
          <Card className="h-full space-y-4 p-6">
            <h2 className="flex items-center gap-2 text-sm font-semibold">
              <KeyRound className="h-4 w-4 text-[var(--brand-text)]" />
              {t("daemons.token_issue.title")}
            </h2>
            <div className="space-y-1.5">
              <Label className="text-xs font-medium">{t("daemons.token_issue.perms")}</Label>
              <Input value={permsText} onChange={(e) => setPermsText(e.target.value)} />
            </div>
            <div className="space-y-1.5">
              <Label className="text-xs font-medium">{t("daemons.token_issue.ttl")}</Label>
              <Input
                type="number"
                min={60}
                value={ttlSeconds}
                onChange={(e) => setTtlSeconds(e.target.value)}
              />
            </div>
            <div>
              <Button type="submit" variant="primary" disabled={connState !== "connected"}>
                {t("daemons.token_issue.submit")}
              </Button>
            </div>
            {issuedToken && (
              <div className="space-y-1 rounded-lg border border-[var(--border)] bg-[var(--background)] p-3">
                <div className="text-xs font-medium text-[var(--muted)]">
                  {t("daemons.token_issue.result")}
                </div>
                <code className="block break-all font-mono text-xs">{issuedToken}</code>
              </div>
            )}
            {issueError && <p className="text-xs text-rose-500">{issueError}</p>}
          </Card>
        </form>
      </div>
    </section>
  );
}
