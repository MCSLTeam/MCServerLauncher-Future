import { useEffect, useMemo, useRef, useState } from "react";
import Editor, { loader, type OnMount } from "@monaco-editor/react";
import * as monaco from "monaco-editor";
import EditorWorker from "monaco-editor/editor/editor.worker?worker";
import JsonWorker from "monaco-editor/language/json/json.worker?worker";
import {
  Map as MapIcon,
  Minus,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  WrapText,
} from "lucide-react";

import { Badge, Button } from "@mcslteam/mcsl-ui-kit";

import { useUiStore } from "../stores/uiStore.ts";

let monacoConfigured = false;

function ensureMonacoConfigured() {
  if (monacoConfigured) return;
  monacoConfigured = true;

  self.MonacoEnvironment = {
    getWorker(_moduleId: string, label: string) {
      if (label === "json") {
        return new JsonWorker();
      }
      return new EditorWorker();
    },
  };

  // Register custom Minecraft server config/log tokenizers matching legacy editor experience.
  if (!monaco.languages.getLanguages().some((l) => l.id === "mcsl-properties")) {
    monaco.languages.register({
      id: "mcsl-properties",
      extensions: [".properties", ".ini", ".cfg", ".conf", ".toml"],
    });
    monaco.languages.setMonarchTokensProvider("mcsl-properties", {
      tokenizer: {
        root: [
          [/^\s*[#;].*$/, "comment"],
          [/^\s*\[[^\]]+\]/, "type"],
          [/^([A-Za-z0-9_.-]+)(\s*[=:]\s*)/, ["key", "delimiter"]],
          [/\b(true|false)\b/i, "keyword"],
          [/-?\d+(\.\d+)?/, "number"],
          [/"([^"\\]|\\.)*"/, "string"],
        ],
      },
    });
  }

  if (!monaco.languages.getLanguages().some((l) => l.id === "mcsl-log")) {
    monaco.languages.register({
      id: "mcsl-log",
      extensions: [".log"],
    });
    monaco.languages.setMonarchTokensProvider("mcsl-log", {
      tokenizer: {
        root: [
          [/\b\d{4}-\d{2}-\d{2}[T\s]\d{2}:\d{2}:\d{2}(?:[.,]\d+)?\b/, "number"],
          [/\[\d{2}:\d{2}:\d{2}\]/, "number"],
          [/\[(ERROR|FATAL|SEVERE)\]/i, "invalid"],
          [/\[(WARN|WARNING)\]/i, "keyword"],
          [/\[(INFO|DEBUG|TRACE)\]/i, "type"],
          [/\[[^\]]+\]/, "variable"],
          [/\bException\b|\bError\b/, "invalid"],
        ],
      },
    });
  }

  loader.config({ monaco });
}

export function detectEditorLanguage(filename?: string | null): string {
  if (!filename) return "plaintext";
  const lower = filename.toLowerCase();
  const ext = lower.includes(".") ? lower.slice(lower.lastIndexOf(".")) : "";
  switch (ext) {
    case ".json":
    case ".mcmeta":
      return "json";
    case ".yml":
    case ".yaml":
      return "yaml";
    case ".xml":
    case ".html":
      return "xml";
    case ".properties":
    case ".ini":
    case ".cfg":
    case ".conf":
    case ".toml":
      return "mcsl-properties";
    case ".log":
      return "mcsl-log";
    case ".sh":
    case ".bash":
    case ".zsh":
      return "shell";
    case ".bat":
    case ".cmd":
      return "bat";
    case ".md":
      return "markdown";
    case ".js":
    case ".mjs":
    case ".cjs":
      return "javascript";
    case ".ts":
    case ".mts":
    case ".cts":
      return "typescript";
    case ".css":
      return "css";
    default:
      return "plaintext";
  }
}

export interface CodeEditorProps {
  value: string;
  onChange: (value: string) => void;
  language?: string;
  filename?: string | null;
  height?: string;
  dirty?: boolean;
  readOnly?: boolean;
  showToolbar?: boolean;
  onSave?: () => void;
  onReload?: () => void;
  onClose?: () => void;
}

const DEFAULT_FONT_SIZE = 13;
const MIN_FONT_SIZE = 10;
const MAX_FONT_SIZE = 24;

