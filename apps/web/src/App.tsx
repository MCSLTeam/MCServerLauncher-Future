import { useEffect, useMemo, useRef, useState } from "react";
import {
  Activity,
  Blocks,
  Download,
  HelpCircle,
  Home,
  Languages,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  PlusCircle,
  RefreshCw,
  Server,
  Settings,
  Square,
  Sun,
  Trash2,
  Wifi,
  WifiOff,
  Workflow,
} from "lucide-react";

import {
  detectBrowserLocale,
  LOCALE_LABELS,
  SUPPORTED_LOCALES,
  translate,
  type Locale,
  type TranslationKey,
} from "@mcslteam/mcsl-locales";
import { MfpClient, PROTOCOL_VERSION } from "@mcslteam/mcsl-protocol-ts";

type PageId =
  | "home"
  | "instances"
  | "create"
  | "daemons"
  | "downloads"
  | "extensions"
  | "settings"
  | "help";

interface InstanceSummary {
  id: string;
  name: string;
  desired_state: string;
  observed_state: string;
  health_state: string;
  version: number;
}

const NAV_ITEMS: Array<{ id: PageId; labelKey: TranslationKey; icon: typeof Home }> = [
  { id: "home", labelKey: "nav.home", icon: Home },
  { id: "instances", labelKey: "nav.instances", icon: Server },
  { id: "create", labelKey: "nav.create", icon: PlusCircle },
  { id: "daemons", labelKey: "nav.daemons", icon: Workflow },
  { id: "downloads", labelKey: "nav.downloads", icon: Download },
  { id: "extensions", labelKey: "nav.extensions", icon: Blocks },
];

const FOOTER_NAV_ITEMS: Array<{ id: PageId; labelKey: TranslationKey; icon: typeof Settings }> = [
  { id: "settings", labelKey: "nav.settings", icon: Settings },
  { id: "help", labelKey: "nav.help", icon: HelpCircle },
];

