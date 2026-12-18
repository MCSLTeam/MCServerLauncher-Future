import { LOCALE_LABELS, SUPPORTED_LOCALES } from "@mcslteam/mcsl-locales";
import { PROTOCOL_VERSION } from "@mcslteam/mcsl-protocol-ts";
import { Button, Card, PageHeader } from "@mcslteam/mcsl-ui-kit";

import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

export function SettingsPage() {
  const { locale, dark, setLocale, setDark, setSetupDone, t } = useUiStore();

  return (
    <section className="space-y-5">
      <PageHeader title={t("settings.title")} subtitle={t("settings.subtitle")} />

      <Card className="max-w-xl space-y-5 p-6">
        <div className="flex items-center justify-between">
          <span className="text-sm font-medium">{t("settings.language")}</span>
          <div className="flex gap-2">
            {SUPPORTED_LOCALES.map((loc) => (
              <Button
                key={loc}
                size="sm"
                variant={locale === loc ? "primary" : "secondary"}
                onClick={() => setLocale(loc)}
              >
                {LOCALE_LABELS[loc]}
              </Button>
            ))}
          </div>
        </div>

        <div className="flex items-center justify-between">
          <span className="text-sm font-medium">{t("settings.theme")}</span>
          <div className="flex gap-2">
            <Button size="sm" variant={!dark ? "primary" : "secondary"} onClick={() => setDark(false)}>
              {t("settings.theme.light")}
            </Button>
            <Button size="sm" variant={dark ? "primary" : "secondary"} onClick={() => setDark(true)}>
              {t("settings.theme.dark")}
            </Button>
          </div>
        </div>

        <div className="border-t border-[var(--border)] pt-4">
          <Button size="sm" onClick={() => setSetupDone(false)}>
            {t("settings.reset_setup")}
          </Button>
        </div>
      </Card>
    </section>
  );
}

export function HelpPage() {
  const { t } = useUiStore();
  const { discoveredRpcCount } = useMfpStore();

  return (
    <section className="space-y-5">
      <PageHeader title={t("help.title")} subtitle={t("help.subtitle")} />

      <Card className="space-y-3 p-6 text-sm">
        <div className="text-base font-bold">
          {t("app.name")} <span className="text-[var(--brand-text)]">{t("app.brand")}</span>
        </div>
        <div className="text-[var(--muted)]">
          {t("home.metric.protocol")}: <strong>v{PROTOCOL_VERSION}</strong>
        </div>
        <div className="text-[var(--muted)]">
          {t("help.rpc_count")}: <strong>{discoveredRpcCount || 106}</strong>
        </div>
        <p className="text-[var(--muted)]">{t("help.license")}</p>
        <a
          href="https://github.com/MCSLTeam/MCServerLauncher-Future/blob/master/CLA.md"
          target="_blank"
          rel="noreferrer"
          className="inline-block text-[var(--brand-text)] hover:underline"
        >
          {t("help.cla")}
        </a>
      </Card>
    </section>
  );
}
