import { Outlet, useLocation, useNavigate } from "react-router-dom";
import { AnimatePresence, motion } from "framer-motion";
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
import { Button, Card } from "@mcslteam/mcsl-ui-kit";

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
  const location = useLocation();
  const { locale, dark, sidebarCollapsed, toggleLocale, toggleDark, toggleSidebar, t } =
    useUiStore();
  const { connState, refreshInstances, disconnect } = useMfpStore();

  function isPathActive(to: string, end?: boolean) {
    if (end) return location.pathname === to;
    return location.pathname === to || location.pathname.startsWith(`${to}/`);
  }

  return (
    <div className="flex h-screen overflow-hidden bg-[var(--background)] text-[var(--foreground)]">
      <motion.aside
        initial={false}
        animate={{ width: sidebarCollapsed ? 68 : 240 }}
        transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
        className="flex shrink-0 flex-col overflow-hidden border-r border-[var(--border)] bg-[var(--surface)]"
      >
        <div className="flex h-16 items-center gap-3 border-b border-[var(--border)] px-4">
          <img src="/logo.svg" alt="MCSL Future" className="h-8 w-8 shrink-0" />
          {!sidebarCollapsed && (
            <div className="min-w-0">
              <div className="truncate text-sm font-bold leading-tight">
                {t("app.name")} <span className="text-[var(--brand-text)]">{t("app.brand")}</span>
              </div>
              <div className="truncate text-[11px] text-[var(--muted)]">
                MFP v{PROTOCOL_VERSION}
              </div>
            </div>
          )}
        </div>

        <nav className="flex flex-1 flex-col gap-1 p-2">
          {NAV_ITEMS.map(({ to, labelKey, icon: Icon, end }) => {
            const active = isPathActive(to, end);
            return (
              <Button
                key={to}
                variant={active ? "primary" : "ghost"}
                isIconOnly={sidebarCollapsed}
                title={sidebarCollapsed ? t(labelKey) : undefined}
                onClick={() => navigate(to)}
                className={sidebarCollapsed ? "w-full" : "w-full justify-start"}
              >
                <Icon className="h-4 w-4 shrink-0" />
                {!sidebarCollapsed && <span className="truncate">{t(labelKey)}</span>}
              </Button>
            );
          })}
        </nav>

        <div className="flex flex-col gap-1 border-t border-[var(--border)] p-2">
          {FOOTER_ITEMS.map(({ to, labelKey, icon: Icon }) => {
            const active = isPathActive(to);
            return (
              <Button
                key={to}
                variant={active ? "primary" : "ghost"}
                isIconOnly={sidebarCollapsed}
                title={sidebarCollapsed ? t(labelKey) : undefined}
                onClick={() => navigate(to)}
                className={sidebarCollapsed ? "w-full" : "w-full justify-start"}
              >
                <Icon className="h-4 w-4 shrink-0" />
                {!sidebarCollapsed && <span className="truncate">{t(labelKey)}</span>}
              </Button>
            );
          })}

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
                <Button variant="ghost" size="sm" onClick={toggleLocale}>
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
      </motion.aside>

      <main className="flex-1 overflow-y-auto p-6 lg:p-8">
        <div className="mx-auto max-w-6xl space-y-6">
          <Card className="flex-row flex-wrap items-center justify-between gap-3 px-5 py-3">
            <div className="flex items-center gap-2 text-sm font-medium">
              {connState === "connected" ? (
                <>
                  <span className="h-2.5 w-2.5 rounded-full bg-[#22E8B5]" />
                  <Wifi className="h-4 w-4 text-[var(--brand-text)]" />
                  <span>{t("status.connected")}</span>
                </>
              ) : (
                <>
                  <span className="h-2.5 w-2.5 rounded-full bg-neutral-400" />
                  <WifiOff className="h-4 w-4 text-[var(--muted)]" />
                  <span className="text-[var(--muted)]">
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
          </Card>

          <AnimatePresence mode="wait">
            <motion.div
              key={location.pathname}
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
            >
              <Outlet />
            </motion.div>
          </AnimatePresence>
        </div>
      </main>
    </div>
  );
}
