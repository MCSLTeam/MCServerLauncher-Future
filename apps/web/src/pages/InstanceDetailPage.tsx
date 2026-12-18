import { useEffect, useRef, useState } from "react";
import { useParams, Link } from "react-router-dom";
import { AnimatePresence, motion } from "framer-motion";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import {
  ArrowLeft,
  Download,
  FilePlus,
  FolderPlus,
  Play,
  RefreshCw,
  Save,
  Send,
  Square,
  Trash2,
  Upload,
} from "lucide-react";

import { BinaryFrameKind } from "@mcslteam/mcsl-protocol-ts";
import { Badge, Button, Card, EmptyState, Input, PageHeader, TextArea } from "@mcslteam/mcsl-ui-kit";

import type { DirEntry, ProcessSnapshot } from "../api/types.ts";
import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

type TabId = "console" | "files" | "settings" | "rules" | "report";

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
  const [uploadStatus, setUploadStatus] = useState<string | null>(null);

  // Settings / rules JSON state
  const [settingsJson, setSettingsJson] = useState("{}");
  const [rulesJson, setRulesJson] = useState("[]");
  const [savedNotice, setSavedNotice] = useState<string | null>(null);

  const termContainerRef = useRef<HTMLDivElement | null>(null);
  const termRef = useRef<Terminal | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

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

    const onResize = () => fit.fit();
    window.addEventListener("resize", onResize);
    return () => {
      window.removeEventListener("resize", onResize);
      term.dispose();
      termRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, client, id]);

  useEffect(() => {
    if (tab === "files") void loadDir(cwd);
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
    setTimeout(() => void loadLogs(), 120);
  }

  async function handleOpenFile(entry: DirEntry) {
    const nextPath = cwd === "." ? entry.name : `${cwd}/${entry.name}`;
    if (entry.is_dir) {
      await loadDir(nextPath);
      return;
    }
    if (!client) return;
    const res = await client.request<{ content: string }>("mcsl.file.read", { path: nextPath });
    setEditingPath(nextPath);
    setEditingContent(res.content ?? "");
  }

  async function handleSaveFile() {
    if (!client || !editingPath) return;
    await client.request("mcsl.file.write", { path: editingPath, content: editingContent });
    setEditingPath(null);
    await loadDir(cwd);
  }

  async function handleNewFolder() {
    if (!client) return;
    const name = window.prompt(t("detail.files.prompt_name"));
    if (!name?.trim()) return;
    const target = cwd === "." ? name.trim() : `${cwd}/${name.trim()}`;
    await client.request("mcsl.directory.create", { path: target });
    await loadDir(cwd);
  }

  async function handleNewFile() {
    if (!client) return;
    const name = window.prompt(t("detail.files.prompt_name"));
    if (!name?.trim()) return;
    const target = cwd === "." ? name.trim() : `${cwd}/${name.trim()}`;
    await client.request("mcsl.file.write", { path: target, content: "" });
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
        subtitle={id}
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

      <AnimatePresence mode="wait">
        <motion.div
          key={tab}
          initial={{ opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -4 }}
          transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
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
              <label className="text-xs font-medium text-[var(--muted)]">
                {t("detail.console.program_label")}
              </label>
              <Input value={program} onChange={(e) => setProgram(e.target.value)} />
            </div>
            <div className="space-y-1">
              <label className="text-xs font-medium text-[var(--muted)]">
                {t("detail.console.args_label")}
              </label>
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
              <Button size="sm" onClick={() => void handleNewFolder()}>
                <FolderPlus className="h-3.5 w-3.5" />
                {t("action.new_folder")}
              </Button>
              <Button size="sm" onClick={() => void handleNewFile()}>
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
            <Card className="space-y-3 p-4">
              <div className="flex items-center justify-between">
                <span className="text-sm font-semibold">
                  {t("detail.files.editor_title")}: <code>{editingPath}</code>
                </span>
                <div className="flex gap-2">
                  <Button size="sm" onClick={() => setEditingPath(null)}>
                    {t("action.cancel")}
                  </Button>
                  <Button size="sm" variant="primary" onClick={() => void handleSaveFile()}>
                    <Save className="h-3.5 w-3.5" />
                    {t("action.save")}
                  </Button>
                </div>
              </div>
              <TextArea
                value={editingContent}
                onChange={(e) => setEditingContent(e.target.value)}
                rows={14}
                fullWidth
                className="font-mono text-xs"
              />
            </Card>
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

      {tab === "settings" && (
        <Card className="space-y-3 p-5">
          <label className="text-sm font-semibold">{t("detail.settings.json_label")}</label>
          <TextArea
            value={settingsJson}
            onChange={(e) => setSettingsJson(e.target.value)}
            rows={10}
            fullWidth
            className="font-mono text-xs"
          />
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
          <label className="text-sm font-semibold">{t("detail.rules.json_label")}</label>
          <TextArea
            value={rulesJson}
            onChange={(e) => setRulesJson(e.target.value)}
            rows={10}
            fullWidth
            className="font-mono text-xs"
          />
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
            <div className="mt-1 font-semibold">{String(proc?.console_attachable ?? false)}</div>
          </div>
          <div>
            <div className="text-xs text-[var(--muted)]">{t("detail.report.log_only")}</div>
            <div className="mt-1 font-semibold">{String(proc?.log_only_after_restart ?? false)}</div>
          </div>
          <div>
            <div className="text-xs text-[var(--muted)]">{t("detail.report.version")}</div>
            <div className="mt-1 font-semibold">{instance?.version ?? "-"}</div>
          </div>
        </Card>
      )}
        </motion.div>
      </AnimatePresence>
    </section>
  );
}