export function CodeEditor({
  value,
  onChange,
  language,
  filename,
  height = "460px",
  dirty = false,
  readOnly = false,
  showToolbar = false,
  onSave,
  onReload,
  onClose,
}: CodeEditorProps) {
  ensureMonacoConfigured();

  const { dark, t } = useUiStore();
  const [wordWrap, setWordWrap] = useState(true);
  const [minimap, setMinimap] = useState(false);
  const [fontSize, setFontSize] = useState(DEFAULT_FONT_SIZE);
  const [cursor, setCursor] = useState({ line: 1, col: 1 });
  const [lineCount, setLineCount] = useState(1);

  const onSaveRef = useRef(onSave);
  onSaveRef.current = onSave;

  const resolvedLang = useMemo(
    () => language ?? detectEditorLanguage(filename),
    [language, filename],
  );

  useEffect(() => {
    setLineCount(value.split("\n").length);
  }, [value]);

  const handleMount: OnMount = (editor, monacoInstance) => {
    const pos = editor.getPosition();
    if (pos) {
      setCursor({ line: pos.lineNumber, col: pos.column });
    }
    const model = editor.getModel();
    if (model) {
      setLineCount(model.getLineCount());
    }

    editor.onDidChangeCursorPosition((ev) => {
      setCursor({ line: ev.position.lineNumber, col: ev.position.column });
    });
    editor.onDidChangeModelContent(() => {
      const m = editor.getModel();
      if (m) setLineCount(m.getLineCount());
    });

    // Legacy editor keyboard shortcuts: Ctrl/Cmd+S, Ctrl/Cmd+=/-/0 zoom
    editor.addCommand(monacoInstance.KeyMod.CtrlCmd | monacoInstance.KeyCode.KeyS, () => {
      onSaveRef.current?.();
    });
    editor.addCommand(monacoInstance.KeyMod.CtrlCmd | monacoInstance.KeyCode.Equal, () => {
      setFontSize((s) => Math.min(MAX_FONT_SIZE, s + 1));
    });
    editor.addCommand(monacoInstance.KeyMod.CtrlCmd | monacoInstance.KeyCode.Minus, () => {
      setFontSize((s) => Math.max(MIN_FONT_SIZE, s - 1));
    });
    editor.addCommand(monacoInstance.KeyMod.CtrlCmd | monacoInstance.KeyCode.Digit0, () => {
      setFontSize(DEFAULT_FONT_SIZE);
    });
  };

  return (
    <div className="overflow-hidden rounded-xl border border-[var(--border)] bg-[var(--surface)]">
      {showToolbar && (
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border)] px-3 py-2">
          <div className="flex min-w-0 items-center gap-2">
            {filename && (
              <code className="truncate font-mono text-xs font-semibold">{filename}</code>
            )}
            {dirty && <Badge tone="warning">{t("detail.files.editor_dirty")}</Badge>}
            <Badge tone="neutral">{resolvedLang}</Badge>
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            <Button
              size="sm"
              variant={wordWrap ? "primary" : "ghost"}
              title={t("detail.files.editor_wrap")}
              onClick={() => setWordWrap((v) => !v)}
            >
              <WrapText className="h-3.5 w-3.5" />
            </Button>
            <Button
              size="sm"
              variant={minimap ? "primary" : "ghost"}
              title={t("detail.files.editor_minimap")}
              onClick={() => setMinimap((v) => !v)}
            >
              <MapIcon className="h-3.5 w-3.5" />
            </Button>
            <Button
              size="sm"
              variant="ghost"
              isIconOnly
              title={t("detail.files.editor_zoom_out")}
              onClick={() => setFontSize((s) => Math.max(MIN_FONT_SIZE, s - 1))}
            >
              <Minus className="h-3.5 w-3.5" />
            </Button>
            <Button
              size="sm"
              variant="ghost"
              title={t("detail.files.editor_zoom_reset")}
              onClick={() => setFontSize(DEFAULT_FONT_SIZE)}
              className="px-2 font-mono text-xs"
            >
              {fontSize}px
            </Button>
            <Button
              size="sm"
              variant="ghost"
              isIconOnly
              title={t("detail.files.editor_zoom_in")}
              onClick={() => setFontSize((s) => Math.min(MAX_FONT_SIZE, s + 1))}
            >
              <Plus className="h-3.5 w-3.5" />
            </Button>
            {onReload && (
              <Button
                size="sm"
                variant="ghost"
                title={t("detail.files.editor_reload")}
                onClick={onReload}
              >
                <RefreshCw className="h-3.5 w-3.5" />
              </Button>
            )}
            {onClose && (
              <Button size="sm" variant="ghost" onClick={onClose}>
                <RotateCcw className="h-3.5 w-3.5" />
                {t("action.cancel")}
              </Button>
            )}
            {onSave && (
              <Button size="sm" variant="primary" onClick={onSave}>
                <Save className="h-3.5 w-3.5" />
                {t("action.save")}
              </Button>
            )}
          </div>
        </div>
      )}

      <div style={{ height }} className="w-full">
        <Editor
          height="100%"
          language={resolvedLang}
          theme={dark ? "vs-dark" : "vs"}
          value={value}
          onChange={(val) => onChange(val ?? "")}
          onMount={handleMount}
          loading={
            <div className="flex h-full items-center justify-center text-xs text-[var(--muted)]">
              {t("detail.files.editor_loading")}
            </div>
          }
          options={{
            readOnly,
            fontSize,
            fontFamily: "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace",
            wordWrap: wordWrap ? "on" : "off",
            minimap: { enabled: minimap },
            scrollBeyondLastLine: false,
            automaticLayout: true,
            tabSize: 2,
            renderLineHighlight: "all",
            smoothScrolling: true,
            padding: { top: 10, bottom: 10 },
          }}
        />
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border)] px-3 py-1.5 text-[11px] text-[var(--muted)]">
        <span className="truncate">{t("detail.files.editor_note")}</span>
        <div className="flex shrink-0 items-center gap-3 font-mono">
          <span>
            {t("detail.files.editor_cursor")
              .replace("{line}", String(cursor.line))
              .replace("{col}", String(cursor.col))}
          </span>
          <span>
            {lineCount} {t("detail.files.editor_lines")}
          </span>
          <span>{resolvedLang}</span>
        </div>
      </div>
    </div>
  );
}

export default CodeEditor;
