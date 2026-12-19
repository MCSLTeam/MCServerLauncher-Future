import { Suspense, lazy, useEffect, useRef, useState } from "react";
import { useParams, Link } from "react-router-dom";
import { motion } from "framer-motion";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import {
  Archive,
  ArrowLeft,
  Clock,
  Download,
  FilePlus,
  FolderPlus,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  Send,
  Square,
  Trash2,
  Upload,
} from "lucide-react";

import { BinaryFrameKind, type EventNotification } from "@mcslteam/mcsl-protocol-ts";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Input,
  Label,
  Modal,
  PageHeader,
} from "@mcslteam/mcsl-ui-kit";

const CodeEditor = lazy(() => import("../components/CodeEditor.tsx"));

import type { DirEntry, ProcessSnapshot } from "../api/types.ts";
import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

type TabId = "console" | "files" | "backups" | "schedules" | "settings" | "rules" | "report";

interface BackupRecord {
  id: string;
  instance_id: string;
  label: string;
  size_bytes: number;
  created_at_ms: number;
}

interface RestorePlan {
  id: string;
  backup_id: string;
  confirm_token: string;
  confirmed: boolean;
  executed: boolean;
}

interface ScheduleRecord {
  id: string;
  instance_id?: string | null;
  name: string;
  cron: string;
  action: string;
  enabled: boolean;
  last_triggered_at_ms?: number | null;
}

