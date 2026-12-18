import { useState } from "react";

import { LOCALE_LABELS, SUPPORTED_LOCALES } from "@mcslteam/mcsl-locales";
import { Button, Card, Checkbox, Input, Label } from "@mcslteam/mcsl-ui-kit";

import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

export function FirstSetupPage() {
  const { locale, setLocale, setSetupDone, t } = useUiStore();
  const { addNode, connectNode } = useMfpStore();

  const [step, setStep] = useState<1 | 2 | 3 | 4>(1);
  const [accepted, setAccepted] = useState(false);
  const [endpoint, setEndpoint] = useState("ws://127.0.0.1:11452/api/v2");
  const [token, setToken] = useState("");

  async function handleFinish(connect: boolean) {
    if (connect && endpoint.trim()) {
      const node = addNode({
        name: "Local Daemon",
        endpointUrl: endpoint.trim(),
        token: token.trim(),
      });
      await connectNode(node.id);
    }
    setSetupDone(true);
  }

  return (
    <div className="flex min-h-screen items-center justify-center bg-slate-50 p-6 dark:bg-slate-950">
      <Card className="w-full max-w-lg space-y-6 p-8">
        <div className="flex items-center gap-3">
          <img src="/logo.svg" alt="MCSL Future" className="h-10 w-10" />
          <div>
            <h1 className="text-lg font-bold">{t("setup.title")}</h1>
            <p className="text-xs text-slate-500">{t("app.tagline")}</p>
          </div>
        </div>

        <div className="flex gap-1.5">
          {[1, 2, 3, 4].map((s) => (
            <div
              key={s}
              className={`h-1.5 flex-1 rounded-full ${
                s <= step ? "bg-[#3359FD]" : "bg-slate-200 dark:bg-slate-800"
              }`}
            />
          ))}
        </div>

        {step === 1 && (
          <div className="space-y-2 text-sm text-slate-600 dark:text-slate-300">
            <h2 className="text-base font-semibold text-slate-900 dark:text-slate-100">
              {t("setup.step.welcome")}
            </h2>
            <p>{t("setup.welcome_body")}</p>
          </div>
        )}

        {step === 2 && (
          <div className="space-y-4 text-sm text-slate-600 dark:text-slate-300">
            <h2 className="text-base font-semibold text-slate-900 dark:text-slate-100">
              {t("setup.step.eula")}
            </h2>
            <div className="overflow-hidden rounded-lg border border-slate-200 dark:border-slate-800">
              <iframe
                src="https://future.mcsl.com.cn/eula.html"
                title={t("setup.step.eula")}
                className="h-64 w-full bg-white"
              />
            </div>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              {t("setup.eula_body")}{" "}
              <a
                href="https://future.mcsl.com.cn/eula.html"
                target="_blank"
                rel="noreferrer"
                className="text-[#3359FD] hover:underline dark:text-[#7c97ff]"
              >
                https://future.mcsl.com.cn/eula.html
              </a>
            </p>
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
          </div>
        )}

        {step === 3 && (
          <div className="space-y-4">
            <h2 className="text-base font-semibold">{t("setup.step.language")}</h2>
            <p className="text-sm text-slate-500">{t("setup.language_body")}</p>
            <div className="flex gap-2">
              {SUPPORTED_LOCALES.map((loc) => (
                <Button
                  key={loc}
                  variant={locale === loc ? "primary" : "secondary"}
                  onClick={() => setLocale(loc)}
                >
                  {LOCALE_LABELS[loc]}
                </Button>
              ))}
            </div>
          </div>
        )}

        {step === 4 && (
          <div className="space-y-3">
            <h2 className="text-base font-semibold">{t("setup.step.daemon")}</h2>
            <p className="text-sm text-slate-500">{t("setup.daemon_body")}</p>
            <Input value={endpoint} onChange={(e) => setEndpoint(e.target.value)} />
            <Input
              type="password"
              value={token}
              onChange={(e) => setToken(e.target.value)}
              placeholder={t("daemons.token")}
            />
          </div>
        )}

        <div className="flex items-center justify-between pt-2">
          <Button variant="ghost" size="sm" onClick={() => setSetupDone(true)}>
            {t("setup.skip")}
          </Button>
          <div className="flex gap-2">
            {step > 1 && (
              <Button onClick={() => setStep((s) => ((s - 1) as 1 | 2 | 3 | 4))}>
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
              </Button>
            ) : (
              <Button variant="primary" onClick={() => void handleFinish(true)}>
                {t("action.finish")}
              </Button>
            )}
          </div>
        </div>
      </Card>
    </div>
  );
}
