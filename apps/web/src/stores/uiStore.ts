import { create } from "zustand";
import {
  detectBrowserLocale,
  translate,
  type Locale,
  type TranslationKey,
} from "@mcslteam/mcsl-locales";

interface UiState {
  locale: Locale;
  dark: boolean;
  sidebarCollapsed: boolean;
  setupDone: boolean;
  setLocale: (locale: Locale) => void;
  toggleLocale: () => void;
  setDark: (dark: boolean) => void;
  toggleDark: () => void;
  toggleSidebar: () => void;
  setSetupDone: (done: boolean) => void;
  t: (key: TranslationKey) => string;
}

function initialLocale(): Locale {
  const saved = localStorage.getItem("mcsl.locale");
  if (saved === "zh-CN" || saved === "en-US") return saved;
  return detectBrowserLocale();
}

function initialDark(): boolean {
  const saved = localStorage.getItem("mcsl.theme");
  if (saved === "dark") return true;
  if (saved === "light") return false;
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
}

export const useUiStore = create<UiState>((set, get) => ({
  locale: initialLocale(),
  dark: initialDark(),
  sidebarCollapsed: false,
  setupDone: localStorage.getItem("mcsl.setup_done") === "true",

  setLocale: (locale) => {
    localStorage.setItem("mcsl.locale", locale);
    document.documentElement.lang = locale;
    set({ locale });
  },
  toggleLocale: () => {
    const next = get().locale === "zh-CN" ? "en-US" : "zh-CN";
    get().setLocale(next);
  },
  setDark: (dark) => {
    localStorage.setItem("mcsl.theme", dark ? "dark" : "light");
    document.documentElement.classList.toggle("dark", dark);
    document.documentElement.setAttribute("data-theme", dark ? "dark" : "light");
    set({ dark });
  },
  toggleDark: () => get().setDark(!get().dark),
  toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
  setSetupDone: (done) => {
    localStorage.setItem("mcsl.setup_done", done ? "true" : "false");
    set({ setupDone: done });
  },
  t: (key) => translate(get().locale, key),
}));
