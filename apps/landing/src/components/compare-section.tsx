// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  AppWindow,
  Check,
  Cloud,
  Code2,
  Cpu,
  Gauge,
  Globe,
  Minus,
  Monitor,
  MousePointerClick,
  ShieldCheck,
  Square,
  Tag,
  Wrench,
  X,
} from "lucide-react";
import appIcon from "@/assets/brand/aresdive-app-icon.svg";
import { FrameBand } from "@/components/frame-rail";
import { Reveal } from "@/components/reveal";

type ChartMode = "cost" | "control";

interface CompareEntry {
  id: string;
  icon: React.ComponentType<{ className?: string }>;
  label: string;
  ares: string;
  aresBadge?: "yes";
  other: string;
  otherBadge?: "no" | "dash";
}

const ROWS: CompareEntry[] = [
  {
    id: "what",
    icon: AppWindow,
    label: "Qué es",
    ares: "App abierta y nativa para Windows",
    other: "Modo cerrado dentro de una app en la nube",
  },
  {
    id: "price",
    icon: Tag,
    label: "Precio",
    ares: "Gratis. Pagas solo tu propio uso del modelo, o nada con un modelo local",
    other: "Requiere suscripción mensual fija o asiento por usuario",
  },
  {
    id: "limits",
    icon: Gauge,
    label: "Cuánto puedes usarlo",
    ares: "Todo lo que tu proveedor de IA o tu equipo permitan",
    other: "Sujeto a los límites y cuotas del plan contratado",
  },
  {
    id: "models",
    icon: Cpu,
    label: "Modelos y voz",
    ares: "8 proveedores (OpenAI, Anthropic, Gemini, OpenRouter, Groq, Ollama, LM Studio y API compatible), más Whisper local",
    other: "Solo la familia de modelos del proveedor",
  },
  {
    id: "code",
    icon: Code2,
    label: "Código fuente",
    ares: "Abierto (Tauri + Rust + React + FastAPI)",
    aresBadge: "yes",
    other: "Cerrado",
    otherBadge: "no",
  },
  {
    id: "platforms",
    icon: Monitor,
    label: "Plataformas",
    ares: "Windows 10/11 hoy. macOS, Linux y Android próximamente",
    other: "Atado a un solo ecosistema o plan",
  },
  {
    id: "access",
    icon: Globe,
    label: "Plan o asiento",
    ares: "Sin plan ni suscripción obligatoria",
    aresBadge: "yes",
    other: "Depende de disponibilidad y nivel de cuenta",
    otherBadge: "dash",
  },
  {
    id: "pointer",
    icon: MousePointerClick,
    label: "Actúa sin mover tu puntero",
    ares: "Sí, modo Actuar (UI Automation primero)",
    aresBadge: "yes",
    other: "Variable; suele depender de píxeles",
    otherBadge: "dash",
  },
  {
    id: "stop",
    icon: Square,
    label: "Cómo detenerlo",
    ares: "Esc doble global; tu entrada física pausa la automatización",
    other: "Botón en interfaz o atajo propio de la app",
  },
  {
    id: "privacy",
    icon: ShieldCheck,
    label: "Qué se guarda",
    ares: "Sin telemetría de AresDive. Claves en Windows; los datos van solo al proveedor que elijas",
    other: "Registros o transcripciones sujetos a las políticas del servicio",
  },
  {
    id: "setup",
    icon: Wrench,
    label: "Instalación",
    ares: "Por comando desde código hoy; instalador .exe próximamente",
    other: "Integrado únicamente con cuenta de pago",
  },
];

const CHARTS: Record<
  ChartMode,
  {
    title: string;
    unit: string;
    axis: string[];
    caption: string;
    bars: { label: string; value: string; pct: number; isAres?: boolean }[];
  }
> = {
  cost: {
    title: "Plan mensual necesario antes de empezar",
    unit: "Licencia base",
    axis: ["$0", "BYOK", "Plan Pro", "Team", "Enterprise"],
    caption:
      "AresDive no tiene suscripción mensual: pagas solo el consumo de tu modelo, o $0 usando modelos locales con Ollama y Whisper local.",
    bars: [
      { label: "AresDive (local)", value: "$0", pct: 4, isAres: true },
      { label: "AresDive (BYOK)", value: "Solo uso", pct: 18, isAres: true },
      { label: "Plan Pro", value: "Cuota fija", pct: 54 },
      { label: "Plan Enterprise", value: "Por asiento", pct: 92 },
    ],
  },
  control: {
    title: "Control local y libertad de modelos",
    unit: "Arquitectura",
    axis: ["0%", "25%", "50%", "75%", "100%"],
    caption:
      "Comparativa cualitativa basada en código abierto, política en cliente, soporte local y elección libre de proveedores.",
    bars: [
      { label: "AresDive", value: "28 motores", pct: 94, isAres: true },
      { label: "Agente nube", value: "1 proveedor", pct: 38 },
      { label: "Macro rígida", value: "Sin voz", pct: 22 },
    ],
  },
};

