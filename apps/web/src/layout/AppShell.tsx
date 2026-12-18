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
  Server,
  Settings,
  Sun,
  Workflow,
} from "lucide-react";

import { LOCALE_LABELS, type TranslationKey } from "@mcslteam/mcsl-locales";
import { PROTOCOL_VERSION } from "@mcslteam/mcsl-protocol-ts";
import { Button } from "@mcslteam/mcsl-ui-kit";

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

const ROUTE_TITLES: Record<string, TranslationKey> = {
  "/": "home.title",
  "/instances": "instances.title",
  "/create": "create.title",
  "/daemons": "daemons.title",
  "/downloads": "downloads.title",
  "/extensions": "extensions.title",
  "/settings": "settings.title",
  "/help": "help.title",
};

const WINUI_EASE = [0.1, 0.9, 0.2, 1] as const;

export function AppShell() {
  const navigate = useNavigate();
  const location = useLocation();
  const { locale, dark, sidebarCollapsed, toggleLocale, toggleDark, toggleSidebar, t } =
    useUiStore();

  function isPathActive(to: string, end?: boolean) {
    if (end) return location.pathname === to;
    return location.pathname === to || location.pathname.startsWith(`${to}/`);
  }

  const staticTitleKey = ROUTE_TITLES[location.pathname];

  return (
    <div className="flex h-screen overflow-hidden bg-[var(--background)] text-[var(--foreground)]">
      <motion.aside
        initial={false}
        animate={{ width: sidebarCollapsed ? 56 : 240 }}
        transition={{ duration: 0.2, ease: WINUI_EASE }}
        className="flex shrink-0 flex-col overflow-hidden border-r border-[var(--border)] bg-[var(--surface)]"
      >
        {/* Top WinUI-style toggle + brand header */}
        <div
          className={`flex shrink-0 items-center border-b border-[var(--border)] ${
            sidebarCollapsed ? "flex-col gap-2 py-2.5 px-1.5" : "h-16 justify-between gap-2 px-3"
          }`}
        >
          {!sidebarCollapsed ? (
            <>
              <div className="flex min-w-0 items-center gap-2.5">
                <img src="/logo.svg" alt="MCSL Future" className="h-8 w-8 shrink-0" />
                <div className="min-w-0">
                  <div className="truncate text-sm font-bold leading-tight">
                    {t("app.name")} <span className="text-[var(--brand-text)]">{t("app.brand")}</span>
                  </div>
                  <div className="truncate text-[11px] text-[var(--muted)]">
                    MFP v{PROTOCOL_VERSION}
                  </div>
                </div>
              </div>
              <Button
                variant="ghost"
                size="sm"
                isIconOnly
                onClick={toggleSidebar}
                title={t("nav.collapse")}
              >
                <PanelLeftClose className="h-4 w-4" />
              </Button>
            </>
          ) : (
            <>
              <Button
                variant="ghost"
                size="sm"
                isIconOnly
                onClick={toggleSidebar}
                title={t("nav.expand")}
              >
                <PanelLeftOpen className="h-4 w-4" />
              </Button>
              <img src="/logo.svg" alt="MCSL Future" className="h-7 w-7 shrink-0" />
            </>
          )}
        </div>

        <nav className={`flex flex-1 flex-col gap-1 ${sidebarCollapsed ? "px-1.5 py-2" : "p-2"}`}>
          {NAV_ITEMS.map(({ to, labelKey, icon: Icon, end }) => {
            const active = isPathActive(to, end);
            return (
              <Button
                key={to}
                variant={active ? "primary" : "ghost"}
                isIconOnly={sidebarCollapsed}
                title={sidebarCollapsed ? t(labelKey) : undefined}
                onClick={() => navigate(to)}
                className={sidebarCollapsed ? "mx-auto" : "w-full justify-start"}
              >
                <Icon className="h-4 w-4 shrink-0" />
                {!sidebarCollapsed && <span className="truncate">{t(labelKey)}</span>}
              </Button>
            );
          })}
        </nav>

        <div
          className={`flex flex-col gap-1 border-t border-[var(--border)] ${
            sidebarCollapsed ? "px-1.5 py-2" : "p-2"
          }`}
        >
          {FOOTER_ITEMS.map(({ to, labelKey, icon: Icon }) => {
            const active = isPathActive(to);
            return (
              <Button
                key={to}
                variant={active ? "primary" : "ghost"}
                isIconOnly={sidebarCollapsed}
                title={sidebarCollapsed ? t(labelKey) : undefined}
                onClick={() => navigate(to)}
                className={sidebarCollapsed ? "mx-auto" : "w-full justify-start"}
              >
                <Icon className="h-4 w-4 shrink-0" />
                {!sidebarCollapsed && <span className="truncate">{t(labelKey)}</span>}
              </Button>
            );
          })}

          <div
            className={`flex items-center gap-1 pt-1 ${
              sidebarCollapsed ? "justify-center" : "justify-end"
            }`}
          >
            {!sidebarCollapsed && (
              <Button variant="ghost" size="sm" onClick={toggleLocale}>
                <Languages className="h-3.5 w-3.5 shrink-0" />
                <span>{LOCALE_LABELS[locale]}</span>
              </Button>
            )}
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
        </div>
      </motion.aside>

      <main className="flex-1 overflow-y-auto p-6 lg:p-8">
        <div className="mx-auto max-w-6xl space-y-5">
          {staticTitleKey && (
            <h1 className="truncate text-2xl font-bold tracking-tight">{t(staticTitleKey)}</h1>
          )}

          <AnimatePresence mode="wait">
            <motion.div
              key={location.pathname}
              initial={{ opacity: 0, y: 18 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, transition: { duration: 0.08 } }}
              transition={{ duration: 0.26, ease: WINUI_EASE }}
            >
              <Outlet />
            </motion.div>
          </AnimatePresence>
        </div>
      </main>
    </div>
  );
}
