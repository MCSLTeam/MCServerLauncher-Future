import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Outlet, useLocation, useNavigate } from "react-router-dom";
import { AnimatePresence, motion, useAnimationControls } from "framer-motion";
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
  const [isDraggingPill, setIsDraggingPill] = useState(false);
  const [isPressingPill, setIsPressingPill] = useState(false);
  const [pressedSlotIndex, setPressedSlotIndex] = useState<number | null>(null);
  const [dragCenterX, setDragCenterX] = useState<number | null>(null);
  const [dragSlotIndex, setDragSlotIndex] = useState<number | null>(null);
  const [dragMoreIndex, setDragMoreIndex] = useState<number | null>(null);
  const [slotRects, setSlotRects] = useState<Array<{ left: number; width: number }>>([]);
  const pulseControls = useAnimationControls();
  const mainRef = useRef<HTMLElement>(null);
  const lastScrollTopRef = useRef(0);
  const pointerStartRef = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const pillGroupRef = useRef<HTMLDivElement>(null);
  const slotRefs = useRef<Array<HTMLDivElement | null>>([]);
  const moreMenuRef = useRef<HTMLDivElement>(null);

  const isDetailPage = location.pathname.startsWith("/instances/");
  const isMoreRouteActive = MOBILE_MORE_ITEMS.some((item) => isPathActive(item.to));

  const measureSlots = () => {
    const measured = slotRefs.current.map((el) =>
      el ? { left: el.offsetLeft, width: el.offsetWidth } : { left: 0, width: 0 },
    );
    if (measured.some((m) => m.width > 0)) {
      setSlotRects(measured);
    }
  };

  useLayoutEffect(() => {
    if (!mobileNavExpanded || isDetailPage) return;
    measureSlots();
    const group = pillGroupRef.current;
    if (!group || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => measureSlots());
    ro.observe(group);
    return () => ro.disconnect();
  }, [mobileNavExpanded, isDetailPage, locale]);

  useEffect(() => {
    setMobileNavExpanded(true);
    setPressedSlotIndex(null);
    lastScrollTopRef.current = 0;
    if (mainRef.current) {
      mainRef.current.scrollTop = 0;
    }
  }, [location.pathname]);

  function setNavExpandedImmediate(expanded: boolean) {
    setMobileNavExpanded(expanded);
    if (!expanded) setMobileOpen(false);
  }

  function handleMainScroll() {
    const el = mainRef.current;
    if (!el) return;
    const current = el.scrollTop;
    const delta = current - lastScrollTopRef.current;

    if (current <= 24) {
      lastScrollTopRef.current = current;
      setNavExpandedImmediate(true);
    } else if (delta >= 6) {
      lastScrollTopRef.current = current;
      setNavExpandedImmediate(false);
    } else if (delta <= -6) {
      lastScrollTopRef.current = current;
      setNavExpandedImmediate(true);
    }
  }

  const activePrimaryIndex = MOBILE_PRIMARY_ITEMS.findIndex((item) =>
    isPathActive(item.to, item.end),
  );
  const activeSlotIndex = isMoreRouteActive || mobileOpen ? 3 : activePrimaryIndex;

  function getSlotInfo(clientX: number) {
    const groupEl = pillGroupRef.current;
    if (!groupEl) return { x: 0, slot: 0 };
    const rect = groupEl.getBoundingClientRect();
    const scale = groupEl.offsetWidth > 0 ? rect.width / groupEl.offsetWidth : 1;
    const relX = (clientX - rect.left) / scale;
    const rects = slotRefs.current.map((el) =>
      el ? { left: el.offsetLeft, width: el.offsetWidth } : { left: 0, width: 0 },
    );

    let slot = 0;
    for (let i = 0; i < rects.length; i++) {
      const r = rects[i];
      if (relX >= r.left) slot = i;
    }
    const target = rects[slot] ?? { left: 0, width: 40 };
    const maxLeft = Math.max(0, groupEl.offsetWidth - target.width);
    const x =
      slot === 3
        ? target.left
        : Math.max(0, Math.min(maxLeft, relX - target.width / 2));
    return { x, slot };
  }

  function getMoreIndexFromClientY(clientX: number, clientY: number) {
    const menuEl = moreMenuRef.current;
    if (!menuEl) return null;
    const rect = menuEl.getBoundingClientRect();
    if (clientY < rect.top - 12 || clientY > rect.bottom + 8) return null;
    if (clientX < rect.left - 24 || clientX > rect.right + 24) return null;
    const ratio = (clientY - rect.top) / rect.height;
    const idx = Math.floor(ratio * MOBILE_MORE_ITEMS.length);
    return Math.max(0, Math.min(MOBILE_MORE_ITEMS.length - 1, idx));
  }

  function getSlotRestStyle(slot: number) {
    const idx = Math.max(0, Math.min(3, slot));
    const el = slotRefs.current[idx];
    if (el && el.offsetWidth > 0) {
      return { x: el.offsetLeft, width: el.offsetWidth };
    }
    const cached = slotRects[idx];
    return cached ? { x: cached.left, width: cached.width } : { x: 0, width: 0 };
  }

  function handlePillPointerDown(e: React.PointerEvent<HTMLDivElement>) {
    if (!mobileNavExpanded) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    measureSlots();
    const info = getSlotInfo(e.clientX);
    pointerStartRef.current = { x: e.clientX, y: e.clientY, moved: false };
    setIsPressingPill(true);
    setPressedSlotIndex(info.slot);
    setDragMoreIndex(null);
  }

  function handlePillPointerMove(e: React.PointerEvent<HTMLDivElement>) {
    const start = pointerStartRef.current;
    if (!start) return;

    const dx = Math.abs(e.clientX - start.x);
    const dy = Math.abs(e.clientY - start.y);
    if (!start.moved && dx < 6 && dy < 6) return;
    start.moved = true;

    const info = getSlotInfo(e.clientX);
    const hoveredMore = mobileOpen ? getMoreIndexFromClientY(e.clientX, e.clientY) : null;
    setIsDraggingPill(true);
    setDragMoreIndex(hoveredMore);

    if (hoveredMore !== null) {
      setDragSlotIndex(3);
      const rest = getSlotRestStyle(3);
      setDragCenterX(rest.x);
      return;
    }

    setDragSlotIndex(info.slot);
    setDragCenterX(info.x);

    if (info.slot === 3 && !mobileOpen) {
      setMobileOpen(true);
    }
  }

  function handlePillPointerUp(e: React.PointerEvent<HTMLDivElement>) {
    const start = pointerStartRef.current;
    pointerStartRef.current = null;
    if (!start) return;

    const info = getSlotInfo(e.clientX);
    const releasedMore = mobileOpen ? getMoreIndexFromClientY(e.clientX, e.clientY) : null;
    const wasDrag = start.moved;

    setIsDraggingPill(false);
    setIsPressingPill(false);
    setDragCenterX(null);
    setDragSlotIndex(null);
    setDragMoreIndex(null);

    if (releasedMore !== null) {
      setPressedSlotIndex(3);
      const moreTarget = MOBILE_MORE_ITEMS[releasedMore];
      if (moreTarget) handleNavigate(moreTarget.to);
      return;
    }

    if (info.slot === 3) {
      setPressedSlotIndex(null);
      if (!wasDrag) {
        setMobileOpen((v) => !v);
        void pulseControls.start({
          scaleX: [1, 1.12, 1],
          scaleY: [1, 1.24, 1],
          transition: { duration: 0.38, times: [0, 0.32, 1], ease: "easeInOut" },
        });
      } else {
        setMobileOpen(true);
      }
      return;
    }

    setPressedSlotIndex(info.slot);
    if (!wasDrag && info.slot !== activeSlotIndex) {
      void pulseControls.start({
        scaleX: [1, 1.12, 1],
        scaleY: [1, 1.24, 1],
        transition: { duration: 0.38, times: [0, 0.32, 1], ease: "easeInOut" },
      });
    }
    setMobileOpen(false);
    const target = MOBILE_PRIMARY_ITEMS[info.slot];
    if (target) handleNavigate(target.to);
  }

  function handlePillPointerCancel() {
    pointerStartRef.current = null;
    setIsDraggingPill(false);
    setIsPressingPill(false);
    setPressedSlotIndex(null);
    setDragCenterX(null);
    setDragSlotIndex(null);
    setDragMoreIndex(null);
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
        transition={{ duration: 0.28, ease: WINUI_EASE }}
        className="hidden shrink-0 flex-col overflow-hidden border-r border-[var(--border)] bg-[var(--surface)] md:flex"
      >
        <div className="relative flex h-14 shrink-0 items-center border-b border-[var(--border)] px-2">
          <button
            type="button"
            onClick={sidebarCollapsed ? toggleSidebar : undefined}
            title={sidebarCollapsed ? t("nav.expand") : undefined}
            className={`group flex h-10 shrink-0 items-center gap-2 overflow-hidden rounded-full pl-1.5 pr-1.5 outline-none ${
              sidebarCollapsed ? "w-10 cursor-pointer justify-center pl-0 pr-0" : "cursor-default"
            }`}
          >
            <div className="relative flex h-7 w-7 shrink-0 items-center justify-center">
              <img
                src="/logo.svg"
                alt="MCSL"
                className={`h-7 w-7 shrink-0 transition-opacity duration-200 ${
                  sidebarCollapsed ? "group-hover:opacity-0" : ""
                }`}
              />
              {sidebarCollapsed && (
                <PanelLeftOpen className="absolute h-4 w-4 opacity-0 transition-opacity duration-200 group-hover:opacity-100" />
              )}
            </div>
            <motion.span
              initial={false}
              animate={{
                opacity: sidebarCollapsed ? 0 : 1,
                x: sidebarCollapsed ? -8 : 0,
              }}
              transition={{ duration: 0.22, ease: WINUI_EASE }}
              className="pointer-events-none truncate whitespace-nowrap text-base font-bold tracking-tight"
            >
              MCSL
            </motion.span>
          </button>
          <motion.div
            initial={false}
            animate={{
              opacity: sidebarCollapsed ? 0 : 1,
              scale: sidebarCollapsed ? 0.85 : 1,
            }}
            transition={{ duration: 0.2, ease: WINUI_EASE }}
            className={`absolute right-2 ${sidebarCollapsed ? "pointer-events-none" : ""}`}
          >
            <Button
              variant="ghost"
              size="sm"
              isIconOnly
              onClick={toggleSidebar}
              title={t("nav.collapse")}
              className="h-10 w-10 min-w-10"
            >
              <PanelLeftClose className="h-4 w-4" />
            </Button>
          </motion.div>
        </div>

        <nav className="flex flex-1 flex-col gap-1 p-2">
          {NAV_ITEMS.map(({ to, labelKey, icon: Icon, end }) => {
            const active = isPathActive(to, end);
            return (
              <Button
                key={to}
                variant={active ? "primary" : "ghost"}
                title={sidebarCollapsed ? t(labelKey) : undefined}
                onClick={() => handleNavigate(to)}
                className="relative h-10 w-full justify-start gap-0 overflow-hidden px-0 md:h-10"
              >
                <span className="flex h-10 w-10 shrink-0 items-center justify-center">
                  <Icon className="h-4 w-4 shrink-0" />
                </span>
                <motion.span
                  initial={false}
                  animate={{
                    opacity: sidebarCollapsed ? 0 : 1,
                    x: sidebarCollapsed ? -8 : 0,
                  }}
                  transition={{ duration: 0.22, ease: WINUI_EASE }}
                  className="pointer-events-none whitespace-nowrap pr-3"
                >
                  {t(labelKey)}
                </motion.span>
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
                title={sidebarCollapsed ? t(labelKey) : undefined}
                onClick={() => handleNavigate(to)}
                className="relative h-10 w-full justify-start gap-0 overflow-hidden px-0 md:h-10"
              >
                <span className="flex h-10 w-10 shrink-0 items-center justify-center">
                  <Icon className="h-4 w-4 shrink-0" />
                </span>
                <motion.span
                  initial={false}
                  animate={{
                    opacity: sidebarCollapsed ? 0 : 1,
                    x: sidebarCollapsed ? -8 : 0,
                  }}
                  transition={{ duration: 0.22, ease: WINUI_EASE }}
                  className="pointer-events-none whitespace-nowrap pr-3"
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
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.26, ease: [0.22, 1, 0.36, 1] }}
          >
            <Outlet />
          </motion.div>
        </div>
      </main>

      {/* Mobile MD Expressive / Liquid Glass floating pill navigation */}
      {!isDetailPage && (
        <div className="pointer-events-none fixed inset-x-4 bottom-4 z-30 flex flex-col items-end gap-2 md:hidden">
          <AnimatePresence>
            {mobileOpen && (
              <motion.div
                ref={moreMenuRef}
                key="mobile-more-menu"
                initial={{ opacity: 0, y: 14, scale: 0.92 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={{ opacity: 0, y: 10, scale: 0.94 }}
                transition={{ type: "spring", stiffness: 420, damping: 30 }}
                style={{
                  transformOrigin: "bottom right",
                  backgroundColor: "color-mix(in srgb, var(--surface) 48%, transparent)",
                }}
                className="pointer-events-auto flex w-48 flex-col gap-1 rounded-2xl border border-[var(--border)] p-2 shadow-xl backdrop-blur-md backdrop-saturate-150"
              >
                {MOBILE_MORE_ITEMS.map(({ to, labelKey, icon: Icon }, idx) => {
                  const isHighlighted =
                    dragMoreIndex !== null ? dragMoreIndex === idx : isPathActive(to);
                  return (
                    <div key={to} className="relative flex">
                      {isHighlighted && (
                        <motion.span
                          layoutId="mobile-more-highlight"
                          transition={{ duration: 0.22, ease: WINUI_EASE }}
                          style={{
                            backgroundColor: "color-mix(in srgb, var(--accent) 72%, transparent)",
                          }}
                          className="pointer-events-none absolute inset-0 rounded-xl backdrop-blur-md backdrop-saturate-150"
                        />
                      )}
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => handleNavigate(to)}
                        className={`relative z-10 w-full justify-start rounded-xl ${
                          isHighlighted
                            ? "font-semibold text-[var(--accent-foreground)] hover:bg-transparent"
                            : ""
                        }`}
                      >
                        <Icon className="h-4 w-4 shrink-0" />
                        <span className="truncate">{t(labelKey)}</span>
                      </Button>
                    </div>
                  );
                })}
              </motion.div>
            )}
          </AnimatePresence>

          <div className="flex w-full justify-start">
            <motion.nav
              initial={false}
              animate={{
                width: mobileNavExpanded ? "100%" : 46,
                scale: isPressingPill || isDraggingPill ? 1.02 : 1,
              }}
              transition={{
                width: { duration: 0.3, ease: WINUI_EASE },
                scale: { duration: 0.2, ease: WINUI_EASE },
              }}
              style={{
                backgroundColor: "color-mix(in srgb, var(--surface) 45%, transparent)",
              }}
              className={`pointer-events-auto flex items-center gap-1 overflow-visible rounded-full border border-[var(--border)] p-1.5 shadow-xl backdrop-blur-md backdrop-saturate-150 ${
                mobileNavExpanded ? "justify-between" : "justify-center"
              }`}
            >
              {mobileNavExpanded ? (
                <div
                  ref={pillGroupRef}
                  onPointerDown={handlePillPointerDown}
                  onPointerMove={handlePillPointerMove}
                  onPointerUp={handlePillPointerUp}
                  onPointerCancel={handlePillPointerCancel}
                  className="relative flex flex-1 touch-none select-none items-center gap-1 overflow-visible"
                >
                  {(activeSlotIndex >= 0 || isDraggingPill || pressedSlotIndex !== null) &&
                    (slotRects[Math.max(0, dragSlotIndex ?? pressedSlotIndex ?? activeSlotIndex)]
                      ?.width ?? 0) > 0 && (
                    <motion.span
                      initial={false}
                      animate={
                        isDraggingPill
                          ? {
                              x: dragCenterX ?? getSlotRestStyle(activeSlotIndex).x,
                              width: getSlotRestStyle(dragSlotIndex ?? activeSlotIndex).width,
                              scaleX: (dragSlotIndex ?? activeSlotIndex) === 3 ? 1.24 : 1.14,
                              scaleY: (dragSlotIndex ?? activeSlotIndex) === 3 ? 1.24 : 1.32,
                            }
                          : {
                              x: getSlotRestStyle(pressedSlotIndex ?? activeSlotIndex).x,
                              width: getSlotRestStyle(pressedSlotIndex ?? activeSlotIndex).width,
                              scaleX: isPressingPill
                                ? (pressedSlotIndex ?? activeSlotIndex) === 3
                                  ? 1.24
                                  : 1.14
                                : 1,
                              scaleY: isPressingPill
                                ? (pressedSlotIndex ?? activeSlotIndex) === 3
                                  ? 1.24
                                  : 1.32
                                : 1,
                            }
                      }
                      transition={
                        isDraggingPill
                          ? {
                              x: { duration: 0 },
                              width: { duration: 0.18, ease: [0.22, 1, 0.36, 1] },
                              scaleX: { duration: 0.18, ease: [0.22, 1, 0.36, 1] },
                              scaleY: { duration: 0.18, ease: [0.22, 1, 0.36, 1] },
                            }
                          : {
                              x: { duration: 0.3, ease: [0.22, 1, 0.36, 1] },
                              width: { duration: 0.3, ease: [0.22, 1, 0.36, 1] },
                              scaleX: { duration: 0.2, ease: [0.22, 1, 0.36, 1] },
                              scaleY: { duration: 0.2, ease: [0.22, 1, 0.36, 1] },
                            }
                      }
                      className="pointer-events-none absolute inset-y-0 left-0 z-[5]"
                    >
                      <motion.span
                        animate={pulseControls}
                        style={{
                          backgroundColor: "color-mix(in srgb, var(--accent) 72%, transparent)",
                        }}
                        className={`block h-full w-full rounded-full backdrop-blur-md backdrop-saturate-150 ${
                          isPressingPill || isDraggingPill
                            ? "shadow-[0_6px_24px_rgba(34,232,181,0.42)]"
                            : ""
                        }`}
                      />
                    </motion.span>
                  )}
                  {MOBILE_PRIMARY_ITEMS.map(({ to, labelKey, icon: Icon }, idx) => {
                    const highlighted =
                      isDraggingPill && dragSlotIndex !== null
                        ? dragSlotIndex === idx
                        : activeSlotIndex === idx;
                    return (
                      <div
                        key={to}
                        ref={(el) => {
                          slotRefs.current[idx] = el;
                        }}
                        className="relative flex flex-1"
                      >
                        <Button
                          size="sm"
                          variant="ghost"
                          className={`pointer-events-none relative z-10 flex-1 rounded-full ${
                            highlighted ? "font-semibold text-[var(--accent-foreground)]" : ""
                          }`}
                        >
                          <Icon className="h-4 w-4 shrink-0" />
                          <span className="truncate text-xs">{t(labelKey)}</span>
                        </Button>
                      </div>
                    );
                  })}
                  <div
                    ref={(el) => {
                      slotRefs.current[3] = el;
                    }}
                    className="relative flex shrink-0"
                  >
                    <Button
                      size="sm"
                      variant="ghost"
                      isIconOnly
                      title={t("nav.expand")}
                      className={`pointer-events-none relative z-10 rounded-full ${
                        (isDraggingPill ? dragSlotIndex === 3 : activeSlotIndex === 3)
                          ? "text-[var(--accent-foreground)]"
                          : ""
                      }`}
                    >
                      {mobileOpen ? <X className="h-4 w-4" /> : <Menu className="h-4 w-4" />}
                    </Button>
                  </div>
                </div>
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
