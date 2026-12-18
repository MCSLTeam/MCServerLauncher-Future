import { ExternalLink, Languages, Palette, RotateCcw, Shield, Terminal } from "lucide-react";

import { LOCALE_LABELS, SUPPORTED_LOCALES, type Locale } from "@mcslteam/mcsl-locales";
import { PROTOCOL_VERSION } from "@mcslteam/mcsl-protocol-ts";
import { Button, Card, ListBox, PageHeader, Select } from "@mcslteam/mcsl-ui-kit";

import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

export function SettingsPage() {
  const { locale, dark, setLocale, setDark, setSetupDone, t } = useUiStore();

  return (
    <section className="space-y-6">
      <PageHeader title={t("settings.title")} subtitle={t("settings.subtitle")} />

      {/* WPF-aligned grouped SettingCard layout */}
      <div className="space-y-3">
        <h2 className="text-sm font-semibold text-[var(--muted)]">
          {t("settings.group.appearance")}
        </h2>

        <Card className="flex-row flex-wrap items-center justify-between gap-4 p-5">
          <div className="flex min-w-0 items-center gap-3">
            <Languages className="h-5 w-5 shrink-0 text-[var(--brand-text)]" />
            <div className="min-w-0">
              <div className="text-sm font-medium">{t("settings.language")}</div>
              <div className="text-xs text-[var(--muted)]">{t("settings.language.desc")}</div>
            </div>
          </div>
          <div className="w-40 shrink-0">
            <Select
              fullWidth
              selectedKey={locale}
              onSelectionChange={(key) => {
                if (key) setLocale(String(key) as Locale);
              }}
            >
              <Select.Trigger>
                <Select.Value />
                <Select.Indicator />
              </Select.Trigger>
              <Select.Popover>
                <ListBox>
                  {SUPPORTED_LOCALES.map((loc) => (
                    <ListBox.Item key={loc} id={loc} textValue={LOCALE_LABELS[loc]}>
                      {LOCALE_LABELS[loc]}
                    </ListBox.Item>
                  ))}
                </ListBox>
              </Select.Popover>
            </Select>
          </div>
        </Card>

        <Card className="flex-row flex-wrap items-center justify-between gap-4 p-5">
          <div className="flex min-w-0 items-center gap-3">
            <Palette className="h-5 w-5 shrink-0 text-[var(--brand-text)]" />
            <div className="min-w-0">
              <div className="text-sm font-medium">{t("settings.theme")}</div>
              <div className="text-xs text-[var(--muted)]">{t("settings.theme.desc")}</div>
            </div>
          </div>
          <div className="flex shrink-0 gap-2">
            <Button
              size="sm"
              variant={!dark ? "primary" : "secondary"}
              onClick={() => setDark(false)}
            >
              {t("settings.theme.light")}
            </Button>
            <Button
              size="sm"
              variant={dark ? "primary" : "secondary"}
              onClick={() => setDark(true)}
            >
              {t("settings.theme.dark")}
            </Button>
          </div>
        </Card>
      </div>

      <div className="space-y-3">
        <h2 className="text-sm font-semibold text-[var(--muted)]">
          {t("settings.group.system")}
        </h2>

        <Card className="flex-row flex-wrap items-center justify-between gap-4 p-5">
          <div className="flex min-w-0 items-center gap-3">
            <RotateCcw className="h-5 w-5 shrink-0 text-[var(--brand-text)]" />
            <div className="min-w-0">
              <div className="text-sm font-medium">{t("settings.reset_setup")}</div>
              <div className="text-xs text-[var(--muted)]">{t("settings.reset_setup.desc")}</div>
            </div>
          </div>
          <Button size="sm" onClick={() => setSetupDone(false)}>
            {t("settings.reset_setup")}
          </Button>
        </Card>
      </div>
    </section>
  );
}

export function HelpPage() {
  const { t } = useUiStore();
  const { discoveredRpcCount } = useMfpStore();

  return (
    <section className="space-y-5">
      <PageHeader title={t("help.title")} subtitle={t("help.subtitle")} />

      <Card className="flex-row items-center gap-4 p-6">
        <img src="/logo.svg" alt="MCSL Future" className="h-12 w-12 shrink-0" />
        <div className="min-w-0">
          <div className="text-lg font-bold">
            {t("app.name")} <span className="text-[var(--brand-text)]">{t("app.brand")}</span>
          </div>
          <p className="text-sm text-[var(--muted)]">{t("app.tagline")}</p>
        </div>
      </Card>

      <div className="space-y-3">
        <Card className="flex-row flex-wrap items-center justify-between gap-4 p-5">
          <div className="flex items-center gap-3">
            <Terminal className="h-5 w-5 shrink-0 text-[var(--brand-text)]" />
            <span className="text-sm font-medium">{t("home.metric.protocol")}</span>
          </div>
          <span className="font-mono text-sm font-semibold">v{PROTOCOL_VERSION}</span>
        </Card>

        <Card className="flex-row flex-wrap items-center justify-between gap-4 p-5">
          <div className="flex items-center gap-3">
            <Terminal className="h-5 w-5 shrink-0 text-[var(--brand-text)]" />
            <span className="text-sm font-medium">{t("help.rpc_count")}</span>
          </div>
          <span className="font-mono text-sm font-semibold">{discoveredRpcCount || 106}</span>
        </Card>

        <Card className="space-y-2 p-5">
          <div className="flex items-center gap-3">
            <Shield className="h-5 w-5 shrink-0 text-[var(--brand-text)]" />
            <span className="text-sm font-medium">{t("help.cla")}</span>
          </div>
          <p className="text-sm text-[var(--muted)]">{t("help.license")}</p>
          <a
            href="https://github.com/MCSLTeam/MCServerLauncher-Future/blob/master/CLA.md"
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1 text-sm font-medium text-[var(--brand-text)] hover:underline"
          >
            <span>{t("help.cla")}</span>
            <ExternalLink className="h-3.5 w-3.5" />
          </a>
        </Card>
      </div>
    </section>
  );
}
