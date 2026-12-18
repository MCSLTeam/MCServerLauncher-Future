import { useEffect } from "react";
import { NavLink, Outlet, useNavigate } from "react-router-dom";
import {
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
  Sun,
  Wifi,
  WifiOff,
  Workflow,
} from "lucide-react";

import { LOCALE_LABELS, type TranslationKey } from "@mcslteam/mcsl-locales";
import { PROTOCOL_VERSION } from "@mcslteam/mcsl-protocol-ts";
import { Button } from "@mcslteam/mcsl-ui-kit";

import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

const NAV_ITEMS: Array<{ to: string; labelKey: TranslationKey; icon: typeof Home; end?: boolean }> =
  [
    { to: "/", labelKey: "nav.home", icon: Home, end: true },
    { to: "/instances", labelKey: "nav.instances", icon: Server },
    { to: "/create", labelKey: "nav.create", icon: PlusCircle },
    { to: "/daemons", labelKey: "nav.daemons", icon: Workflow },
    { to: "/downloads", labelKey: "nav.downloads", icon: Download },
    { to: "/extensions", labelKey: "nav.extensions", icon: Blocks },
  ];

const FOOTER_ITEMS: Array<{ to: string; labelKey: TranslationKey; icon: typeof Settings }> = [
  { to: "/settings", labelKey: "nav.settings", icon: Settings },
  { to: "/help", labelKey: "nav.help", icon: HelpCircle },
];

export function AppShell() {
  const navigate = useNavigate();
  const { locale, dark, sidebarCollapsed, toggleLocale, toggleDark, toggleSidebar, t } =
    useUiStore();
  const { connState, refreshInstances, disconnect } = useMfpStore();

  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    document.documentElement.setAttribute("data-theme", dark ? "dark" : "light");
  }, [dark]);

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  return (
    <div className="flex h-screen overflow-hidden bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100">
      <aside
        className={`flex shrink-0 flex-col border-r border-slate-200 bg-white transition-all dark:border-slate-800 dark:bg-slate-900 ${
          sidebarCollapsed ? "w-[68px]" : "w-[240px]"
        }`}
      >
        <div className="flex h-16 items-center gap-3 border-b border-slate-200 px-4 dark:border-slate-800">
          <img src="/logo.svg" alt="MCSL Future" className="h-8 w-8 shrink-0" />
          {!sidebarCollapsed && (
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
          {NAV_ITEMS.map(({ to, labelKey, icon: Icon, end }) => (
            <NavLink
              key={to}
              to={to}
              end={end}
              title={sidebarCollapsed ? t(labelKey) : undefined}
              className={({ isActive }) =>
                `flex w-full items-center gap-3 whitespace-nowrap rounded-lg px-3 py-2 text-sm font-medium transition-colors ${
                  sidebarCollapsed ? "justify-center px-0" : ""
                } ${
                  isActive
                    ? "bg-[#3359FD] text-white"
                    : "text-slate-700 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
                }`
              }
            >
              <Icon className="h-4 w-4 shrink-0" />
              {!sidebarCollapsed && <span className="truncate">{t(labelKey)}</span>}
            </NavLink>
          ))}
        </nav>

        <div className="space-y-1 border-t border-slate-200 p-2 dark:border-slate-800">
          {FOOTER_ITEMS.map(({ to, labelKey, icon: Icon }) => (
            <NavLink
              key={to}
              to={to}
              title={sidebarCollapsed ? t(labelKey) : undefined}
              className={({ isActive }) =>
                `flex w-full items-center gap-3 whitespace-nowrap rounded-lg px-3 py-2 text-sm font-medium transition-colors ${
                  sidebarCollapsed ? "justify-center px-0" : ""
                } ${
                  isActive
                    ? "bg-[#3359FD] text-white"
                    : "text-slate-700 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
                }`
              }
            >
              <Icon className="h-4 w-4 shrink-0" />
              {!sidebarCollapsed && <span className="truncate">{t(labelKey)}</span>}
            </NavLink>
          ))}

          <div
            className={`flex items-center gap-1 pt-1 ${
              sidebarCollapsed ? "justify-center" : "justify-between"
            }`}
          >
            <Button
              variant="ghost"
              size="sm"
              isIconOnly
              onClick={toggleSidebar}
              title={sidebarCollapsed ? t("nav.expand") : t("nav.collapse")}
            >
              {sidebarCollapsed ? (
                <PanelLeftOpen className="h-4 w-4" />
              ) : (
                <PanelLeftClose className="h-4 w-4" />
              )}
            </Button>
            {!sidebarCollapsed && (
              <div className="flex shrink-0 items-center gap-1">
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={toggleLocale}
                  className="px-2.5 text-xs"
                >
                  <Languages className="h-3.5 w-3.5 shrink-0" />
                  <span>{LOCALE_LABELS[locale]}</span>
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  isIconOnly
                  onClick={toggleDark}
                  title={t("settings.theme")}
                >
                  {dark ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
                </Button>
              </div>
            )}
          </div>
        </div>
      </aside>

      <main className="flex-1 overflow-y-auto p-6 lg:p-8">
        <div className="mx-auto max-w-6xl space-y-6">
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white px-5 py-3 dark:border-slate-800 dark:bg-slate-900">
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
                    {connState === "connecting"
                      ? t("status.connecting")
                      : connState === "reconnecting"
                        ? t("status.reconnecting")
                        : t("status.disconnected")}
                  </span>
                </>
              )}
            </div>
            <div className="flex items-center gap-2">
              {connState === "connected" ? (
                <>
                  <Button size="sm" onClick={() => void refreshInstances()}>
                    <RefreshCw className="h-3.5 w-3.5" />
                    {t("action.refresh")}
                  </Button>
                  <Button size="sm" onClick={disconnect}>
                    {t("action.disconnect")}
                  </Button>
                </>
              ) : (
                <Button size="sm" variant="primary" onClick={() => navigate("/daemons")}>
                  {t("action.connect")}
                </Button>
              )}
            </div>
          </div>

          <Outlet />
        </div>
      </main>
    </div>
  );
}
