import { Link } from "react-router-dom";
import { PlusCircle, Square, Trash2 } from "lucide-react";

import { Badge, Button, Card, EmptyState, PageHeader } from "@mcslteam/mcsl-ui-kit";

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

      <Card className="p-0">
        {connState !== "connected" ? (
          <EmptyState message={t("common.not_connected")} />
        ) : instances.length === 0 ? (
          <EmptyState message={t("instances.empty")} />
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="border-b border-slate-200 bg-slate-50 text-xs uppercase text-slate-500 dark:border-slate-800 dark:bg-slate-900 dark:text-slate-400">
                <tr>
                  <th className="whitespace-nowrap px-4 py-3">{t("instances.name")}</th>
                  <th className="whitespace-nowrap px-4 py-3">{t("instances.desired")}</th>
                  <th className="whitespace-nowrap px-4 py-3">{t("instances.observed")}</th>
                  <th className="whitespace-nowrap px-4 py-3">{t("instances.health")}</th>
                  <th className="whitespace-nowrap px-4 py-3 text-right">{t("instances.actions")}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                {instances.map((inst) => (
                  <tr key={inst.id} className="hover:bg-slate-50/60 dark:hover:bg-slate-800/40">
                    <td className="px-4 py-3 font-medium">
                      <Link
                        to={`/instances/${inst.id}`}
                        className="text-[#3359FD] hover:underline dark:text-[#7c97ff]"
                      >
                        {inst.name}
                      </Link>
                    </td>
                    <td className="px-4 py-3">
                      <Badge tone="neutral">{inst.desired_state}</Badge>
                    </td>
                    <td className="px-4 py-3">
                      <Badge tone={observedTone(inst.observed_state)}>
                        {inst.observed_state === "orphaned_log_only"
                          ? t("status.log_only")
                          : inst.observed_state}
                      </Badge>
                    </td>
                    <td className="px-4 py-3 text-slate-500 dark:text-slate-400">
                      {inst.health_state}
                    </td>
                    <td className="whitespace-nowrap px-4 py-3 text-right">
                      <div className="inline-flex items-center gap-2">
                        <Link to={`/instances/${inst.id}`}>
                          <Button size="sm">{t("instances.manage")}</Button>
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
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>
    </section>
  );
}
