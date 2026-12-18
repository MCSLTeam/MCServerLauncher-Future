import { useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { motion } from "framer-motion";
import { PlusCircle, RefreshCw, Square, Trash2 } from "lucide-react";

import {
  Badge,
  Button,
  Card,
  EmptyState,
  Input,
  ListBox,
  PageHeader,
  Select,
} from "@mcslteam/mcsl-ui-kit";

import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

function observedTone(state: string) {
  switch (state) {
    case "running":
      return "success" as const;
    case "starting":
    case "stopping":
      return "primary" as const;
    case "orphaned_log_only":
      return "warning" as const;
    case "crashed":
      return "danger" as const;
    default:
      return "neutral" as const;
  }
}

export function InstancesPage() {
  const { t } = useUiStore();
  const { client, connState, instances, refreshInstances } = useMfpStore();
  const [search, setSearch] = useState("");
  const [statusFilter, setStatusFilter] = useState("all");

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return instances.filter((inst) => {
      if (statusFilter !== "all" && inst.observed_state !== statusFilter) return false;
      if (q && !inst.name.toLowerCase().includes(q) && !inst.id.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [instances, search, statusFilter]);

  async function handleHalt(id: string) {
    if (!client) return;
    await client.request("mcsl.instance.halt", { instance_id: id });
    await refreshInstances();
  }

  async function handleRemove(id: string) {
    if (!client) return;
    await client.request("mcsl.instance.remove", { instance_id: id });
    await refreshInstances();
  }

  return (
    <section className="space-y-5">
      <PageHeader
        title={t("instances.title")}
        subtitle={t("instances.subtitle")}
        actions={
          <Link to="/create">
            <Button variant="primary" size="sm">
              <PlusCircle className="h-4 w-4" />
              {t("nav.create")}
            </Button>
          </Link>
        }
      />

      {/* WPF-aligned Filter Bar */}
      <div className="flex flex-wrap items-center justify-end gap-2">
        <div className="w-40">
          <Select
            fullWidth
            selectedKey={statusFilter}
            onSelectionChange={(key) => {
              if (key) setStatusFilter(String(key));
            }}
          >
            <Select.Trigger>
              <Select.Value />
              <Select.Indicator />
            </Select.Trigger>
            <Select.Popover>
              <ListBox>
                <ListBox.Item id="all" textValue={t("instances.filter.all")}>
                  {t("instances.filter.all")}
                </ListBox.Item>
                <ListBox.Item id="running" textValue="running">
                  running
                </ListBox.Item>
                <ListBox.Item id="starting" textValue="starting">
                  starting
                </ListBox.Item>
                <ListBox.Item id="stopping" textValue="stopping">
                  stopping
                </ListBox.Item>
                <ListBox.Item id="stopped" textValue="stopped">
                  stopped
                </ListBox.Item>
                <ListBox.Item id="orphaned_log_only" textValue={t("status.log_only")}>
                  {t("status.log_only")}
                </ListBox.Item>
                <ListBox.Item id="crashed" textValue="crashed">
                  crashed
                </ListBox.Item>
              </ListBox>
            </Select.Popover>
          </Select>
        </div>
        <div className="w-56">
          <Input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t("instances.search_placeholder")}
          />
        </div>
        <Button
          size="sm"
          onClick={() => void refreshInstances()}
          disabled={connState !== "connected"}
        >
          <RefreshCw className="h-3.5 w-3.5" />
          {t("action.refresh")}
        </Button>
      </div>

      {/* WPF-aligned Instance Card Grid */}
      {connState !== "connected" ? (
        <Card>
          <EmptyState message={t("common.not_connected")} />
        </Card>
      ) : filtered.length === 0 ? (
        <Card>
          <EmptyState message={t("instances.empty")} />
        </Card>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {filtered.map((inst, index) => (
            <motion.div
              key={inst.id}
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.2, delay: Math.min(index * 0.03, 0.2) }}
            >
              <Card className="h-full gap-4 p-5">
                <div className="flex items-start justify-between gap-3">
                  <Link
                    to={`/instances/${inst.id}`}
                    className="truncate text-base font-semibold text-[var(--brand-text)] hover:underline"
                  >
                    {inst.name}
                  </Link>
                  <Badge tone={observedTone(inst.observed_state)}>
                    {inst.observed_state === "orphaned_log_only"
                      ? t("status.log_only")
                      : inst.observed_state}
                  </Badge>
                </div>

                <div className="grid grid-cols-2 gap-x-4 gap-y-1.5 text-xs">
                  <div className="text-[var(--muted)]">{t("instances.desired")}</div>
                  <div className="text-right font-medium">{inst.desired_state}</div>
                  <div className="text-[var(--muted)]">{t("instances.health")}</div>
                  <div className="text-right font-medium">{inst.health_state}</div>
                </div>

                <div className="mt-auto flex items-center justify-end gap-2 border-t border-[var(--border)] pt-3">
                  <Link to={`/instances/${inst.id}`}>
                    <Button size="sm" variant="primary">
                      {t("instances.manage")}
                    </Button>
                  </Link>
                  <Button
                    size="sm"
                    variant="ghost"
                    isIconOnly
                    onClick={() => void handleHalt(inst.id)}
                    title={t("action.halt")}
                  >
                    <Square className="h-4 w-4" />
                  </Button>
                  <Button
                    size="sm"
                    variant="danger"
                    isIconOnly
                    onClick={() => void handleRemove(inst.id)}
                    title={t("action.remove")}
                  >
                    <Trash2 className="h-4 w-4" />
                  </Button>
                </div>
              </Card>
            </motion.div>
          ))}
        </div>
      )}
    </section>
  );
}
