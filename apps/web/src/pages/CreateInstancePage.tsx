import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";

import { Button, Card, Input, PageHeader } from "@mcslteam/mcsl-ui-kit";

import type { RuntimeRecord } from "../api/types.ts";
import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

export function CreateInstancePage() {
  const navigate = useNavigate();
  const { t } = useUiStore();
  const { client, connState, refreshInstances } = useMfpStore();

  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [name, setName] = useState("");
  const [runtimes, setRuntimes] = useState<RuntimeRecord[]>([]);
  const [selectedRuntimeId, setSelectedRuntimeId] = useState<string>("");
  const [newKind, setNewKind] = useState<"java" | "node" | "python" | "dotnet">("java");
  const [newVersion, setNewVersion] = useState("21");
  const [newPath, setNewPath] = useState("");

  async function loadRuntimes() {
    if (!client) return;
    const res = await client.request<{ runtimes: RuntimeRecord[] }>("mcsl.runtime.list", {});
    setRuntimes(res.runtimes ?? []);
  }

  useEffect(() => {
    if (connState === "connected") void loadRuntimes();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [client, connState]);

  async function handleDetect() {
    if (!client) return;
    const res = await client.request<{ detected: RuntimeRecord[] }>("mcsl.runtime.detect", {});
    if (res.detected?.length) {
      setNewKind(res.detected[0].kind);
      setNewPath(res.detected[0].executable_path);
    }
  }

  async function handleRegisterRuntime() {
    if (!client || !newPath.trim()) return;
    const res = await client.request<{ runtime: RuntimeRecord }>("mcsl.runtime.register", {
      kind: newKind,
      version: newVersion.trim() || "custom",
      executable_path: newPath.trim(),
    });
    setNewPath("");
    await loadRuntimes();
    setSelectedRuntimeId(res.runtime.id);
  }

  async function handleCreate() {
    if (!client || !name.trim()) return;
    const res = await client.request<{ instance: { id: string } }>("mcsl.instance.create", {
      name: name.trim(),
    });
    if (selectedRuntimeId) {
      await client.request("mcsl.runtime.binding.set", {
        instance_id: res.instance.id,
        runtime_id: selectedRuntimeId,
      });
    }
    await refreshInstances();
    navigate(`/instances/${res.instance.id}`);
  }

  return (
    <section className="space-y-5">
      <PageHeader title={t("create.title")} subtitle={t("create.subtitle")} />

      <div className="flex flex-wrap gap-2">
        {(
          [
            [1, "create.step.basic"],
            [2, "create.step.runtime"],
            [3, "create.step.confirm"],
          ] as const
        ).map(([s, key]) => (
          <Button key={s} size="sm" variant={step === s ? "primary" : "secondary"} onClick={() => setStep(s)}>
            {t(key)}
          </Button>
        ))}
      </div>

      <Card className="max-w-2xl space-y-5 p-6">
        {step === 1 && (
          <div className="space-y-2">
            <label className="text-sm font-medium">{t("create.name_label")}</label>
            <Input
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder={t("create.name_placeholder")}
            />
          </div>
        )}

        {step === 2 && (
          <div className="space-y-4">
            <select
              value={selectedRuntimeId}
              onChange={(e) => setSelectedRuntimeId(e.target.value)}
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm dark:border-slate-700 dark:bg-slate-950"
            >
              <option value="">{t("create.runtime_none")}</option>
              {runtimes.map((rt) => (
                <option key={rt.id} value={rt.id}>
                  {rt.kind} {rt.version} — {rt.executable_path}
                </option>
              ))}
            </select>

            <div className="grid grid-cols-1 gap-3 border-t border-slate-200 pt-4 sm:grid-cols-3 dark:border-slate-800">
              <select
                value={newKind}
                onChange={(e) => setNewKind(e.target.value as typeof newKind)}
                className="rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm dark:border-slate-700 dark:bg-slate-950"
              >
                <option value="java">Java</option>
                <option value="node">Node.js</option>
                <option value="python">Python</option>
                <option value="dotnet">.NET</option>
              </select>
              <Input
                value={newVersion}
                onChange={(e) => setNewVersion(e.target.value)}
                placeholder={t("create.runtime_version")}
              />
              <Input
                value={newPath}
                onChange={(e) => setNewPath(e.target.value)}
                placeholder={t("create.runtime_path")}
              />
            </div>
            <div className="flex gap-2">
              <Button size="sm" onClick={() => void handleDetect()} disabled={connState !== "connected"}>
                {t("action.detect")}
              </Button>
              <Button
                size="sm"
                variant="primary"
                onClick={() => void handleRegisterRuntime()}
                disabled={connState !== "connected" || !newPath.trim()}
              >
                {t("action.register")}
              </Button>
            </div>
          </div>
        )}

        {step === 3 && (
          <div className="space-y-2 text-sm">
            <p className="text-slate-500 dark:text-slate-400">{t("create.summary")}</p>
            <div>
              <strong>{t("create.name_label")}:</strong> {name || "-"}
            </div>
            <div>
              <strong>{t("detail.settings.runtime")}:</strong> {selectedRuntimeId || t("common.none")}
            </div>
          </div>
        )}

        <div className="flex justify-between pt-2">
          <Button onClick={() => setStep((s) => (s > 1 ? ((s - 1) as 1 | 2 | 3) : s))} disabled={step === 1}>
            {t("action.back")}
          </Button>
          {step < 3 ? (
            <Button
              variant="primary"
              onClick={() => setStep((s) => ((s + 1) as 1 | 2 | 3))}
              disabled={step === 1 && !name.trim()}
            >
              {t("action.next")}
            </Button>
          ) : (
            <Button
              variant="primary"
              onClick={() => void handleCreate()}
              disabled={connState !== "connected" || !name.trim()}
            >
              {t("create.submit")}
            </Button>
          )}
        </div>
      </Card>
    </section>
  );
}
