import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion, useScroll, useTransform } from "motion/react";
import {
  CheckCircle2,
  Mic,
  ShieldCheck,
  Sparkles,
  Square,
} from "lucide-react";
import {
  AndroidIcon,
  AppleIcon,
  GithubIcon,
  LinuxIcon,
  WindowsIcon,
} from "@/components/icons";
import appIcon from "@/assets/brand/aresdive-app-icon.svg";
import { AgentMark } from "@/components/agent-mark";
import { Badge } from "@/components/ui/badge";
import {
  Command,
  CommandEmpty,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { HERO_SCENARIOS, REPO_URL, type PlatformId } from "@/data/landing-content";
import { spring } from "@/motion/tokens";

export function HeroSection({
  onSelectPlatform,
}: {
  onSelectPlatform: (id: PlatformId) => void;
}) {
  const [scenarioIdx, setScenarioIdx] = useState(0);
  const [paused, setPaused] = useState(false);
  const [query, setQuery] = useState("");
  const sectionRef = useRef<HTMLElement>(null);
  const { scrollYProgress } = useScroll({
    target: sectionRef,
    offset: ["start start", "end start"],
  });
  const orbY = useTransform(scrollYProgress, [0, 1], [0, 74]);
  const orbRotate = useTransform(scrollYProgress, [0, 1], [-8, 12]);
  const scenario = HERO_SCENARIOS[scenarioIdx];

  useEffect(() => {
    if (paused || query.trim()) return;
    const id = window.setInterval(() => {
      setScenarioIdx((i) => (i + 1) % HERO_SCENARIOS.length);
    }, 5200);
    return () => window.clearInterval(id);
  }, [paused, query]);

  return (
    <section ref={sectionRef} id="top" className="frame-band hero-wrap">
      <div className="frame" style={{ borderInlineColor: "transparent" }}>
        <div className="hero-card sq">
          <div className="hero-grain" aria-hidden="true" />

          {/* Floating brand mark orb with subtle scroll parallax */}
          <motion.div
            className="hero-orb"
            aria-hidden="true"
            style={{ y: orbY }}
          >
            <div className="hero-orb-trail" />
            <motion.div className="hero-orb-disc" style={{ rotate: orbRotate }}>
              <AgentMark state="working" />
            </motion.div>
          </motion.div>

          <motion.div
            className="hero-copy"
            initial={{ opacity: 0, y: 18 }}
            animate={{ opacity: 1, y: 0 }}
            transition={spring.smooth}
          >
            <h1 className="hero-title">
              Habla. <span className="hero-title-accent">Él actúa.</span>
            </h1>

            <p className="hero-subtitle">
              El asistente de voz para Windows que observa tu ventana elegida,
              propone pasos claros y ejecuta solo lo que tú confirmas — con
              parada de emergencia doble Esc y soporte para modelos locales.
            </p>

            <div className="hero-cta-row">
              <a href="#install" className="pill-btn pill-btn--primary pill-btn--lg">
                <WindowsIcon className="size-4" />
                Cómo ejecutar en Windows
              </a>
              <a
                href={REPO_URL}
                target="_blank"
                rel="noreferrer"
                className="pill-btn pill-btn--line pill-btn--lg"
              >
                <GithubIcon className="size-4" />
                Ver en GitHub
              </a>
            </div>

            {/* Platform selector hint strip jumping straight to #install */}
            <div className="mt-5 flex flex-wrap items-center justify-center gap-2 text-[12px] text-[var(--ink-2)]">
              {(
                [
                  { id: "windows", label: "Windows", status: "Hoy", Icon: WindowsIcon, available: true },
                  { id: "macos", label: "macOS", status: "Pronto", Icon: AppleIcon, available: false },
                  { id: "linux", label: "Linux", status: "Pronto", Icon: LinuxIcon, available: false },
                  { id: "android", label: "Android", status: "Pronto", Icon: AndroidIcon, available: false },
                ] as const
              ).map(({ id, label, status, Icon, available }) => (
                <a
                  key={id}
                  href="#install"
                  onClick={() => onSelectPlatform(id)}
                  className={`inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 no-underline transition-all liquid-pill ${
                    available
                      ? "text-[var(--ink)] font-medium hover:border-[var(--ad-crimson)]"
                      : "text-[var(--ink-2)] hover:text-[var(--ink)]"
                  }`}
                >
                  <Icon className="size-3.5" />
                  <span>{label}</span>
                  <span
                    className={`text-[10.5px] font-semibold ${
                      available ? "text-[var(--ad-success)]" : "text-[var(--faint)]"
                    }`}
                  >
                    · {status}
                  </span>
                </a>
              ))}
            </div>
          </motion.div>

          {/* Interactive Windows 11 + AresDive Command Surface preview */}
          <motion.div
            className="hero-stage liquid-glass-bezel liquid-glass-refract"
            initial={{ opacity: 0, y: 34 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ ...spring.smooth, delay: 0.12 }}
            onMouseEnter={() => setPaused(true)}
            onMouseLeave={() => setPaused(false)}
          >
            <div className="hero-stage-bar">
              <div className="flex items-center gap-3">
                <div className="win-dots" aria-hidden="true">
                  <span className="win-dot win-dot--red" />
                  <span className="win-dot win-dot--amber" />
                  <span className="win-dot win-dot--green" />
                </div>
                <span className="font-medium text-[var(--ink)]">
                  Vista previa interactiva · AresDive Windows
                </span>
              </div>
              <div className="hidden sm:flex items-center gap-2 text-[11.5px] text-[var(--muted)]">
                <span className="inline-flex items-center gap-1">
                  <ShieldCheck className="size-3.5 text-[var(--ad-success)]" />
                  Token local
                </span>
                <span>·</span>
                <span className="kbd-chip">Esc × 2</span>
              </div>
            </div>

            <div className="hero-stage-grid">
              {/* Target Windows App Mockup */}
              <div className="mock-window">
                <div className="mock-win-titlebar">
                  <span className="font-medium text-[var(--ink)] truncate">
                    {scenario.windowTitle}
                  </span>
                  <div className="mock-address hidden md:block">{scenario.address}</div>
                  <Badge
                    variant="outline"
                    className="border-[var(--line-2)] bg-white text-[11px] text-[var(--ink-2)]"
                  >
                    {scenario.mode}
                  </Badge>
                </div>

                <div className="p-5 sm:p-6 flex-1 flex flex-col gap-5 text-left">
                  {/* Scenario switcher pills */}
                  <div className="flex flex-wrap gap-2" role="tablist" aria-label="Escenarios de ejemplo">
                    {HERO_SCENARIOS.map((item, idx) => (
                      <button
                        key={item.id}
                        type="button"
                        role="tab"
                        aria-selected={idx === scenarioIdx}
                        onClick={() => setScenarioIdx(idx)}
                        className={`px-3 py-1.5 rounded-full text-xs font-medium transition-all cursor-pointer border ${
                          idx === scenarioIdx
                            ? "bg-[var(--ad-crimson-wash)] border-[rgba(200,16,46,0.28)] text-[var(--ad-crimson-text)]"
                            : "bg-[#f6f6f8] border-[var(--line)] text-[var(--muted)] hover:text-[var(--ink)]"
                        }`}
                      >
                        {item.label}
                      </button>
                    ))}
                  </div>

                  {/* Simulated document / inbox card */}
                  <div className="rounded-2xl border border-[var(--line)] bg-[#fcfcfd] p-4 sm:p-5 space-y-3">
                    <div className="flex items-center justify-between gap-2">
                      <span className="inline-flex items-center gap-2 text-xs font-semibold text-[var(--ad-crimson-text)]">
                        <Mic className="size-3.5" />
                        Orden dictada
                      </span>
                      <span className="font-mono text-[11px] text-[var(--muted)]">
                        UI Automation
                      </span>
                    </div>
                    <AnimatePresence mode="wait">
                      <motion.div
                        key={scenario.id}
                        initial={{ opacity: 0, y: 6 }}
                        animate={{ opacity: 1, y: 0 }}
                        exit={{ opacity: 0, y: -6 }}
                        transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
                      >
                        <p className="text-[15px] font-medium leading-snug text-[var(--ink)]">
                          “{scenario.prompt}”
                        </p>
                      </motion.div>
                    </AnimatePresence>
                    <div className="pt-2 border-t border-[var(--line)] flex flex-wrap items-center justify-between gap-2 text-xs text-[var(--muted)]">
                      <span className="inline-flex items-center gap-1.5">
                        <Sparkles className="size-3.5 text-[var(--ad-crimson)]" />
                        El modelo propone; tu cliente valida antes de actuar.
                      </span>
                      <span className="inline-flex items-center gap-1 rounded-full bg-[var(--ad-success-wash)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--ad-success)]">
                        Sin contraseñas expuestas
                      </span>
                    </div>
                  </div>

                  {/* Mini activity preview */}
                  <div className="grid sm:grid-cols-3 gap-2.5 mt-auto pb-5">
                    <div className="rounded-xl border border-[var(--line)] bg-white p-3">
                      <div className="text-[11px] text-[var(--muted)]">Voz</div>
                      <div className="mt-1 text-xs font-semibold text-[var(--ink)]">
                        Whisper local / Groq
                      </div>
                    </div>
                    <div className="rounded-xl border border-[var(--line)] bg-white p-3">
                      <div className="text-[11px] text-[var(--muted)]">Proveedor</div>
                      <div className="mt-1 text-xs font-semibold text-[var(--ink)]">
                        BYOK u Ollama
                      </div>
                    </div>
                    <div className="rounded-xl border border-[var(--line)] bg-white p-3">
                      <div className="text-[11px] text-[var(--muted)]">Seguridad</div>
                      <div className="mt-1 text-xs font-semibold text-[var(--ink)]">
                        Confirmación vigente
                      </div>
                    </div>
                  </div>
                </div>
              </div>

              {/* Right Panel: Reused AresDive Command Bar */}
              <div className="mock-companion text-left">
                <div className="flex items-center gap-2.5">
                  <img
                    src={appIcon}
                    alt=""
                    className="size-8 rounded-[10px] flex-none"
                  />
                  <div className="min-w-0">
                    <div className="text-[13px] font-semibold text-[var(--ink)] leading-tight">
                      AresDive
                    </div>
                    <div className="text-[11px] text-[var(--muted)] leading-tight">
                      Simulación local
                    </div>
                  </div>
                  <span className="ml-auto inline-flex items-center gap-1.5 text-[11px] font-medium text-[var(--ad-crimson-text)]">
                    <span className="size-1.5 rounded-full bg-[var(--ad-crimson)]" />
                    Trabajando
                  </span>
                </div>

                {/* Mode pill bar */}
                <div className="grid grid-cols-3 gap-1 p-1 rounded-xl bg-[#f3f3f6] border border-[var(--line)] text-[11px] font-medium">
                  {(["Ensayo", "Segundo plano", "Teclado y ratón"] as const).map(
                    (mode) => (
                      <div
                        key={mode}
                        className={`text-center py-1.5 px-1 rounded-lg truncate ${
                          scenario.mode === mode
                            ? "bg-white text-[var(--ink)] shadow-xs"
                            : "text-[var(--muted)]"
                        }`}
                      >
                        {mode === "Segundo plano" ? "2.º plano" : mode === "Teclado y ratón" ? "Ratón" : mode}
                      </div>
                    )
                  )}
                </div>

                {/* Reused shadcn Command component from apps/windows */}
                <Command shouldFilter={false}>
                  <CommandInput
                    value={query}
                    onValueChange={setQuery}
                    placeholder="Escribe una tarea o elige un ejemplo…"
                    aria-label="Probar barra de comandos de AresDive"
                  />
                  <CommandList>
                    {HERO_SCENARIOS.filter((s) =>
                      s.label.toLowerCase().includes(query.toLowerCase())
                    ).map((item, idx) => (
                      <CommandItem
                        key={item.id}
                        value={item.id}
                        onSelect={() => {
                          setScenarioIdx(idx);
                          setQuery("");
                        }}
                      >
                        <span className="size-1.5 rounded-full bg-[var(--ad-crimson)] flex-none" />
                        <span className="truncate">{item.label}</span>
                      </CommandItem>
                    ))}
                    <CommandEmpty>Pulsa Esc × 2 en la app para detener.</CommandEmpty>
                  </CommandList>
                </Command>

                {/* Live steps card */}
                <div className="rounded-xl border border-[var(--line)] bg-[#fafafa] p-3.5 space-y-2.5 mt-auto mb-5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-[var(--ink)]">
                      Actividad actual
                    </span>
                    <span className="inline-flex items-center gap-1 rounded-full bg-[var(--ad-crimson-wash)] px-2 py-0.5 text-[10.5px] font-semibold text-[var(--ad-crimson-text)]">
                      <Square className="size-2.5 fill-current" />
                      Esc × 2
                    </span>
                  </div>
                  <div className="space-y-2">
                    <AnimatePresence mode="wait">
                      <motion.div
                        key={scenario.id}
                        className="space-y-2"
                        initial={{ opacity: 0 }}
                        animate={{ opacity: 1 }}
                        exit={{ opacity: 0 }}
                        transition={{ duration: 0.18 }}
                      >
                        {scenario.steps.map((step, stepIdx) => (
                          <motion.div
                            key={step.text}
                            initial={{ opacity: 0, x: -6 }}
                            animate={{ opacity: 1, x: 0 }}
                            transition={{
                              duration: 0.24,
                              delay: stepIdx * 0.09,
                              ease: [0.22, 1, 0.36, 1],
                            }}
                            className="flex items-center justify-between gap-2 text-xs"
                          >
                            <span className="flex items-center gap-2 min-w-0 text-[var(--ink-2)]">
                              {step.done ? (
                                <CheckCircle2 className="size-3.5 text-[var(--ad-success)] flex-none" />
                              ) : (
                                <span className="size-3.5 rounded-full border-2 border-[var(--ad-crimson)] border-t-transparent animate-spin flex-none" />
                              )}
                              <span className="truncate">{step.text}</span>
                            </span>
                            <span className="font-mono text-[10.5px] text-[var(--faint)] flex-none">
                              {step.time}
                            </span>
                          </motion.div>
                        ))}
                      </motion.div>
                    </AnimatePresence>
                  </div>
                </div>
              </div>
            </div>
          </motion.div>
        </div>
      </div>

      <div className="frame" style={{ borderInlineColor: "transparent" }}>
        <div className="frame-dots" aria-hidden="true" />
      </div>
    </section>
  );
}
