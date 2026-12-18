import { enUS, type Messages, type TranslationKey } from "./en-US.js";
import { zhCN } from "./zh-CN.js";

export type { Messages, TranslationKey };

export const SUPPORTED_LOCALES = ["zh-CN", "en-US"] as const;
export type Locale = (typeof SUPPORTED_LOCALES)[number];

export const LOCALE_LABELS: Record<Locale, string> = {
  "zh-CN": "简体中文",
  "en-US": "English",
};

export const MESSAGES: Record<Locale, Messages> = {
  "zh-CN": zhCN,
  "en-US": enUS,
};

export function translate(locale: Locale, key: TranslationKey): string {
  return MESSAGES[locale]?.[key] ?? MESSAGES["en-US"][key] ?? key;
}

export function detectBrowserLocale(): Locale {
  if (typeof navigator === "undefined") return "zh-CN";
  const lang = navigator.language?.toLowerCase() ?? "";
  return lang.startsWith("zh") ? "zh-CN" : "en-US";
}
