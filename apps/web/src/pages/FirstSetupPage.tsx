import { useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  ArrowLeft,
  ArrowRight,
  Check,
  ExternalLink,
  Moon,
  Server,
  ShieldCheck,
  Sparkles,
  Sun,
} from "lucide-react";

import { LOCALE_LABELS, SUPPORTED_LOCALES, type Locale } from "@mcslteam/mcsl-locales";
import { Button, Card, Checkbox, Input, Label, ListBox, Select } from "@mcslteam/mcsl-ui-kit";

import { useMfpStore } from "../stores/mfpStore.ts";
import { useUiStore } from "../stores/uiStore.ts";

const EULA_URL = "https://future.mcsl.com.cn/eula.html";

const stepVariants = {
  enter: (direction: number) => ({
    opacity: 0,
    x: direction > 0 ? 28 : -28,
  }),
  center: {
    opacity: 1,
    x: 0,
  },
  exit: (direction: number) => ({
    opacity: 0,
    x: direction > 0 ? -28 : 28,
  }),
};

export function FirstSetupPage() {
  const { locale, dark, setLocale, toggleDark, setSetupDone, t } = useUiStore();
  const { addNode, connectNode } = useMfpStore();

  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [direction, setDirection] = useState<1 | -1>(1);
  const [accepted, setAccepted] = useState(false);
  const [endpoint, setEndpoint] = useState("ws://127.0.0.1:11452/api/v2");
  const [token, setToken] = useState("");
  const [finishing, setFinishing] = useState(false);

  const steps = [
    { id: 1 as const, label: t("setup.step.welcome"), icon: Sparkles },
    { id: 2 as const, label: t("setup.step.eula"), icon: ShieldCheck },
    { id: 3 as const, label: t("setup.step.daemon"), icon: Server },
  ];

  const ActiveIcon = steps[step - 1].icon;

  function goToStep(next: 1 | 2 | 3) {
    if (next === step) return;
    setDirection(next > step ? 1 : -1);
    setStep(next);
  }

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
    <div className="flex min-h-screen items-stretch justify-center bg-[var(--background)] text-[var(--foreground)] sm:items-center sm:p-8">
      <Card className="relative w-full max-w-3xl gap-4 overflow-hidden p-5 max-sm:min-h-screen max-sm:justify-between max-sm:rounded-none max-sm:border-0 max-sm:bg-transparent max-sm:shadow-none sm:p-8">
        {/* Enlarged low-opacity gray watermark icon in background layer */}
        <AnimatePresence mode="wait">
          <motion.div
            key={`bg-${step}`}
            initial={{ opacity: 0, scale: 0.9, rotate: -6 }}
            animate={{ opacity: 1, scale: 1, rotate: 0 }}
            exit={{ opacity: 0, scale: 1.05 }}
            transition={{ duration: 0.35, ease: [0.22, 1, 0.36, 1] }}
            className="pointer-events-none absolute -bottom-10 -right-10 z-0 text-neutral-400 opacity-[0.10] dark:text-neutral-500 dark:opacity-[0.10]"
          >
            <ActiveIcon className="h-72 w-72 stroke-[1.25]" />
          </motion.div>
        </AnimatePresence>

        {/* Header — bare logo without any box shell */}
        <div className="relative z-10 flex items-center justify-between gap-3">
          <div className="flex min-w-0 items-center gap-3">
            <img src="/logo.svg" alt="MCSL Future" className="h-10 w-10 shrink-0" />
            <div className="min-w-0">
              <h1 className="truncate text-xl font-bold tracking-tight">
                {t("app.name")} <span className="text-[var(--brand-text)]">{t("app.brand")}</span>
              </h1>
              <p className="truncate text-xs text-[var(--muted)]">
                {t("app.tagline")}
              </p>
            </div>
          </div>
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

        {/* Stepper */}
        <div className="relative z-10 space-y-2">
          <div className="grid grid-cols-3 gap-1">
            {steps.map(({ id, label, icon: Icon }) => {
              const done = id < step;
              const active = id === step;
              return (
                <Button
                  key={id}
                  variant="ghost"
                  size="sm"
                  isDisabled={id > step && !(id === 3 && accepted)}
                  onClick={() => goToStep(id)}
                  className={`h-auto justify-center gap-1.5 px-2 py-1 ${
                    active || done
                      ? "text-[var(--brand-text)]"
                      : "text-[var(--muted)]"
                  }`}
                >
                  {done ? (
                    <Check className="h-4 w-4 shrink-0 text-[var(--brand-text)]" />
                  ) : (
                    <Icon className="h-4 w-4 shrink-0" />
                  )}
                  <span className="truncate text-xs font-medium">{label}</span>
                </Button>
              );
            })}
          </div>
          <div className="h-1 w-full overflow-hidden rounded-full bg-[var(--default)]">
            <motion.div
              className="h-full rounded-full bg-[#22E8B5]"
              initial={false}
              animate={{ width: `${(step / steps.length) * 100}%` }}
              transition={{ duration: 0.4, ease: [0.22, 1, 0.36, 1] }}
            />
          </div>
        </div>

        {/* Animated step body */}
        <div className="relative z-10 min-h-[340px] px-1 py-1 max-sm:flex-1">
          <AnimatePresence mode="wait" custom={direction}>
            <motion.div
              key={step}
              custom={direction}
              variants={stepVariants}
              initial="enter"
              animate="center"
              exit="exit"
              transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
              className="space-y-4"
            >
              {step === 1 && (
                <div className="flex flex-col items-center justify-center gap-6 py-4 text-center">
                  <img src="/logo.svg" alt="MCSL Future" className="h-20 w-20" />
                  <div>
                    <h2 className="text-xl font-bold">{t("setup.title")}</h2>
                    <p className="mt-2 max-w-md text-sm leading-relaxed text-[var(--muted)]">
                      {t("setup.welcome_body")}
                    </p>
                  </div>
                  <div className="w-full max-w-xs space-y-1.5 text-left">
                    <Label className="text-xs font-medium">{t("settings.language")}</Label>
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
                </div>
              )}

              {step === 2 && (
                <div className="space-y-4">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <h2 className="text-base font-semibold">{t("setup.step.eula")}</h2>
                    <a
                      href={EULA_URL}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex items-center gap-1 whitespace-nowrap text-xs font-medium text-[var(--brand-text)] hover:underline"
                    >
                      <span>{EULA_URL}</span>
                      <ExternalLink className="h-3.5 w-3.5 shrink-0" />
                    </a>
                  </div>

                  <div className="h-80 overflow-hidden rounded-xl border border-[var(--border)] bg-white">
                    <iframe
                      src={EULA_URL}
                      title={t("setup.step.eula")}
                      className="-mt-16 h-[calc(100%+64px)] w-full border-0 bg-white"
                    />
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <Checkbox isSelected={accepted} onChange={setAccepted}>
                      <Checkbox.Content className="flex items-center gap-2.5">
                        <Checkbox.Control>
                          <Checkbox.Indicator />
                        </Checkbox.Control>
                        <Label>{t("setup.eula_accept")}</Label>
                      </Checkbox.Content>
                    </Checkbox>
                    <span className="text-xs text-[var(--muted)]">
                      {t("setup.eula_body")}
                    </span>
                  </div>
                </div>
              )}

              {step === 3 && (
                <div className="space-y-4 py-2">
                  <div>
                    <h2 className="text-base font-semibold">{t("setup.step.daemon")}</h2>
                    <p className="mt-1 text-sm text-[var(--muted)]">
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
            </motion.div>
          </AnimatePresence>
        </div>

        {/* Footer actions */}
        <div className="relative z-10 flex items-center justify-between border-t border-[var(--border)] pt-5">
          <Button variant="ghost" size="sm" onClick={() => setSetupDone(true)}>
            {t("setup.skip")}
          </Button>
          <div className="flex items-center gap-2">
            {step > 1 && (
              <Button onClick={() => goToStep((step - 1) as 1 | 2 | 3)}>
                <ArrowLeft className="h-4 w-4" />
                {t("action.back")}
              </Button>
            )}
            {step < 3 ? (
              <Button
                variant="primary"
                onClick={() => goToStep((step + 1) as 1 | 2 | 3)}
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
