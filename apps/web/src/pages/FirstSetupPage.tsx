import { useState } from "react";
import { ArrowLeft, ArrowRight, Check, ExternalLink, Globe, Server, ShieldCheck, Sparkles } from "lucide-react";

import { LOCALE_LABELS, SUPPORTED_LOCALES } from "@mcslteam/mcsl-locales";
import { Button, Card, Checkbox, Input, Label } from "@mcslteam/mcsl-ui-kit";

import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

const EULA_URL = "https://future.mcsl.com.cn/eula.html";

export function FirstSetupPage() {
  const { locale, setLocale, setSetupDone, t } = useUiStore();
  const { addNode, connectNode } = useMfpStore();

  const [step, setStep] = useState<1 | 2 | 3 | 4>(1);
  const [accepted, setAccepted] = useState(false);
  const [endpoint, setEndpoint] = useState("ws://127.0.0.1:11452/api/v2");
  const [token, setToken] = useState("");
  const [finishing, setFinishing] = useState(false);

  const steps = [
    { id: 1 as const, label: t("setup.step.welcome"), icon: Sparkles },
    { id: 2 as const, label: t("setup.step.eula"), icon: ShieldCheck },
    { id: 3 as const, label: t("setup.step.language"), icon: Globe },
    { id: 4 as const, label: t("setup.step.daemon"), icon: Server },
  ];

  async function handleFinish(connect: boolean) {
    setFinishing(true);
    try {
      if (connect && endpoint.trim()) {
        const node = addNode({
          name: "Local Daemon",
          endpointUrl: endpoint.trim(),
          token: token.trim(),
        });
        await connectNode(node.id);
      }
    } finally {
      setFinishing(false);
      setSetupDone(true);
    }
  }

  return (
    <div className="flex min-h-screen items-center justify-center bg-slate-50 p-4 sm:p-8 dark:bg-slate-950">
      <Card className="w-full max-w-2xl gap-6 p-6 sm:p-8">
        {/* Header */}
        <div className="flex items-center gap-4">
          <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-xl border border-slate-200 bg-slate-50 dark:border-slate-800 dark:bg-slate-950">
            <img src="/logo.svg" alt="MCSL Future" className="h-8 w-8" />
          </div>
          <div className="min-w-0">
            <h1 className="truncate text-xl font-bold tracking-tight">
              {t("app.name")} <span className="text-[#3359FD]">{t("app.brand")}</span>
            </h1>
            <p className="truncate text-xs text-slate-500 dark:text-slate-400">
              {t("app.tagline")}
            </p>
          </div>
        </div>

        {/* Animated stepper */}
        <div className="space-y-3">
          <div className="grid grid-cols-4 gap-2">
            {steps.map(({ id, label, icon: Icon }) => {
              const done = id < step;
              const active = id === step;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => {
                    if (id <= step || (step === 2 && accepted)) setStep(id);
                  }}
                  disabled={id > step && !(id === 3 && accepted)}
                  className="group flex flex-col items-center gap-1.5 text-center transition-opacity disabled:cursor-default disabled:opacity-60"
                >
                  <div
                    className={`flex h-8 w-8 items-center justify-center rounded-full border text-xs font-semibold transition-all duration-300 ${
                      done
                        ? "border-[#22E8B5] bg-[#22E8B5] text-emerald-950"
                        : active
                          ? "scale-105 border-[#3359FD] bg-[#3359FD] text-white"
                          : "border-slate-200 bg-white text-slate-500 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-400"
                    }`}
                  >
                    {done ? <Check className="h-4 w-4" /> : <Icon className="h-4 w-4" />}
                  </div>
                  <span
                    className={`w-full truncate text-[11px] font-medium transition-colors ${
                      active
                        ? "text-[#3359FD] dark:text-[#7c97ff]"
                        : done
                          ? "text-slate-700 dark:text-slate-200"
                          : "text-slate-400 dark:text-slate-500"
                    }`}
                  >
                    {label}
                  </span>
                </button>
              );
            })}
          </div>
          <div className="h-1 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-slate-800">
            <div
              className="h-full rounded-full bg-gradient-to-r from-[#3359FD] to-[#22E8B5] transition-all duration-500 ease-out"
              style={{ width: `${(step / steps.length) * 100}%` }}
            />
          </div>
        </div>

        {/* Step body with smooth entrance transition */}
        <div key={step} className="animate-setup-step min-h-[280px] space-y-4">
          {step === 1 && (
            <div className="flex flex-col items-center justify-center py-8 text-center">
              <img src="/logo.svg" alt="MCSL Future" className="mb-5 h-20 w-20" />
              <h2 className="text-xl font-bold">{t("setup.title")}</h2>
              <p className="mt-2 max-w-md text-sm leading-relaxed text-slate-500 dark:text-slate-400">
                {t("setup.welcome_body")}
              </p>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-4">
              <div className="flex items-center justify-between gap-2">
                <h2 className="text-base font-semibold">{t("setup.step.eula")}</h2>
                <a
                  href={EULA_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 whitespace-nowrap text-xs font-medium text-[#3359FD] hover:underline dark:text-[#7c97ff]"
                >
                  <span>{EULA_URL}</span>
                  <ExternalLink className="h-3.5 w-3.5 shrink-0" />
                </a>
              </div>

              {/* Crop out VuePress's fixed top navbar (64px) inside an overflow-hidden frame */}
              <div className="h-72 overflow-hidden rounded-xl border border-slate-200 bg-white dark:border-slate-800">
                <iframe
                  src={EULA_URL}
                  title={t("setup.step.eula")}
                  className="-mt-16 h-[calc(100%+64px)] w-full border-0 bg-white"
                />
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3">
                <Checkbox
                  isSelected={accepted}
                  onChange={setAccepted}
                  className="flex-row items-center gap-2.5"
                >
                  <Checkbox.Control>
                    <Checkbox.Indicator />
                  </Checkbox.Control>
                  <Checkbox.Content>
                    <Label>{t("setup.eula_accept")}</Label>
                  </Checkbox.Content>
                </Checkbox>
                <span className="text-xs text-slate-500 dark:text-slate-400">
                  {t("setup.eula_body")}
                </span>
              </div>
            </div>
          )}

          {step === 3 && (
            <div className="space-y-4 py-4">
              <div>
                <h2 className="text-base font-semibold">{t("setup.step.language")}</h2>
                <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
                  {t("setup.language_body")}
                </p>
              </div>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                {SUPPORTED_LOCALES.map((loc) => {
                  const selected = locale === loc;
                  return (
                    <Button
                      key={loc}
                      variant={selected ? "primary" : "secondary"}
                      onClick={() => setLocale(loc)}
                      className="h-14 justify-between px-5 text-sm"
                    >
                      <span>{LOCALE_LABELS[loc]}</span>
                      {selected && <Check className="h-4 w-4 text-[#22E8B5]" />}
                    </Button>
                  );
                })}
              </div>
            </div>
          )}

          {step === 4 && (
            <div className="space-y-4 py-2">
              <div>
                <h2 className="text-base font-semibold">{t("setup.step.daemon")}</h2>
                <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
                  {t("setup.daemon_body")}
                </p>
              </div>
              <div className="space-y-3">
                <div className="space-y-1.5">
                  <Label className="text-xs font-medium">{t("daemons.endpoint")}</Label>
                  <Input value={endpoint} onChange={(e) => setEndpoint(e.target.value)} />
                </div>
                <div className="space-y-1.5">
                  <Label className="text-xs font-medium">{t("daemons.token")}</Label>
                  <Input
                    type="password"
                    value={token}
                    onChange={(e) => setToken(e.target.value)}
                    placeholder={t("daemons.token")}
                  />
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Footer actions */}
        <div className="flex items-center justify-between border-t border-slate-200 pt-5 dark:border-slate-800">
          <Button variant="ghost" size="sm" onClick={() => setSetupDone(true)}>
            {t("setup.skip")}
          </Button>
          <div className="flex items-center gap-2">
            {step > 1 && (
              <Button onClick={() => setStep((s) => ((s - 1) as 1 | 2 | 3 | 4))}>
                <ArrowLeft className="h-4 w-4" />
                {t("action.back")}
              </Button>
            )}
            {step < 4 ? (
              <Button
                variant="primary"
                onClick={() => setStep((s) => ((s + 1) as 1 | 2 | 3 | 4))}
                disabled={step === 2 && !accepted}
              >
                {t("action.next")}
                <ArrowRight className="h-4 w-4" />
              </Button>
            ) : (
              <Button
                variant="primary"
                disabled={finishing}
                onClick={() => void handleFinish(true)}
              >
                {t("action.finish")}
                <Check className="h-4 w-4" />
              </Button>
            )}
          </div>
        </div>
      </Card>
    </div>
  );
}
