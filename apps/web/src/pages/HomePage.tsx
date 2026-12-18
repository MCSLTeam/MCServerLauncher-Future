import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { Megaphone, Activity, PlusCircle } from "lucide-react";

import { PROTOCOL_VERSION } from "@mcslteam/mcsl-protocol-ts";
import { Button, Card, EmptyState, PageHeader } from "@mcslteam/mcsl-ui-kit";

import type { AuditEntry, MonitoringSnapshot, OperationRecord } from "../api/types.ts";
import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

export function HomePage() {
  const { t } = useUiStore();
  const { client, connState, nodes, instances } = useMfpStore();
  const [mon, setMon] = useState<MonitoringSnapshot | null>(null);
  const [audit, setAudit] = useState<AuditEntry[]>([]);
  const [ops, setOps] = useState<OperationRecord[]>([]);

  useEffect(() => {
    if (!client || connState !== "connected") return;
    void (async () => {
      try {
        const m = await client.request<MonitoringSnapshot>("mcsl.monitoring.current.get", {});
        setMon(m);
      } catch {
        // ignore optional panel error
      }
      try {
        const a = await client.request<{ entries: AuditEntry[] }>("mcsl.audit.query", { limit: 10 });
        setAudit(a.entries ?? []);
      } catch {
        // ignore
      }
      try {
        const o = await client.request<{ operations: OperationRecord[] }>("mcsl.operation.list", {});
        setOps(o.operations ?? []);
      } catch {
        // ignore
      }
    })();
  }, [client, connState]);

  const runningCount = instances.filter((i) => i.observed_state === "running").length;
  const uptimeText = mon ? `${Math.floor(mon.uptime_ms / 1000)}s` : "-";

  return (
    <section className="space-y-6">
      <PageHeader title={t("home.title")} subtitle={t("home.subtitle")} />

      {/* WPF-aligned Announcement Card */}
      <Card className="gap-2 p-6">
        <div className="flex items-center gap-2 text-sm font-semibold">
          <Megaphone className="h-4 w-4 text-[var(--brand-text)]" />
          <h2>{t("home.announcement.title")}</h2>
        </div>
        <p className="text-sm leading-relaxed text-[var(--muted)]">
          {t("home.announcement.body")}
        </p>
      </Card>

      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <StatCard label={t("home.metric.nodes")} value={String(nodes.length)} accent="var(--brand-text)" />
        <StatCard label={t("home.metric.instances")} value={String(instances.length)} accent="var(--brand-text)" />
        <StatCard label={t("home.metric.running")} value={String(runningCount)} accent="#22E8B5" />
        <StatCard
          label={t("home.metric.uptime")}
          value={connState === "connected" ? uptimeText : `v${PROTOCOL_VERSION}`}
          accent="#22E8B5"
        />
      </div>

      <Card className="p-6">
        <h2 className="text-sm font-semibold">{t("home.quick_actions")}</h2>
        <div className="mt-4 flex flex-wrap gap-3">
          <Link to="/create">
            <Button variant="primary">
              <PlusCircle className="h-4 w-4" />
              {t("nav.create")}
            </Button>
          </Link>
          <Link to="/instances">
            <Button>
              <Activity className="h-4 w-4" />
              {t("nav.instances")}
            </Button>
          </Link>
        </div>
      </Card>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card className="p-5">
          <h2 className="text-sm font-semibold">{t("home.audit.title")}</h2>
          {audit.length === 0 ? (
            <EmptyState message={t("home.audit.empty")} />
          ) : (
            <ul className="mt-3 divide-y divide-[var(--border)] text-xs">
              {audit.map((entry) => (
                <li key={entry.id} className="flex items-center justify-between py-2">
                  <span className="font-mono">{entry.action}</span>
                  <span className="text-[var(--muted)]">{entry.principal}</span>
                </li>
              ))}
            </ul>
          )}
        </Card>

        <Card className="p-5">
          <h2 className="text-sm font-semibold">{t("home.ops.title")}</h2>
          {ops.length === 0 ? (
            <EmptyState message={t("home.ops.empty")} />
          ) : (
            <ul className="mt-3 divide-y divide-[var(--border)] text-xs">
              {ops.map((op) => (
                <li key={op.id} className="flex items-center justify-between py-2">
                  <span>{op.kind}</span>
                  <span className="text-[var(--muted)]">{op.status}</span>
                </li>
              ))}
            </ul>
          )}
        </Card>
      </div>
    </section>
  );
}

function StatCard({ label, value, accent }: { label: string; value: string; accent: string }) {
  return (
    <Card className="p-5">
      <div className="text-xs font-medium text-[var(--muted)]">{label}</div>
      <div className="mt-2 flex items-center justify-between">
        <span className="text-2xl font-bold">{value}</span>
        <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: accent }} />
      </div>
    </Card>
  );
}