export function App() {
  const [locale, setLocale] = useState<Locale>(() => {
    const saved = localStorage.getItem("mcsl.locale");
    if (saved === "zh-CN" || saved === "en-US") return saved;
    return detectBrowserLocale();
  });
  const [dark, setDark] = useState<boolean>(() => {
    const saved = localStorage.getItem("mcsl.theme");
    if (saved === "dark") return true;
    if (saved === "light") return false;
    return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
  });
  const [collapsed, setCollapsed] = useState(false);
  const [page, setPage] = useState<PageId>("home");

  const [endpoint, setEndpoint] = useState("ws://127.0.0.1:11452/api/v2");
  const [token, setToken] = useState("");
  const [connState, setConnState] = useState<"disconnected" | "connecting" | "connected">(
    "disconnected",
  );
  const [connError, setConnError] = useState<string | null>(null);
  const [instances, setInstances] = useState<InstanceSummary[]>([]);
  const [newName, setNewName] = useState("");
  const clientRef = useRef<MfpClient | null>(null);

  const t = useMemo(() => (key: TranslationKey) => translate(locale, key), [locale]);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    localStorage.setItem("mcsl.theme", dark ? "dark" : "light");
  }, [dark]);

  useEffect(() => {
    document.documentElement.lang = locale;
    localStorage.setItem("mcsl.locale", locale);
  }, [locale]);

  useEffect(() => {
    return () => {
      clientRef.current?.close();
    };
  }, []);

  async function refreshInstances(client = clientRef.current) {
    if (!client) return;
    const res = await client.request<{ instances: InstanceSummary[] }>(
      "mcsl.instance.catalog.get",
      {},
    );
    setInstances(res.instances ?? []);
  }

  async function handleConnect() {
    setConnError(null);
    setConnState("connecting");
    try {
      clientRef.current?.close();
      const url = token.trim()
        ? `${endpoint}${endpoint.includes("?") ? "&" : "?"}token=${encodeURIComponent(token.trim())}`
        : endpoint;
      const client = new MfpClient({ url });
      await client.connect();
      clientRef.current = client;
      setConnState("connected");
      await refreshInstances(client);
    } catch (err) {
      setConnState("disconnected");
      setConnError(err instanceof Error ? err.message : String(err));
    }
  }

  function handleDisconnect() {
    clientRef.current?.close();
    clientRef.current = null;
    setConnState("disconnected");
    setInstances([]);
  }

  async function handleCreateInstance(e: React.FormEvent) {
    e.preventDefault();
    const client = clientRef.current;
    if (!client || !newName.trim()) return;
    await client.request("mcsl.instance.create", { name: newName.trim() });
    setNewName("");
    await refreshInstances(client);
    setPage("instances");
  }

  async function handleRemoveInstance(id: string) {
    const client = clientRef.current;
    if (!client) return;
    await client.request("mcsl.instance.remove", { instance_id: id });
    await refreshInstances(client);
  }

  async function handleHaltInstance(id: string) {
    const client = clientRef.current;
    if (!client) return;
    await client.request("mcsl.instance.halt", { instance_id: id });
    await refreshInstances(client);
  }

  const runningCount = instances.filter((i) => i.observed_state === "running").length;

  return (
    <div className="flex h-screen overflow-hidden bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100">
      {/* Solid collapsible left sidebar (no Mica / frosted glass) */}
      <aside
        className={`flex shrink-0 flex-col border-r border-slate-200 bg-white transition-all dark:border-slate-800 dark:bg-slate-900 ${
          collapsed ? "w-[68px]" : "w-[240px]"
        }`}
      >
        <div className="flex h-16 items-center gap-3 border-b border-slate-200 px-4 dark:border-slate-800">
          <img src="/logo.svg" alt="MCSL Future" className="h-8 w-8 shrink-0" />
          {!collapsed && (
            <div className="min-w-0">
              <div className="truncate text-sm font-bold leading-tight">
                {t("app.name")} <span className="text-[#3359FD]">{t("app.brand")}</span>
              </div>
              <div className="truncate text-[11px] text-slate-500 dark:text-slate-400">
                MFP v{PROTOCOL_VERSION}
              </div>
            </div>
          )}
        </div>

        <nav className="flex-1 space-y-1 p-2">
          {NAV_ITEMS.map(({ id, labelKey, icon: Icon }) => {
            const active = page === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => setPage(id)}
                className={`flex w-full items-center gap-3 rounded-lg px-3 py-2 text-sm font-medium transition-colors ${
                  active
                    ? "bg-[#3359FD] text-white"
                    : "text-slate-700 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
                }`}
                title={collapsed ? t(labelKey) : undefined}
              >
                <Icon className="h-4 w-4 shrink-0" />
                {!collapsed && <span className="truncate">{t(labelKey)}</span>}
              </button>
            );
          })}
        </nav>

        <div className="space-y-1 border-t border-slate-200 p-2 dark:border-slate-800">
          {FOOTER_NAV_ITEMS.map(({ id, labelKey, icon: Icon }) => {
            const active = page === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => setPage(id)}
                className={`flex w-full items-center gap-3 rounded-lg px-3 py-2 text-sm font-medium transition-colors ${
                  active
                    ? "bg-[#3359FD] text-white"
                    : "text-slate-700 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
                }`}
                title={collapsed ? t(labelKey) : undefined}
              >
                <Icon className="h-4 w-4 shrink-0" />
                {!collapsed && <span className="truncate">{t(labelKey)}</span>}
              </button>
            );
          })}

          <div className="flex items-center justify-between gap-1 pt-1">
            <button
              type="button"
              onClick={() => setCollapsed((c) => !c)}
              className="flex h-9 w-9 items-center justify-center rounded-lg text-slate-600 hover:bg-slate-100 dark:text-slate-400 dark:hover:bg-slate-800"
              title={collapsed ? t("nav.expand") : t("nav.collapse")}
            >
              {collapsed ? (
                <PanelLeftOpen className="h-4 w-4" />
              ) : (
                <PanelLeftClose className="h-4 w-4" />
              )}
            </button>
            {!collapsed && (
              <div className="flex items-center gap-1">
                <button
                  type="button"
                  onClick={() => setLocale((l) => (l === "zh-CN" ? "en-US" : "zh-CN"))}
                  className="flex h-9 items-center gap-1 rounded-lg px-2 text-xs font-medium text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
                >
                  <Languages className="h-3.5 w-3.5" />
                  <span>{LOCALE_LABELS[locale]}</span>
                </button>
                <button
                  type="button"
                  onClick={() => setDark((d) => !d)}
                  className="flex h-9 w-9 items-center justify-center rounded-lg text-slate-600 hover:bg-slate-100 dark:text-slate-400 dark:hover:bg-slate-800"
                  title={t("settings.theme")}
                >
                  {dark ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
                </button>
              </div>
            )}
          </div>
        </div>
      </aside>

      {/* Main content area */}
      <main className="flex-1 overflow-y-auto p-8">
        <div className="mx-auto max-w-5xl space-y-6">
          {/* Status bar */}
          <div className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-slate-200 bg-white px-5 py-3 dark:border-slate-800 dark:bg-slate-900">
            <div className="flex items-center gap-2 text-sm font-medium">
              {connState === "connected" ? (
                <>
                  <span className="h-2.5 w-2.5 rounded-full bg-[#22E8B5]" />
                  <Wifi className="h-4 w-4 text-[#22E8B5]" />
                  <span>{t("status.connected")}</span>
                </>
              ) : (
                <>
                  <span className="h-2.5 w-2.5 rounded-full bg-slate-400" />
                  <WifiOff className="h-4 w-4 text-slate-400" />
                  <span className="text-slate-500 dark:text-slate-400">
                    {connState === "connecting" ? t("status.connecting") : t("status.disconnected")}
                  </span>
                </>
              )}
            </div>
            <div className="flex items-center gap-2">
              {connState === "connected" && (
                <button
                  type="button"
                  onClick={() => void refreshInstances()}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 px-3 py-1.5 text-xs font-medium hover:bg-slate-100 dark:border-slate-700 dark:hover:bg-slate-800"
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                  {t("action.refresh")}
                </button>
              )}
              {connState === "connected" ? (
                <button
                  type="button"
                  onClick={handleDisconnect}
                  className="rounded-lg border border-slate-200 px-3 py-1.5 text-xs font-medium hover:bg-slate-100 dark:border-slate-700 dark:hover:bg-slate-800"
                >
                  {t("action.disconnect")}
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => setPage("daemons")}
                  className="rounded-lg bg-[#3359FD] px-3 py-1.5 text-xs font-medium text-white hover:bg-[#2748d8]"
                >
                  {t("action.connect")}
                </button>
              )}
            </div>
          </div>

          {page === "home" && (
            <section className="space-y-6">
              <div>
                <h1 className="text-2xl font-bold">{t("home.title")}</h1>
                <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
                  {t("home.subtitle")}
                </p>
              </div>
              <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <StatCard label={t("home.metric.nodes")} value={connState === "connected" ? "1" : "0"} accent="#3359FD" />
                <StatCard label={t("home.metric.instances")} value={String(instances.length)} accent="#3359FD" />
                <StatCard label={t("home.metric.running")} value={String(runningCount)} accent="#22E8B5" />
                <StatCard label={t("home.metric.protocol")} value={`v${PROTOCOL_VERSION}`} accent="#22E8B5" />
              </div>
              <div className="rounded-xl border border-slate-200 bg-white p-6 dark:border-slate-800 dark:bg-slate-900">
                <h2 className="text-sm font-semibold">{t("home.quick_actions")}</h2>
                <div className="mt-4 flex flex-wrap gap-3">
                  <button
                    type="button"
                    onClick={() => setPage("create")}
                    className="inline-flex items-center gap-2 rounded-lg bg-[#3359FD] px-4 py-2 text-sm font-medium text-white hover:bg-[#2748d8]"
                  >
                    <PlusCircle className="h-4 w-4" />
                    {t("nav.create")}
                  </button>
                  <button
                    type="button"
                    onClick={() => setPage("instances")}
                    className="inline-flex items-center gap-2 rounded-lg border border-slate-200 px-4 py-2 text-sm font-medium hover:bg-slate-100 dark:border-slate-700 dark:hover:bg-slate-800"
                  >
                    <Activity className="h-4 w-4" />
                    {t("nav.instances")}
                  </button>
                </div>
              </div>
            </section>
          )}

          {page === "instances" && (
            <section className="space-y-4">
              <div>
                <h1 className="text-2xl font-bold">{t("instances.title")}</h1>
                <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
                  {t("instances.subtitle")}
                </p>
              </div>
              <div className="overflow-hidden rounded-xl border border-slate-200 bg-white dark:border-slate-800 dark:bg-slate-900">
                {instances.length === 0 ? (
                  <div className="p-10 text-center text-sm text-slate-500 dark:text-slate-400">
                    {t("instances.empty")}
                  </div>
                ) : (
                  <table className="w-full text-left text-sm">
                    <thead className="border-b border-slate-200 bg-slate-50 text-xs uppercase text-slate-500 dark:border-slate-800 dark:bg-slate-900 dark:text-slate-400">
                      <tr>
                        <th className="px-4 py-3">{t("instances.name")}</th>
                        <th className="px-4 py-3">{t("instances.state")}</th>
                        <th className="px-4 py-3">{t("instances.health")}</th>
                        <th className="px-4 py-3 text-right">{t("instances.actions")}</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                      {instances.map((inst) => (
                        <tr key={inst.id}>
                          <td className="px-4 py-3 font-medium">{inst.name}</td>
                          <td className="px-4 py-3">
                            <span
                              className={`inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium ${
                                inst.observed_state === "running"
                                  ? "bg-[#22E8B5]/20 text-emerald-700 dark:text-[#22E8B5]"
                                  : "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300"
                              }`}
                            >
                              {inst.observed_state}
                            </span>
                          </td>
                          <td className="px-4 py-3 text-slate-500 dark:text-slate-400">
                            {inst.health_state}
                          </td>
                          <td className="px-4 py-3 text-right">
                            <div className="inline-flex items-center gap-2">
                              <button
                                type="button"
                                onClick={() => void handleHaltInstance(inst.id)}
                                className="rounded-md p-1.5 text-slate-500 hover:bg-slate-100 dark:hover:bg-slate-800"
                                title={t("action.halt")}
                              >
                                <Square className="h-4 w-4" />
                              </button>
                              <button
                                type="button"
                                onClick={() => void handleRemoveInstance(inst.id)}
                                className="rounded-md p-1.5 text-rose-500 hover:bg-rose-50 dark:hover:bg-rose-950/40"
                                title={t("action.remove")}
                              >
                                <Trash2 className="h-4 w-4" />
                              </button>
                            </div>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </div>
            </section>
          )}

          {page === "create" && (
            <section className="space-y-4">
              <div>
                <h1 className="text-2xl font-bold">{t("create.title")}</h1>
                <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
                  {t("create.subtitle")}
                </p>
              </div>
              <form
                onSubmit={(e) => void handleCreateInstance(e)}
                className="max-w-lg space-y-4 rounded-xl border border-slate-200 bg-white p-6 dark:border-slate-800 dark:bg-slate-900"
              >
                <div className="space-y-1.5">
                  <label className="text-sm font-medium">{t("create.name_label")}</label>
                  <input
                    value={newName}
                    onChange={(e) => setNewName(e.target.value)}
                    placeholder={t("create.name_placeholder")}
                    className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-[#3359FD] dark:border-slate-700 dark:bg-slate-950"
                  />
                </div>
                <button
                  type="submit"
                  disabled={connState !== "connected" || !newName.trim()}
                  className="rounded-lg bg-[#3359FD] px-4 py-2 text-sm font-medium text-white hover:bg-[#2748d8] disabled:opacity-50"
                >
                  {t("create.submit")}
                </button>
              </form>
            </section>
          )}

          {page === "daemons" && (
            <section className="space-y-4">
              <div>
                <h1 className="text-2xl font-bold">{t("daemons.title")}</h1>
                <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
                  {t("daemons.subtitle")}
                </p>
              </div>
              <div className="max-w-xl space-y-4 rounded-xl border border-slate-200 bg-white p-6 dark:border-slate-800 dark:bg-slate-900">
                <div className="space-y-1.5">
                  <label className="text-sm font-medium">{t("daemons.endpoint")}</label>
                  <input
                    value={endpoint}
                    onChange={(e) => setEndpoint(e.target.value)}
                    className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-[#3359FD] dark:border-slate-700 dark:bg-slate-950"
                  />
                </div>
                <div className="space-y-1.5">
                  <label className="text-sm font-medium">{t("daemons.token")}</label>
                  <input
                    type="password"
                    value={token}
                    onChange={(e) => setToken(e.target.value)}
                    className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-[#3359FD] dark:border-slate-700 dark:bg-slate-950"
                  />
                </div>
                {connError && <p className="text-xs text-rose-500">{connError}</p>}
                <button
                  type="button"
                  onClick={() => void handleConnect()}
                  className="rounded-lg bg-[#3359FD] px-4 py-2 text-sm font-medium text-white hover:bg-[#2748d8]"
                >
                  {t("action.connect")}
                </button>
              </div>
            </section>
          )}

          {page === "downloads" && (
            <EmptySection
              title={t("downloads.title")}
              subtitle={t("downloads.subtitle")}
              empty={t("downloads.empty")}
            />
          )}

          {page === "extensions" && (
            <EmptySection
              title={t("extensions.title")}
              subtitle={t("extensions.subtitle")}
              empty={t("extensions.empty")}
            />
          )}

          {page === "settings" && (
            <section className="space-y-4">
              <div>
                <h1 className="text-2xl font-bold">{t("settings.title")}</h1>
                <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
                  {t("settings.subtitle")}
                </p>
              </div>
              <div className="max-w-xl space-y-5 rounded-xl border border-slate-200 bg-white p-6 dark:border-slate-800 dark:bg-slate-900">
                <div className="flex items-center justify-between">
                  <span className="text-sm font-medium">{t("settings.language")}</span>
                  <div className="flex gap-2">
                    {SUPPORTED_LOCALES.map((loc) => (
                      <button
                        key={loc}
                        type="button"
                        onClick={() => setLocale(loc)}
                        className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
                          locale === loc
                            ? "bg-[#3359FD] text-white"
                            : "border border-slate-200 dark:border-slate-700"
                        }`}
                      >
                        {LOCALE_LABELS[loc]}
                      </button>
                    ))}
                  </div>
                </div>
                <div className="flex items-center justify-between">
                  <span className="text-sm font-medium">{t("settings.theme")}</span>
                  <div className="flex gap-2">
                    <button
                      type="button"
                      onClick={() => setDark(false)}
                      className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
                        !dark
                          ? "bg-[#3359FD] text-white"
                          : "border border-slate-200 dark:border-slate-700"
                      }`}
                    >
                      {t("settings.theme.light")}
                    </button>
                    <button
                      type="button"
                      onClick={() => setDark(true)}
                      className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
                        dark
                          ? "bg-[#3359FD] text-white"
                          : "border border-slate-200 dark:border-slate-700"
                      }`}
                    >
                      {t("settings.theme.dark")}
                    </button>
                  </div>
                </div>
              </div>
            </section>
          )}

          {page === "help" && (
            <section className="space-y-4">
              <div>
                <h1 className="text-2xl font-bold">{t("help.title")}</h1>
                <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
                  {t("help.subtitle")}
                </p>
              </div>
              <div className="space-y-2 rounded-xl border border-slate-200 bg-white p-6 text-sm dark:border-slate-800 dark:bg-slate-900">
                <p className="font-semibold">
                  {t("app.name")} <span className="text-[#3359FD]">{t("app.brand")}</span>
                </p>
                <p className="text-slate-500 dark:text-slate-400">{t("help.license")}</p>
              </div>
            </section>
          )}
        </div>
      </main>
    </div>
  );
}

function StatCard({ label, value, accent }: { label: string; value: string; accent: string }) {
  return (
    <div className="rounded-xl border border-slate-200 bg-white p-5 dark:border-slate-800 dark:bg-slate-900">
      <div className="text-xs font-medium text-slate-500 dark:text-slate-400">{label}</div>
      <div className="mt-2 flex items-center justify-between">
        <span className="text-2xl font-bold">{value}</span>
        <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: accent }} />
      </div>
    </div>
  );
}

function EmptySection({
  title,
  subtitle,
  empty,
}: {
  title: string;
  subtitle: string;
  empty: string;
}) {
  return (
    <section className="space-y-4">
      <div>
        <h1 className="text-2xl font-bold">{title}</h1>
        <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">{subtitle}</p>
      </div>
      <div className="rounded-xl border border-slate-200 bg-white p-10 text-center text-sm text-slate-500 dark:border-slate-800 dark:bg-slate-900 dark:text-slate-400">
        {empty}
      </div>
    </section>
  );
}