export function CompareSection() {
  const [chartMode, setChartMode] = useState<ChartMode>("cost");
  const chart = CHARTS[chartMode];

  return (
    <FrameBand id="compare">
      <div className="compare-section">
        {/* Top split: Heading + Animated Dashed-Gridline Chart */}
        <div className="max-w-[1140px] mx-auto grid lg:grid-cols-[0.9fr_1.1fr] gap-10 lg:gap-14 items-center">
          <Reveal>
            <h2
              className="section-title"
              style={{ textAlign: "left", fontSize: "clamp(36px, 4.2vw, 52px)" }}
            >
              ¿AresDive o un agente cerrado?
            </h2>
            <p className="mt-4 text-[16.5px] leading-relaxed text-[var(--muted)] max-w-md m-0">
              Ambos te permiten hablar con tu equipo y ejecutar acciones en tus
              apps. Así se diferencian.
            </p>
          </Reveal>

          <Reveal
            delay={0.08}
            className="rounded-[28px] bg-white border border-[var(--line)] p-6 sm:p-7 shadow-[var(--sh-lg)]"
          >
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div>
                <div className="text-[15.5px] font-semibold tracking-tight text-[var(--ink)]">
                  {chart.title}
                </div>
                <div className="mt-0.5 text-[12px] text-[var(--muted)]">
                  {chart.unit}
                </div>
              </div>

              <div
                className="inline-flex p-1 rounded-full bg-[#f3f3f7] border border-[var(--line)]"
                role="tablist"
                aria-label="Cambiar métrica del gráfico"
              >
                {(
                  [
                    { key: "cost", label: "Costo" },
                    { key: "control", label: "Control" },
                  ] as const
                ).map((item) => {
                  const active = chartMode === item.key;
                  return (
                    <button
                      key={item.key}
                      type="button"
                      role="tab"
                      aria-selected={active}
                      onClick={() => setChartMode(item.key)}
                      className={`relative px-3 py-1 rounded-full text-[12px] font-medium cursor-pointer border-0 transition-colors ${
                        active
                          ? "text-[var(--ink)]"
                          : "text-[var(--muted)] hover:text-[var(--ink)]"
                      }`}
                    >
                      {active && (
                        <motion.span
                          layoutId="compare-chart-pill"
                          className="absolute inset-0 rounded-full bg-white shadow-xs"
                          transition={{ type: "spring", stiffness: 420, damping: 32 }}
                        />
                      )}
                      <span className="relative z-10">{item.label}</span>
                    </button>
                  );
                })}
              </div>
            </div>

            <AnimatePresence mode="wait">
              <motion.div
                key={chartMode}
                initial={{ opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -6 }}
                transition={{ duration: 0.2 }}
                className="mt-6"
              >
                <div className="space-y-3.5">
                  {chart.bars.map((bar, idx) => (
                    <div
                      key={bar.label}
                      className="grid grid-cols-[126px_minmax(0,1fr)] gap-3 items-center"
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        {bar.isAres ? (
                          <img
                            src={appIcon}
                            alt=""
                            className="size-4 rounded-[4px] flex-none"
                          />
                        ) : (
                          <span className="size-4 rounded-[4px] bg-[#e9edf5] grid place-items-center flex-none">
                            <Cloud className="size-2.5 text-[#66789c]" />
                          </span>
                        )}
                        <span
                          className={`text-[12.5px] truncate ${
                            bar.isAres
                              ? "font-semibold text-[var(--ink)]"
                              : "text-[var(--ink-2)]"
                          }`}
                        >
                          {bar.label}
                        </span>
                      </div>

                      <div className="relative h-7 flex items-center compare-gridlines pr-16">
                        <motion.div
                          className={`h-5 rounded-md min-w-[6px] ${
                            bar.isAres
                              ? "bg-gradient-to-r from-[var(--ad-crimson)] to-[#e33d59] shadow-[0_4px_14px_-4px_rgba(200,16,46,0.45)]"
                              : "bg-gradient-to-r from-[#d4dcf0] to-[#c4d0eb]"
                          }`}
                          initial={{ width: "0%" }}
                          whileInView={{ width: `${bar.pct}%` }}
                          viewport={{ once: true, amount: "some" }}
                          transition={{
                            duration: 0.68,
                            delay: idx * 0.09,
                            ease: [0.22, 1, 0.36, 1],
                          }}
                        />
                        <span
                          className={`ml-2.5 text-[12px] font-mono whitespace-nowrap flex-none ${
                            bar.isAres
                              ? "font-semibold text-[var(--ad-crimson-text)]"
                              : "text-[var(--ink-2)]"
                          }`}
                        >
                          {bar.value}
                        </span>
                      </div>
                    </div>
                  ))}
                </div>

                <div className="grid grid-cols-[126px_minmax(0,1fr)] gap-3 mt-3 pt-2.5 border-t border-[var(--line)]">
                  <span />
                  <div className="flex justify-between text-[10.5px] font-mono text-[var(--faint)]">
                    {chart.axis.map((tick) => (
                      <span key={tick}>{tick}</span>
                    ))}
                  </div>
                </div>

                <p className="mt-4 mb-0 text-[12px] leading-relaxed text-[var(--muted)]">
                  {chart.caption}
                </p>
              </motion.div>
            </AnimatePresence>
          </Reveal>
        </div>

        {/* Clean Freefall-exact unified floating comparison table */}
        <Reveal delay={0.08} className="max-w-[1140px] mx-auto mt-16 overflow-x-auto pb-10">
          <div className="compare-card-shell">
            {/* Single unified floating rounded card behind AresDive column */}
            <div className="compare-highlight-backdrop" aria-hidden="true" />

            {/* Header Row */}
            <div className="compare-cell px-4 py-6 border-b border-[var(--line)]" />

            <div className="compare-cell px-7 py-6 border-b border-[rgba(200,16,46,0.12)] flex items-center justify-between gap-3">
              <div className="flex items-center gap-3 min-w-0">
                <img
                  src={appIcon}
                  alt=""
                  className="size-9 rounded-[11px] flex-none shadow-xs"
                />
                <div className="min-w-0">
                  <div className="text-[16.5px] font-semibold tracking-tight text-[var(--ink)] leading-tight">
                    AresDive
                  </div>
                  <div className="text-[12px] text-[var(--muted)] leading-tight">
                    Código abierto
                  </div>
                </div>
              </div>
              <span className="rounded-full bg-[var(--ad-crimson-wash)] px-2.5 py-1 text-[11px] font-semibold text-[var(--ad-crimson-text)] flex-none">
                Gratis
              </span>
            </div>

            <div className="compare-cell px-7 py-6 border-b border-[var(--line)] flex items-center gap-3">
              <span className="size-9 rounded-[11px] bg-[#edf2fa] border border-[rgba(17,16,21,0.06)] grid place-items-center text-[#3a5a8a] flex-none">
                <Cloud className="size-4" />
              </span>
              <div>
                <div className="text-[16px] font-semibold tracking-tight text-[var(--ink)] leading-tight">
                  Agentes en la nube
                </div>
                <div className="text-[12px] text-[var(--muted)] leading-tight">
                  Suscripción cerrada
                </div>
              </div>
            </div>

            {/* Clean Top-Aligned Rows (Freefall rhythm: plain text + sparse Yes/No/Partial badges) */}
            {ROWS.map((row, idx) => {
              const Icon = row.icon;
              const isLast = idx === ROWS.length - 1;
              return (
                <div key={row.id} className="contents">
                  <motion.div
                    initial={{ opacity: 0 }}
                    whileInView={{ opacity: 1 }}
                    viewport={{ once: true, amount: "some" }}
                    transition={{ duration: 0.28, delay: Math.min(idx * 0.025, 0.2) }}
                    className={`compare-cell px-4 py-5 flex items-start gap-2.5 text-[13.5px] font-medium text-[var(--ink)] ${
                      isLast ? "pb-6" : "border-b border-[var(--line)]"
                    }`}
                  >
                    <Icon
                      className="size-4 mt-0.5 text-[var(--muted)] flex-none"
                      aria-hidden="true"
                    />
                    <span className="leading-snug">{row.label}</span>
                  </motion.div>

                  <motion.div
                    initial={{ opacity: 0 }}
                    whileInView={{ opacity: 1 }}
                    viewport={{ once: true, amount: "some" }}
                    transition={{ duration: 0.3, delay: Math.min(idx * 0.025, 0.2) }}
                    className={`compare-cell px-7 py-5 flex items-start gap-2.5 text-[13.5px] leading-relaxed text-[var(--ink)] ${
                      isLast ? "pb-6" : "border-b border-[rgba(200,16,46,0.1)]"
                    }`}
                  >
                    {row.aresBadge === "yes" && (
                      <span className="mt-0.5 size-5 rounded-full bg-[var(--ad-success-wash)] text-[var(--ad-success)] grid place-items-center flex-none">
                        <Check className="size-3" strokeWidth={2.6} />
                      </span>
                    )}
                    <span>{row.ares}</span>
                  </motion.div>

                  <motion.div
                    initial={{ opacity: 0 }}
                    whileInView={{ opacity: 1 }}
                    viewport={{ once: true, amount: "some" }}
                    transition={{ duration: 0.28, delay: Math.min(idx * 0.025, 0.2) }}
                    className={`compare-cell px-7 py-5 flex items-start gap-2.5 text-[13.5px] leading-relaxed text-[var(--ink-2)] ${
                      isLast ? "pb-6" : "border-b border-[var(--line)]"
                    }`}
                  >
                    {row.otherBadge === "no" && (
                      <span className="mt-0.5 size-5 rounded-full bg-[#ffedf0] text-[#c8102e] grid place-items-center flex-none">
                        <X className="size-3" strokeWidth={2.4} />
                      </span>
                    )}
                    {row.otherBadge === "dash" && (
                      <span className="mt-0.5 size-5 rounded-full bg-[#f1f2f5] text-[var(--faint)] grid place-items-center flex-none">
                        <Minus className="size-3" strokeWidth={2.2} />
                      </span>
                    )}
                    <span>{row.other}</span>
                  </motion.div>
                </div>
              );
            })}
          </div>
        </Reveal>
      </div>
    </FrameBand>
  );
}