export function InstanceDetailPage() {
  const { id = "" } = useParams();
  const { t } = useUiStore();
  const { client, instances, refreshInstances } = useMfpStore();
  const instance = instances.find((i) => i.id === id);

  const [tab, setTab] = useState<TabId>("console");
  const [proc, setProc] = useState<ProcessSnapshot | null>(null);
  const [program, setProgram] = useState("cat");
  const [argsText, setArgsText] = useState("");
  const [command, setCommand] = useState("");

  // Files state
  const [cwd, setCwd] = useState(".");
  const [entries, setEntries] = useState<DirEntry[]>([]);
  const [editingPath, setEditingPath] = useState<string | null>(null);
  const [editingContent, setEditingContent] = useState("");
  const [editingOriginal, setEditingOriginal] = useState("");
  const [uploadStatus, setUploadStatus] = useState<string | null>(null);

  // HeroUI v3 Modal prompt replacing window.prompt
  const [promptMode, setPromptMode] = useState<"folder" | "file" | null>(null);
  const [promptValue, setPromptValue] = useState("");

  // Backups state
  const [backups, setBackups] = useState<BackupRecord[]>([]);
  const [backupLabel, setBackupLabel] = useState("manual");
  const [restorePlan, setRestorePlan] = useState<RestorePlan | null>(null);
  const [restoreTokenInput, setRestoreTokenInput] = useState("");
  const [backupError, setBackupError] = useState<string | null>(null);

  // Schedules state
  const [schedules, setSchedules] = useState<ScheduleRecord[]>([]);
  const [schedName, setSchedName] = useState("Nightly Backup");
  const [schedCron, setSchedCron] = useState("0 3 * * *");
  const [schedAction, setSchedAction] = useState("backup");
  const [schedError, setSchedError] = useState<string | null>(null);

  // Settings / rules JSON state
  const [settingsJson, setSettingsJson] = useState("{}");
  const [rulesJson, setRulesJson] = useState("[]");
  const [savedNotice, setSavedNotice] = useState<string | null>(null);

  const termContainerRef = useRef<HTMLDivElement | null>(null);
  const termRef = useRef<Terminal | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const consoleOpenRef = useRef(false);

  async function loadProcess() {
    if (!client || !id) return;
    const res = await client.request<ProcessSnapshot>("mcsl.instance.process.get", {
      instance_id: id,
    });
    setProc(res);
  }

  async function loadLogs() {
    if (!client || !id || !termRef.current) return;
    const res = await client.request<{ lines: string[] }>("mcsl.instance.log.get", {
      instance_id: id,
      limit: 200,
    });
    termRef.current.clear();
    for (const line of res.lines ?? []) {
      termRef.current.writeln(line);
    }
  }

  async function loadDir(path = cwd) {
    if (!client) return;
    const res = await client.request<{ entries: DirEntry[] }>("mcsl.directory.list", { path });
    setEntries(res.entries ?? []);
    setCwd(path);
  }

  async function loadBackups() {
    if (!client || !id) return;
    const res = await client.request<{ backups: BackupRecord[] }>("mcsl.backup.list", {
      instance_id: id,
    });
    setBackups(res.backups ?? []);
  }

  async function loadSchedules() {
    if (!client || !id) return;
    const res = await client.request<{ schedules: ScheduleRecord[] }>("mcsl.schedule.list", {
      instance_id: id,
    });
    setSchedules(res.schedules ?? []);
  }

  async function loadMeta() {
    if (!client || !id) return;
    const s = await client.request<{ settings: unknown }>("mcsl.instance.settings.get", {
      instance_id: id,
    });
    setSettingsJson(JSON.stringify(s.settings ?? {}, null, 2));
    const r = await client.request<{ rules: unknown }>("mcsl.instance.event-rules.get", {
      instance_id: id,
    });
    setRulesJson(JSON.stringify(r.rules ?? [], null, 2));
  }

  useEffect(() => {
    void loadProcess();
    void loadMeta();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [client, id]);

  useEffect(() => {
    if (tab !== "console" || !termContainerRef.current) return;
    const term = new Terminal({
      convertEol: true,
      fontSize: 13,
      theme: {
        background: "#0a0a0a",
        foreground: "#e5e5e5",
        cursor: "#22E8B5",
      },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(termContainerRef.current);
    fit.fit();
    termRef.current = term;
    void loadLogs();

    const syncConsoleSize = () => {
      fit.fit();
      if (client && id && consoleOpenRef.current) {
        void client
          .request("mcsl.instance.console.resize", {
            instance_id: id,
            cols: term.cols,
            rows: term.rows,
          })
          .catch(() => {});
      }
    };

    let unsubLog: (() => void) | undefined;
    if (client && id) {
      unsubLog = client.onEvent((ev: EventNotification) => {
        if (ev.method !== "mcsl.event.instance.log") return;
        const meta = ev.params.meta as { instance_id?: string } | null | undefined;
        const data = ev.params.data as { log?: string } | null | undefined;
        if (meta?.instance_id === id && typeof data?.log === "string") {
          term.writeln(data.log);
        }
      });
      void client.subscribe("mcsl.event.instance.log").catch(() => {});
      void client
        .request("mcsl.instance.console.open", {
          instance_id: id,
          cols: term.cols,
          rows: term.rows,
        })
        .then(() => {
          consoleOpenRef.current = true;
        })
        .catch(() => {
          consoleOpenRef.current = false;
        });
    }

    window.addEventListener("resize", syncConsoleSize);
    return () => {
      window.removeEventListener("resize", syncConsoleSize);
      unsubLog?.();
      if (client && id && consoleOpenRef.current) {
        consoleOpenRef.current = false;
        void client.request("mcsl.instance.console.close", { instance_id: id }).catch(() => {});
      }
      term.dispose();
      termRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, client, id]);

  useEffect(() => {
    if (tab === "files") void loadDir(cwd);
    if (tab === "backups") void loadBackups();
    if (tab === "schedules") void loadSchedules();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, client]);

  async function handleStart() {
    if (!client || !id) return;
    const args = argsText.trim() ? argsText.trim().split(/\s+/) : [];
    await client.request("mcsl.instance.start", { instance_id: id, program, args });
    await loadProcess();
    await refreshInstances();
  }

  async function handleHalt() {
    if (!client || !id) return;
    await client.request("mcsl.instance.halt", { instance_id: id });
    await loadProcess();
    await refreshInstances();
  }

  async function handleSendCommand(e: React.FormEvent) {
    e.preventDefault();
    if (!client || !id || !command.trim()) return;
    await client.request("mcsl.instance.command.send", {
      instance_id: id,
      command: command.trim(),
    });
    setCommand("");
  }

  async function handleOpenFile(entry: DirEntry) {
    const nextPath = cwd === "." ? entry.name : `${cwd}/${entry.name}`;
    if (entry.is_dir) {
      await loadDir(nextPath);
      return;
    }
    if (!client) return;
    const res = await client.request<{ content: string }>("mcsl.file.read", { path: nextPath });
    const content = res.content ?? "";
    setEditingPath(nextPath);
    setEditingContent(content);
    setEditingOriginal(content);
  }

  async function handleReloadFile() {
    if (!client || !editingPath) return;
    const res = await client.request<{ content: string }>("mcsl.file.read", { path: editingPath });
    const content = res.content ?? "";
    setEditingContent(content);
    setEditingOriginal(content);
  }

  async function handleSaveFile() {
    if (!client || !editingPath) return;
    await client.request("mcsl.file.write", { path: editingPath, content: editingContent });
    setEditingOriginal(editingContent);
    setSavedNotice(t("action.saved"));
    setTimeout(() => setSavedNotice(null), 1800);
    await loadDir(cwd);
  }

  async function handleSubmitPrompt(e: React.FormEvent) {
    e.preventDefault();
    if (!client || !promptMode || !promptValue.trim()) return;
    const name = promptValue.trim();
    const target = cwd === "." ? name : `${cwd}/${name}`;
    if (promptMode === "folder") {
      await client.request("mcsl.directory.create", { path: target });
    } else {
      await client.request("mcsl.file.write", { path: target, content: "" });
    }
    setPromptMode(null);
    setPromptValue("");
    await loadDir(cwd);
  }

  async function handleDeleteEntry(entry: DirEntry) {
    if (!client) return;
    const target = cwd === "." ? entry.name : `${cwd}/${entry.name}`;
    if (entry.is_dir) {
      await client.request("mcsl.directory.delete", { path: target });
    } else {
      await client.request("mcsl.file.delete", { path: target });
    }
    await loadDir(cwd);
  }

  async function handleUploadFile(file: File | undefined) {
    if (!client || !file) return;
    const target = cwd === "." ? file.name : `${cwd}/${file.name}`;
    setUploadStatus(`${t("detail.files.uploading")}: 0%`);
    const open = await client.request<{ session_id: string; max_chunk_size: number }>(
      "mcsl.file.upload.open",
      { path: target, max_chunk_size: 262_144 },
    );
    const buf = new Uint8Array(await file.arrayBuffer());
    const chunkSize = open.max_chunk_size;
    let offset = 0;

    const unsub = client.onUploadAck((ack) => {
      if (ack.params.session_id === open.session_id && ack.params.status === "accepted") {
        const pct = buf.byteLength
          ? Math.min(100, Math.round(((ack.params.offset + ack.params.length) / buf.byteLength) * 100))
          : 100;
        setUploadStatus(`${t("detail.files.uploading")}: ${pct}%`);
      }
    });

    try {
      while (offset < buf.byteLength) {
        const slice = buf.subarray(offset, offset + chunkSize);
        client.sendBinaryFrame(BinaryFrameKind.UploadChunk, open.session_id, BigInt(offset), slice);
        offset += slice.byteLength;
      }
      await client.request("mcsl.file.upload.close", { session_id: open.session_id });
      setUploadStatus(null);
      await loadDir(cwd);
    } finally {
      unsub();
    }
  }

  async function handleDownloadFile(entry: DirEntry) {
    if (!client) return;
    const target = cwd === "." ? entry.name : `${cwd}/${entry.name}`;
    const open = await client.request<{ session_id: string; size: number; max_chunk_size: number }>(
      "mcsl.file.download.open",
      { path: target },
    );
    const parts: BlobPart[] = [];
    let offset = 0;
    let done = false;

    const waitNextChunk = () =>
      new Promise<Uint8Array>((resolve) => {
        const unsub = client.onBinary((frame) => {
          if (frame.header.sessionId === open.session_id) {
            unsub();
            resolve(new Uint8Array(frame.payload));
          }
        });
      });

    while (!done) {
      const chunkPromise = waitNextChunk();
      const resp = await client.request<{ length: number; is_final: boolean }>(
        "mcsl.file.download.read",
        { session_id: open.session_id, offset, length: open.max_chunk_size },
      );
      const chunk = await chunkPromise;
      parts.push(new Uint8Array(chunk));
      offset += resp.length;
      done = resp.is_final;
    }
    await client.request("mcsl.file.download.close", { session_id: open.session_id });

    const blob = new Blob(parts);
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = entry.name;
    a.click();
    URL.revokeObjectURL(a.href);
  }

  // Backup handlers
  async function handleCreateBackup(e: React.FormEvent) {
    e.preventDefault();
    if (!client || !id) return;
    setBackupError(null);
    try {
      await client.request("mcsl.backup.create", {
        instance_id: id,
        label: backupLabel.trim() || "manual",
      });
      await loadBackups();
    } catch (err) {
      setBackupError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleDeleteBackup(backupId: string) {
    if (!client) return;
    await client.request("mcsl.backup.delete", { id: backupId });
    await loadBackups();
  }

  async function handlePruneBackups() {
    if (!client || !id) return;
    await client.request("mcsl.backup.prune", { instance_id: id, keep_latest: 3 });
    await loadBackups();
  }

  async function handlePlanRestore(backupId: string) {
    if (!client) return;
    setBackupError(null);
    const res = await client.request<{ plan: RestorePlan }>("mcsl.backup.restore.plan", {
      backup_id: backupId,
    });
    setRestorePlan(res.plan);
    setRestoreTokenInput("");
  }

  async function handleConfirmAndExecuteRestore(e: React.FormEvent) {
    e.preventDefault();
    if (!client || !restorePlan) return;
    setBackupError(null);
    try {
      await client.request("mcsl.backup.restore.confirm", {
        plan_id: restorePlan.id,
        confirm_token: restoreTokenInput.trim(),
      });
      await client.request("mcsl.backup.restore.execute", {
        plan_id: restorePlan.id,
      });
      setRestorePlan(null);
      setRestoreTokenInput("");
      setSavedNotice(t("action.saved"));
      setTimeout(() => setSavedNotice(null), 1800);
    } catch (err) {
      setBackupError(err instanceof Error ? err.message : String(err));
    }
  }

  // Schedule handlers
  async function handleCreateSchedule(e: React.FormEvent) {
    e.preventDefault();
    if (!client || !id) return;
    setSchedError(null);
    try {
      await client.request("mcsl.schedule.create", {
        instance_id: id,
        name: schedName.trim() || "schedule",
        cron: schedCron.trim(),
        action: schedAction.trim() || "backup",
        enabled: true,
      });
      await loadSchedules();
    } catch (err) {
      setSchedError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleToggleSchedule(s: ScheduleRecord) {
    if (!client) return;
    await client.request("mcsl.schedule.enable", { id: s.id, enabled: !s.enabled });
    await loadSchedules();
  }

  async function handleTriggerSchedule(schedId: string) {
    if (!client) return;
    await client.request("mcsl.schedule.trigger", { id: schedId });
    await loadSchedules();
  }

  async function handleDeleteSchedule(schedId: string) {
    if (!client) return;
    await client.request("mcsl.schedule.delete", { id: schedId });
    await loadSchedules();
  }

  async function handleSaveSettings() {
    if (!client || !id) return;
    await client.request("mcsl.instance.settings.update", {
      instance_id: id,
      settings: JSON.parse(settingsJson),
    });
    setSavedNotice(t("action.saved"));
    setTimeout(() => setSavedNotice(null), 1800);
  }

  async function handleSaveRules() {
    if (!client || !id) return;
    await client.request("mcsl.instance.event-rules.update", {
      instance_id: id,
      rules: JSON.parse(rulesJson),
    });
    setSavedNotice(t("action.saved"));
    setTimeout(() => setSavedNotice(null), 1800);
  }

  const isLogOnly = proc?.log_only_after_restart === true;
  const canSendCommand = proc?.console_attachable === true && !isLogOnly;

  return (
    <section className="space-y-5">
      <div className="flex items-center gap-3">
        <Link to="/instances">
          <Button size="sm" variant="ghost">
            <ArrowLeft className="h-4 w-4" />
            {t("nav.instances")}
          </Button>
        </Link>
      </div>

      <PageHeader
        title={instance?.name ?? id}
        actions={
          <>
            {proc && (
              <Badge tone={isLogOnly ? "warning" : proc.console_attachable ? "success" : "neutral"}>
                {isLogOnly ? t("status.log_only") : proc.observed_state}
              </Badge>
            )}
            <Button size="sm" variant="primary" onClick={() => void handleStart()}>
              <Play className="h-3.5 w-3.5" />
              {t("action.start")}
            </Button>
            <Button size="sm" variant="danger" onClick={() => void handleHalt()}>
              <Square className="h-3.5 w-3.5" />
              {t("action.halt")}
            </Button>
          </>
        }
      />

      <div className="flex flex-wrap gap-2 border-b border-[var(--border)] pb-2">
        {(
          [
            ["console", "detail.tab.console"],
            ["files", "detail.tab.files"],
            ["backups", "detail.tab.backups"],
            ["schedules", "detail.tab.schedules"],
            ["settings", "detail.tab.settings"],
            ["rules", "detail.tab.rules"],
            ["report", "detail.tab.report"],
          ] as const
        ).map(([tabId, labelKey]) => (
          <Button
            key={tabId}
            size="sm"
            variant={tab === tabId ? "primary" : "ghost"}
            onClick={() => setTab(tabId)}
          >
            {t(labelKey)}
          </Button>
        ))}
      </div>

      <motion.div
        key={tab}
        initial={{ opacity: 0, y: 14 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      >
        {tab === "console" && (
          <div className="space-y-4">
            {isLogOnly && (
              <div className="rounded-lg border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900 dark:border-amber-800 dark:bg-amber-950/50 dark:text-amber-200">
                {t("detail.console.log_only_warning")}
              </div>
            )}

            <Card className="grid grid-cols-1 gap-3 p-4 sm:grid-cols-2">
              <div className="space-y-1">
                <Label className="text-xs font-medium text-[var(--muted)]">
                  {t("detail.console.program_label")}
                </Label>
                <Input value={program} onChange={(e) => setProgram(e.target.value)} />
              </div>
              <div className="space-y-1">
                <Label className="text-xs font-medium text-[var(--muted)]">
                  {t("detail.console.args_label")}
                </Label>
                <Input value={argsText} onChange={(e) => setArgsText(e.target.value)} />
              </div>
            </Card>

            <Card className="overflow-hidden bg-neutral-950 p-2">
              <div ref={termContainerRef} className="h-[340px] w-full" />
            </Card>

            <form onSubmit={(e) => void handleSendCommand(e)} className="flex gap-2">
              <Input
                value={command}
                onChange={(e) => setCommand(e.target.value)}
                placeholder={
                  canSendCommand
                    ? t("detail.console.command_placeholder")
                    : t("detail.console.not_running_hint")
                }
                disabled={!canSendCommand}
              />
              <Button type="submit" variant="primary" disabled={!canSendCommand || !command.trim()}>
                <Send className="h-4 w-4" />
                {t("action.send")}
              </Button>
              <Button type="button" onClick={() => void loadLogs()}>
                <RefreshCw className="h-4 w-4" />
              </Button>
            </form>
          </div>
        )}

        {tab === "files" && (
          <div className="space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="text-sm text-[var(--muted)]">
                {t("detail.files.path")}: <code className="font-mono">{cwd}</code>
              </div>
              <div className="flex flex-wrap gap-2">
                {cwd !== "." && (
                  <Button
                    size="sm"
                    onClick={() => {
                      const parts = cwd.split("/");
                      parts.pop();
                      void loadDir(parts.length ? parts.join("/") : ".");
                    }}
                  >
                    {t("action.back")}
                  </Button>
                )}
                <Button
                  size="sm"
                  onClick={() => {
                    setPromptValue("");
                    setPromptMode("folder");
                  }}
                >
                  <FolderPlus className="h-3.5 w-3.5" />
                  {t("action.new_folder")}
                </Button>
                <Button
                  size="sm"
                  onClick={() => {
                    setPromptValue("");
                    setPromptMode("file");
                  }}
                >
                  <FilePlus className="h-3.5 w-3.5" />
                  {t("action.new_file")}
                </Button>
                <input
                  ref={fileInputRef}
                  type="file"
                  className="hidden"
                  onChange={(e) => {
                    void handleUploadFile(e.target.files?.[0]);
                    e.target.value = "";
                  }}
                />
                <Button
                  size="sm"
                  variant="primary"
                  onClick={() => fileInputRef.current?.click()}
                >
                  <Upload className="h-3.5 w-3.5" />
                  {t("action.upload")}
                </Button>
              </div>
            </div>

            {uploadStatus && <p className="text-xs text-[var(--brand-text)]">{uploadStatus}</p>}

            {editingPath ? (
              <div className="space-y-2">
                {savedNotice && <p className="text-xs text-[var(--brand-text)]">{savedNotice}</p>}
                <Suspense
                  fallback={
                    <Card className="p-10 text-center text-xs text-[var(--muted)]">
                      {t("detail.files.editor_loading")}
                    </Card>
                  }
                >
                  <CodeEditor
                    filename={editingPath}
                    value={editingContent}
                    onChange={setEditingContent}
                    dirty={editingContent !== editingOriginal}
                    showToolbar
                    height="520px"
                    onSave={() => void handleSaveFile()}
                    onReload={() => void handleReloadFile()}
                    onClose={() => setEditingPath(null)}
                  />
                </Suspense>
              </div>
            ) : (
              <Card className="p-0">
                {entries.length === 0 ? (
                  <EmptyState message={t("detail.files.empty")} />
                ) : (
                  <div className="overflow-x-auto">
                    <table className="w-full text-left text-sm">
                      <thead className="border-b border-[var(--border)] bg-[var(--background)] text-xs uppercase text-[var(--muted)]">
                        <tr>
                          <th className="whitespace-nowrap px-4 py-3">{t("detail.files.name")}</th>
                          <th className="whitespace-nowrap px-4 py-3">{t("detail.files.type")}</th>
                          <th className="whitespace-nowrap px-4 py-3">{t("detail.files.size")}</th>
                          <th className="whitespace-nowrap px-4 py-3 text-right">
                            {t("instances.actions")}
                          </th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-[var(--border)]">
                        {entries.map((entry) => (
                          <tr key={entry.name}>
                            <td className="px-4 py-2.5">
                              <Button
                                size="sm"
                                variant="ghost"
                                onClick={() => void handleOpenFile(entry)}
                                className="max-w-full justify-start truncate px-2 font-medium text-[var(--brand-text)]"
                              >
                                {entry.name}
                              </Button>
                            </td>
                            <td className="whitespace-nowrap px-4 py-2.5 text-xs text-[var(--muted)]">
                              {entry.is_dir ? t("detail.files.dir") : t("detail.files.file")}
                            </td>
                            <td className="whitespace-nowrap px-4 py-2.5 text-xs text-[var(--muted)]">
                              {entry.is_dir ? "-" : `${entry.size} B`}
                            </td>
                            <td className="whitespace-nowrap px-4 py-2.5 text-right">
                              <div className="inline-flex gap-1">
                                {!entry.is_dir && (
                                  <Button
                                    size="sm"
                                    variant="ghost"
                                    isIconOnly
                                    onClick={() => void handleDownloadFile(entry)}
                                    title={t("action.download")}
                                  >
                                    <Download className="h-3.5 w-3.5" />
                                  </Button>
                                )}
                                <Button
                                  size="sm"
                                  variant="danger"
                                  isIconOnly
                                  onClick={() => void handleDeleteEntry(entry)}
                                  title={t("action.delete")}
                                >
                                  <Trash2 className="h-3.5 w-3.5" />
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
            )}
          </div>
        )}

        {tab === "backups" && (
          <div className="space-y-4">
            <form onSubmit={(e) => void handleCreateBackup(e)}>
              <Card className="flex flex-wrap items-end gap-3 p-4">
                <div className="min-w-48 flex-1 space-y-1">
                  <Label className="text-xs font-medium">{t("detail.backups.label")}</Label>
                  <Input
                    value={backupLabel}
                    onChange={(e) => setBackupLabel(e.target.value)}
                    placeholder={t("detail.backups.label_placeholder")}
                  />
                </div>
                <Button type="submit" variant="primary" size="sm">
                  <Archive className="h-3.5 w-3.5" />
                  {t("detail.backups.create")}
                </Button>
                <Button type="button" size="sm" onClick={() => void handlePruneBackups()}>
                  {t("detail.backups.prune")}
                </Button>
              </Card>
            </form>

            {backupError && <p className="text-xs text-rose-500">{backupError}</p>}
            {savedNotice && <p className="text-xs text-[var(--brand-text)]">{savedNotice}</p>}

            <Card className="p-0">
              {backups.length === 0 ? (
                <EmptyState message={t("detail.backups.empty")} />
              ) : (
                <ul className="divide-y divide-[var(--border)]">
                  {backups.map((b) => (
                    <li
                      key={b.id}
                      className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 text-sm"
                    >
                      <div className="space-y-0.5">
                        <div className="font-medium">{b.label}</div>
                        <div className="font-mono text-xs text-[var(--muted)]">
                          {b.size_bytes} B · {new Date(b.created_at_ms).toLocaleString()}
                        </div>
                      </div>
                      <div className="flex shrink-0 gap-1.5">
                        <Button size="sm" onClick={() => void handlePlanRestore(b.id)}>
                          <RotateCcw className="h-3.5 w-3.5" />
                          {t("detail.backups.restore")}
                        </Button>
                        <Button
                          size="sm"
                          variant="danger"
                          isIconOnly
                          title={t("action.delete")}
                          onClick={() => void handleDeleteBackup(b.id)}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </Button>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </Card>
          </div>
        )}

        {tab === "schedules" && (
          <div className="space-y-4">
            <form onSubmit={(e) => void handleCreateSchedule(e)}>
              <Card className="grid grid-cols-1 gap-3 p-4 md:grid-cols-4 md:items-end">
                <div className="space-y-1">
                  <Label className="text-xs font-medium">{t("detail.schedules.name")}</Label>
                  <Input value={schedName} onChange={(e) => setSchedName(e.target.value)} />
                </div>
                <div className="space-y-1">
                  <Label className="text-xs font-medium">{t("detail.schedules.cron")}</Label>
                  <Input value={schedCron} onChange={(e) => setSchedCron(e.target.value)} />
                </div>
                <div className="space-y-1">
                  <Label className="text-xs font-medium">{t("detail.schedules.action")}</Label>
                  <Input value={schedAction} onChange={(e) => setSchedAction(e.target.value)} />
                </div>
                <Button type="submit" variant="primary" size="sm">
                  <Plus className="h-3.5 w-3.5" />
                  {t("detail.schedules.create")}
                </Button>
              </Card>
            </form>

            {schedError && <p className="text-xs text-rose-500">{schedError}</p>}

            <Card className="p-0">
              {schedules.length === 0 ? (
                <EmptyState message={t("detail.schedules.empty")} />
              ) : (
                <ul className="divide-y divide-[var(--border)]">
                  {schedules.map((s) => (
                    <li
                      key={s.id}
                      className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 text-sm"
                    >
                      <div className="space-y-0.5">
                        <div className="flex items-center gap-2 font-medium">
                          <Clock className="h-3.5 w-3.5 text-[var(--brand-text)]" />
                          <span>{s.name}</span>
                          <Badge tone={s.enabled ? "success" : "neutral"}>
                            {s.enabled ? t("common.enabled") : t("common.disabled")}
                          </Badge>
                        </div>
                        <div className="font-mono text-xs text-[var(--muted)]">
                          {s.cron} → {s.action}
                        </div>
                      </div>
                      <div className="flex shrink-0 gap-1.5">
                        <Button size="sm" onClick={() => void handleToggleSchedule(s)}>
                          {s.enabled ? t("common.disabled") : t("common.enabled")}
                        </Button>
                        <Button size="sm" variant="primary" onClick={() => void handleTriggerSchedule(s.id)}>
                          {t("detail.schedules.trigger")}
                        </Button>
                        <Button
                          size="sm"
                          variant="danger"
                          isIconOnly
                          title={t("action.delete")}
                          onClick={() => void handleDeleteSchedule(s.id)}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </Button>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </Card>
          </div>
        )}

        {tab === "settings" && (
          <Card className="space-y-3 p-5">
            <Label className="text-sm font-semibold">{t("detail.settings.json_label")}</Label>
            <Suspense
              fallback={
                <div className="p-8 text-center text-xs text-[var(--muted)]">
                  {t("detail.files.editor_loading")}
                </div>
              }
            >
              <CodeEditor
                language="json"
                value={settingsJson}
                onChange={setSettingsJson}
                height="320px"
                onSave={() => void handleSaveSettings()}
              />
            </Suspense>
            <div className="flex items-center gap-3">
              <Button variant="primary" size="sm" onClick={() => void handleSaveSettings()}>
                <Save className="h-3.5 w-3.5" />
                {t("action.save")}
              </Button>
              {savedNotice && <span className="text-xs text-[var(--brand-text)]">{savedNotice}</span>}
            </div>
          </Card>
        )}

        {tab === "rules" && (
          <Card className="space-y-3 p-5">
            <Label className="text-sm font-semibold">{t("detail.rules.json_label")}</Label>
            <Suspense
              fallback={
                <div className="p-8 text-center text-xs text-[var(--muted)]">
                  {t("detail.files.editor_loading")}
                </div>
              }
            >
              <CodeEditor
                language="json"
                value={rulesJson}
                onChange={setRulesJson}
                height="320px"
                onSave={() => void handleSaveRules()}
              />
            </Suspense>
            <div className="flex items-center gap-3">
              <Button variant="primary" size="sm" onClick={() => void handleSaveRules()}>
                <Save className="h-3.5 w-3.5" />
                {t("action.save")}
              </Button>
              {savedNotice && <span className="text-xs text-[var(--brand-text)]">{savedNotice}</span>}
            </div>
          </Card>
        )}

        {tab === "report" && (
          <Card className="grid grid-cols-1 gap-4 p-5 sm:grid-cols-3">
            <div>
              <div className="text-xs text-[var(--muted)]">{t("detail.report.attachable")}</div>
              <div className="mt-1 font-semibold">
                {proc?.console_attachable ? t("common.enabled") : t("common.disabled")}
              </div>
            </div>
            <div>
              <div className="text-xs text-[var(--muted)]">{t("detail.report.log_only")}</div>
              <div className="mt-1 font-semibold">
                {isLogOnly ? t("common.enabled") : t("common.disabled")}
              </div>
            </div>
            <div>
              <div className="text-xs text-[var(--muted)]">{t("detail.report.version")}</div>
              <div className="mt-1 font-mono font-semibold">{instance?.version ?? "-"}</div>
            </div>
          </Card>
        )}
      </motion.div>

      {/* HeroUI v3 Modal for New Folder / New File (replaces window.prompt) */}
      <Modal isOpen={promptMode !== null} onOpenChange={(open) => !open && setPromptMode(null)}>
        <Modal.Backdrop>
          <Modal.Container>
            <Modal.Dialog>
              <form onSubmit={(e) => void handleSubmitPrompt(e)}>
                <Modal.Header>
                  <Modal.Heading>
                    {promptMode === "folder"
                      ? t("detail.files.new_folder_title")
                      : t("detail.files.new_file_title")}
                  </Modal.Heading>
                </Modal.Header>
                <Modal.Body>
                  <div className="space-y-1.5">
                    <Label className="text-xs font-medium">{t("detail.files.prompt_name")}</Label>
                    <Input
                      autoFocus
                      value={promptValue}
                      onChange={(e) => setPromptValue(e.target.value)}
                    />
                  </div>
                </Modal.Body>
                <Modal.Footer>
                  <Button variant="ghost" onClick={() => setPromptMode(null)}>
                    {t("action.cancel")}
                  </Button>
                  <Button type="submit" variant="primary" disabled={!promptValue.trim()}>
                    {t("action.create")}
                  </Button>
                </Modal.Footer>
              </form>
            </Modal.Dialog>
          </Modal.Container>
        </Modal.Backdrop>
      </Modal>

      {/* HeroUI v3 Modal for Backup Restore confirmation token */}
      <Modal isOpen={restorePlan !== null} onOpenChange={(open) => !open && setRestorePlan(null)}>
        <Modal.Backdrop>
          <Modal.Container>
            <Modal.Dialog>
              <form onSubmit={(e) => void handleConfirmAndExecuteRestore(e)}>
                <Modal.Header>
                  <Modal.Heading>{t("detail.backups.restore_title")}</Modal.Heading>
                </Modal.Header>
                <Modal.Body className="space-y-3">
                  <p className="text-sm text-[var(--muted)]">{t("detail.backups.restore_warning")}</p>
                  <div className="rounded-lg border border-[var(--border)] bg-[var(--background)] p-2.5">
                    <code className="break-all font-mono text-xs">{restorePlan?.confirm_token}</code>
                  </div>
                  <div className="space-y-1.5">
                    <Label className="text-xs font-medium">{t("detail.backups.confirm_token")}</Label>
                    <Input
                      autoFocus
                      value={restoreTokenInput}
                      onChange={(e) => setRestoreTokenInput(e.target.value)}
                    />
                  </div>
                  {backupError && <p className="text-xs text-rose-500">{backupError}</p>}
                </Modal.Body>
                <Modal.Footer>
                  <Button variant="ghost" onClick={() => setRestorePlan(null)}>
                    {t("action.cancel")}
                  </Button>
                  <Button
                    type="submit"
                    variant="danger"
                    disabled={restoreTokenInput.trim() !== restorePlan?.confirm_token}
                  >
                    {t("detail.backups.confirm_execute")}
                  </Button>
                </Modal.Footer>
              </form>
            </Modal.Dialog>
          </Modal.Container>
        </Modal.Backdrop>
      </Modal>
    </section>
  );
}
