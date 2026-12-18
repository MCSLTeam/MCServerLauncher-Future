import { useEffect, useRef, useState } from "react";
import { Outlet, useLocation, useNavigate } from "react-router-dom";
import { AnimatePresence, motion } from "framer-motion";
import {
  Blocks,
  Download,
  HelpCircle,
  Home,
  Languages,
  Menu,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  PlusCircle,
  Server,
  Settings,
  Sun,
  Workflow,
  X,
} from "lucide-react";

import { LOCALE_LABELS, type TranslationKey } from "@mcslteam/mcsl-locales";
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

const MOBILE_PRIMARY_ITEMS: Array<{
  to: string;
  labelKey: TranslationKey;
  icon: typeof Home;
  end?: boolean;
}> = [
  { to: "/", labelKey: "nav.home", icon: Home, end: true },
  { to: "/instances", labelKey: "nav.instances", icon: Server },
  { to: "/daemons", labelKey: "nav.daemons", icon: Workflow },
];

const MOBILE_MORE_ITEMS: Array<{
  to: string;
  labelKey: TranslationKey;
  icon: typeof Home;
}> = [
  { to: "/create", labelKey: "nav.create", icon: PlusCircle },
  { to: "/downloads", labelKey: "nav.downloads", icon: Download },
  { to: "/extensions", labelKey: "nav.extensions", icon: Blocks },
  ...FOOTER_ITEMS,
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
  const [mobileOpen, setMobileOpen] = useState(false);
  const [mobileNavExpanded, setMobileNavExpanded] = useState(true);
  const mainRef = useRef<HTMLElement>(null);

  const isDetailPage = location.pathname.startsWith("/instances/");

  useEffect(() => {
    setMobileNavExpanded(true);
    if (mainRef.current) {
      mainRef.current.scrollTop = 0;
    }
  }, [location.pathname]);

  function handleMainScroll() {
    const el = mainRef.current;
    if (!el) return;
    const atTop = el.scrollTop <= 16;
    setMobileNavExpanded(atTop);
    if (!atTop) setMobileOpen(false);
  }

  function isPathActive(to: string, end?: boolean) {
    if (end) return location.pathname === to;
    return location.pathname === to || location.pathname.startsWith(`${to}/`);
  }

  function handleNavigate(to: string) {
    navigate(to);
    setMobileOpen(false);
  }

  const staticTitleKey = ROUTE_TITLES[location.pathname];

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-[var(--background)] text-[var(--foreground)] md:flex-row">
      {/* Mobile top bar */}
      <header className="flex h-14 shrink-0 items-center justify-between border-b border-[var(--border)] bg-[var(--surface)] px-3 md:hidden">
        <div className="flex items-center gap-2">
          <img src="/logo.svg" alt="MCSL" className="h-7 w-7 shrink-0" />
          <span className="text-sm font-bold tracking-tight">MCSL</span>
        </div>
        <div className="flex items-center gap-1">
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
      </header>

      {/* Mobile backdrop when upward "More" menu is open */}
      <AnimatePresence>
        {mobileOpen && (
          <motion.div
            key="mobile-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.18 }}
            onClick={() => setMobileOpen(false)}
            className="fixed inset-0 z-20 bg-black/20 md:hidden"
          />
        )}
      </AnimatePresence>

      {/* Desktop collapsible sidebar */}
      <motion.aside
        initial={false}
        animate={{ width: sidebarCollapsed ? 56 : 240 }}
        transition={{ duration: 0.24, ease: WINUI_EASE }}
        className="hidden shrink-0 flex-col overflow-hidden border-r border-[var(--border)] bg-[var(--surface)] md:flex"
      >
        <div
          className={`flex shrink-0 items-center border-b border-[var(--border)] transition-all duration-200 ${
            sidebarCollapsed ? "flex-col gap-2 px-1.5 py-2.5" : "h-14 justify-between gap-2 px-3"
          }`}
        >
          {!sidebarCollapsed ? (
            <>
              <div className="flex min-w-0 items-center gap-2.5">
                <img src="/logo.svg" alt="MCSL" className="h-7 w-7 shrink-0" />
                <motion.span
                  initial={{ opacity: 0, x: -6 }}
                  animate={{ opacity: 1, x: 0 }}
                  transition={{ duration: 0.2, ease: WINUI_EASE }}
                  className="truncate text-base font-bold tracking-tight"
                >
                  MCSL
                </motion.span>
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
              <img src="/logo.svg" alt="MCSL" className="h-7 w-7 shrink-0" />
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
                onClick={() => handleNavigate(to)}
                className={`overflow-hidden ${sidebarCollapsed ? "mx-auto" : "w-full justify-start"}`}
              >
                <Icon className="h-4 w-4 shrink-0" />
                <motion.span
                  initial={false}
                  animate={{
                    opacity: sidebarCollapsed ? 0 : 1,
                    width: sidebarCollapsed ? 0 : "auto",
                  }}
                  transition={{ duration: 0.2, ease: WINUI_EASE }}
                  className={`truncate whitespace-nowrap ${sidebarCollapsed ? "hidden" : ""}`}
                >
                  {t(labelKey)}
                </motion.span>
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
                onClick={() => handleNavigate(to)}
                className={`overflow-hidden ${sidebarCollapsed ? "mx-auto" : "w-full justify-start"}`}
              >
                <Icon className="h-4 w-4 shrink-0" />
                <motion.span
                  initial={false}
                  animate={{
                    opacity: sidebarCollapsed ? 0 : 1,
                    width: sidebarCollapsed ? 0 : "auto",
                  }}
                  transition={{ duration: 0.2, ease: WINUI_EASE }}
                  className={`truncate whitespace-nowrap ${sidebarCollapsed ? "hidden" : ""}`}
                >
                  {t(labelKey)}
                </motion.span>
              </Button>
            );
          })}
        </div>
      </motion.aside>

      <main
        ref={mainRef}
        onScroll={handleMainScroll}
        className={`flex-1 overflow-y-auto p-4 md:p-6 lg:p-8 ${isDetailPage ? "" : "pb-24 md:pb-6 lg:pb-8"}`}
      >
        <div className="mx-auto max-w-6xl space-y-5">
          {staticTitleKey && (
            <h1 className="truncate text-2xl font-bold tracking-tight">{t(staticTitleKey)}</h1>
          )}

          <motion.div
            key={location.pathname}
            initial={{ opacity: 0, y: 24 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.42, ease: WINUI_EASE }}
          >
            <Outlet />
          </motion.div>
        </div>
      </main>

      {/* Mobile MD Expressive-style floating pill navigation (collapses left on scroll) */}
      {!isDetailPage && (
        <div className="pointer-events-none fixed inset-x-4 bottom-4 z-30 flex flex-col items-end gap-2 md:hidden">
          <AnimatePresence>
            {mobileOpen && (
              <motion.div
                key="mobile-more-menu"
                initial={{ opacity: 0, y: 12, scale: 0.94 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={{ opacity: 0, y: 10, scale: 0.95 }}
                transition={{ duration: 0.24, ease: WINUI_EASE }}
                style={{ transformOrigin: "bottom right" }}
                className="pointer-events-auto flex w-48 flex-col gap-1 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/70 p-2 shadow-xl backdrop-blur-md"
              >
                {MOBILE_MORE_ITEMS.map(({ to, labelKey, icon: Icon }) => (
                  <Button
                    key={to}
                    size="sm"
                    variant={isPathActive(to) ? "primary" : "ghost"}
                    onClick={() => handleNavigate(to)}
                    className="w-full justify-start rounded-xl"
                  >
                    <Icon className="h-4 w-4 shrink-0" />
                    <span className="truncate">{t(labelKey)}</span>
                  </Button>
                ))}
              </motion.div>
            )}
          </AnimatePresence>

          <div className="flex w-full justify-start">
            <motion.nav
              layout
              initial={false}
              transition={{ duration: 0.34, ease: WINUI_EASE }}
              className={`pointer-events-auto flex items-center gap-1 rounded-full border border-[var(--border)] bg-[var(--surface)]/70 p-1.5 shadow-xl backdrop-blur-md ${
                mobileNavExpanded ? "w-full justify-between" : "w-auto"
              }`}
            >
              {mobileNavExpanded ? (
                <>
                  {MOBILE_PRIMARY_ITEMS.map(({ to, labelKey, icon: Icon, end }) => {
                    const active = isPathActive(to, end);
                    return (
                      <div key={to} className="relative flex flex-1">
                        {active && (
                          <motion.span
                            layoutId="mobile-nav-active-pill"
                            transition={{ duration: 0.3, ease: WINUI_EASE }}
                            className="pointer-events-none absolute inset-0 rounded-full bg-[#22E8B5]/45 ring-1 ring-[#22E8B5]/40 backdrop-blur-md dark:bg-[#22E8B5]/30"
                          />
                        )}
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => handleNavigate(to)}
                          className={`relative z-10 flex-1 rounded-full ${
                            active
                              ? "font-semibold text-[#052e23] hover:bg-transparent dark:text-[#d1fae5]"
                              : ""
                          }`}
                        >
                          <Icon className="h-4 w-4 shrink-0" />
                          <span className="truncate text-xs">{t(labelKey)}</span>
                        </Button>
                      </div>
                    );
                  })}
                  <Button
                    size="sm"
                    variant="ghost"
                    isIconOnly
                    onClick={() => setMobileOpen((v) => !v)}
                    title={t("nav.expand")}
                    className={`rounded-full ${
                      mobileOpen
                        ? "bg-[#22E8B5]/45 text-[#052e23] ring-1 ring-[#22E8B5]/40 backdrop-blur-md hover:bg-[#22E8B5]/55 dark:bg-[#22E8B5]/30 dark:text-[#d1fae5]"
                        : ""
                    }`}
                  >
                    {mobileOpen ? <X className="h-4 w-4" /> : <Menu className="h-4 w-4" />}
                  </Button>
                </>
              ) : (
                <Button
                  size="sm"
                  variant="primary"
                  isIconOnly
                  onClick={() => setMobileNavExpanded(true)}
                  title={t("nav.expand")}
                  className="rounded-full"
                >
                  <Menu className="h-4 w-4" />
                </Button>
              )}
            </motion.nav>
          </div>
        </div>
      )}
    </div>
  );
}
