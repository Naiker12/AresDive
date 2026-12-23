// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState } from "react";
import {
  CameraOff,
  ChevronRight,
  Cpu,
  Hand,
  MousePointerClick,
  ShieldCheck,
  Square,
  ThumbsDown,
  ThumbsUp,
  Timer,
} from "lucide-react";
import { FrameBand } from "@/components/frame-rail";
import { Reveal } from "@/components/reveal";

interface GestureEntry {
  id: string;
  gesture: string;
  action: string;
  timing: string;
  detail: string;
  category: "control" | "clic" | "seguridad";
  icon: React.ComponentType<{ className?: string }>;
}

const GESTURES: readonly GestureEntry[] = [
  {
    id: "palm",
    gesture: "Palma abierta",
    action: "Activar control",
    timing: "Mantener 1 s",
    detail: "Pasa del estado Reposo a Activo. Evita activaciones accidentales al cruzar la mano frente a la cámara.",
    category: "control",
    icon: Hand,
  },
  {
    id: "point",
    gesture: "Índice arriba",
    action: "Mover puntero",
    timing: "En tiempo real",
    detail: "Usa la zona útil central (70 %) en espejo con suavizado One Euro Filter para reducir temblores sin añadir latencia perceptible.",
    category: "control",
    icon: MousePointerClick,
  },
  {
    id: "pinch",
    gesture: "Pellizco pulgar–índice",
    action: "Clic / Doble clic / Arrastrar",
    timing: "< 300 ms clic · > 300 ms arrastre",
    detail: "Un pellizco corto hace clic izquierdo, dos seguidos (< 500 ms) doble clic y sostenerlo inicia el arrastre hasta soltar. Incluye histéresis para evitar clics fantasma.",
    category: "clic",
    icon: MousePointerClick,
  },
  {
    id: "middle",
    gesture: "Pellizco pulgar–medio",
    action: "Clic derecho",
    timing: "Instantáneo (3 cuadros estables)",
    detail: "Abre menús contextuales sin cambiar de mano ni usar el ratón físico.",
    category: "clic",
    icon: MousePointerClick,
  },
  {
    id: "victory",
    gesture: "Victoria (V)",
    action: "Scroll o empezar a escuchar",
    timing: "Mover = scroll · Quieta 1 s = voz",
    detail: "Desplaza verticalmente el contenido al mover la mano en V, o inicia la escucha de voz al mantenerla quieta un segundo.",
    category: "control",
    icon: Hand,
  },
  {
    id: "thumbs",
    gesture: "Pulgar arriba / abajo",
    action: "Confirmar o rechazar",
    timing: "1 s arriba · 0,7 s abajo",
    detail: "Permite responder confirmaciones no sensibles o rechazar una acción propuesta. Las acciones sensibles (enviar, borrar, pagar) exigen clic o teclado.",
    category: "seguridad",
    icon: ThumbsUp,
  },
  {
    id: "fist",
    gesture: "Puño cerrado",
    action: "Detener y soltar todo",
    timing: "0,5 s · Máxima prioridad",
    detail: "Tiene prioridad absoluta incluso mientras el agente está actuando: suelta cualquier botón pulsado, cancela arrastres y vuelve a Reposo.",
    category: "seguridad",
    icon: Square,
  },
  {
    id: "lost",
    gesture: "Sin mano / sin latidos",
    action: "Liberación automática",
    timing: "2 s sin mano · 500 ms en Rust",
    detail: "Si sacas la mano, cierras la ventana o falla la cámara, el backend Rust suelta todos los botones automáticamente para que nada quede pegado.",
    category: "seguridad",
    icon: Timer,
  },
];

const FLOW_STATES = [
  { id: "Apagado", note: "Por defecto" },
  { id: "Reposo", note: "Cámara activa, sin clic" },
  { id: "Activo", note: "Cursor, clic y scroll" },
  { id: "Arrastrando", note: "Pellizco > 300 ms" },
] as const;

const GUARANTEES = [
  {
    icon: Cpu,
    title: "100 % local (MediaPipe)",
    desc: "El modelo y el módulo WASM vienen empaquetados en la app. No descarga nada de internet al usarse.",
  },
  {
    icon: CameraOff,
    title: "Sin guardar ni enviar video",
    desc: "Los fotogramas se procesan únicamente en memoria local y se descartan al instante. Apagado por defecto.",
  },
  {
    icon: ShieldCheck,
    title: "Seguridad en Rust",
    desc: "La entrada sintética se marca para no confundirse con tu ratón físico, y un guardián de 500 ms suelta botones ante cualquier fallo.",
  },
  {
    icon: ThumbsDown,
    title: "Límites honestos",
    desc: "Los gestos complementan al ratón y el teclado; con poca luz pierden precisión y nunca aprueban acciones sensibles.",
  },
] as const;

export function GesturesSection() {
  const [selectedId, setSelectedId] = useState<string>("pinch");
  const active = GESTURES.find((g) => g.id === selectedId) ?? GESTURES[0];
  const ActiveIcon = active.icon;

  return (
    <FrameBand id="gestures">
      <div className="py-[104px] px-6 max-w-[1220px] mx-auto">
        <Reveal className="section-head">
          <h2 className="section-title">
            Control opcional por gestos, 100 % local
          </h2>
          <p className="section-lead">
            Mueve el puntero, haz clic, arrastra, desplaza o detén al agente con
            la mano frente a la cámara. Apagado por defecto y procesado por
            completo en tu PC con MediaPipe.
          </p>
        </Reveal>

        {/* State flow strip */}
        <Reveal delay={0.05} className="mt-10 flex flex-wrap items-center justify-center gap-2 sm:gap-3">
          {FLOW_STATES.map((st, idx) => (
            <div key={st.id} className="flex items-center gap-2 sm:gap-3">
              <div className="rounded-full border border-[var(--line)] bg-white px-4 py-2 shadow-[var(--sh-xs)] text-center">
                <div className="text-[12.5px] font-semibold text-[var(--ink)] leading-tight">
                  {st.id}
                </div>
                <div className="text-[10.5px] text-[var(--muted)] leading-tight mt-0.5">
                  {st.note}
                </div>
              </div>
              {idx < FLOW_STATES.length - 1 && (
                <ChevronRight className="size-4 text-[var(--muted)] flex-none" aria-hidden="true" />
              )}
            </div>
          ))}
        </Reveal>

        {/* Interactive gesture explorer */}
        <Reveal
          delay={0.08}
          className="mt-10 rounded-[36px] border border-[var(--line)] bg-gradient-to-b from-[#f7f7fb] via-[#f4eff3] to-[#fcfbf8] p-5 sm:p-8 shadow-[var(--sh-sm)]"
        >
          <div className="grid lg:grid-cols-[1.15fr_0.85fr] gap-6 items-start">
            <div className="grid sm:grid-cols-2 gap-3" role="listbox" aria-label="Mapa de gestos">
              {GESTURES.map((item) => {
                const Icon = item.icon;
                const isSelected = item.id === active.id;
                const tone =
                  item.category === "seguridad"
                    ? "text-[var(--ad-crimson)]"
                    : item.category === "clic"
                    ? "text-[#1f5ca8]"
                    : "text-[var(--ink)]";
                return (
                  <button
                    key={item.id}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    onClick={() => setSelectedId(item.id)}
                    className={`text-left rounded-2xl border p-4 cursor-pointer transition-all ${
                      isSelected
                        ? "bg-white border-[var(--ad-crimson)]/45 shadow-[var(--sh-sm)]"
                        : "bg-white/75 border-[var(--line)] hover:bg-white hover:border-[var(--line-2)]"
                    }`}
                  >
                    <div className="flex items-start justify-between gap-2">
                      <span className={`inline-flex size-8 items-center justify-center rounded-xl bg-[#f3f3f6] ${tone}`}>
                        <Icon className="size-4" aria-hidden="true" />
                      </span>
                      <span className="rounded-full bg-[#f1f1f5] px-2.5 py-0.5 text-[10.5px] font-medium text-[var(--muted)]">
                        {item.category === "seguridad"
                          ? "Seguridad"
                          : item.category === "clic"
                          ? "Clic"
                          : "Control"}
                      </span>
                    </div>
                    <div className="mt-3 text-[14.5px] font-semibold text-[var(--ink)]">
                      {item.gesture}
                    </div>
                    <div className="mt-0.5 text-[12.5px] font-medium text-[var(--ad-crimson-text)]">
                      {item.action}
                    </div>
                    <div className="mt-1 text-[11px] font-mono text-[var(--muted)]">
                      {item.timing}
                    </div>
                  </button>
                );
              })}
            </div>

            {/* Active detail panel */}
            <div className="rounded-[24px] bg-[#17161e] text-[#f5f5f7] border border-black/15 p-6 sm:p-7 shadow-[var(--sh-win)] flex flex-col gap-5">
              <div className="flex items-center gap-3">
                <span className="inline-flex size-11 items-center justify-center rounded-2xl bg-[#c8102e]/20 border border-[#c8102e]/40 text-[#ff8fa3]">
                  <ActiveIcon className="size-5" aria-hidden="true" />
                </span>
                <div className="min-w-0">
                  <div className="text-[11px] uppercase tracking-wider text-white/50">
                    Cómo funciona
                  </div>
                  <h3 className="m-0 text-[19px] font-semibold tracking-tight text-white">
                    {active.gesture}
                  </h3>
                </div>
              </div>

              <div className="rounded-xl bg-white/[0.06] border border-white/10 p-4">
                <div className="text-[11.5px] text-white/55">Acción resultante</div>
                <div className="mt-1 text-[15px] font-semibold text-white">
                  {active.action}
                </div>
                <div className="mt-2 inline-block rounded-full bg-white/10 px-2.5 py-0.5 text-[11px] font-mono text-white/80">
                  {active.timing}
                </div>
              </div>

              <p className="m-0 text-[13.5px] leading-relaxed text-white/75">
                {active.detail}
              </p>

              <div className="pt-3 border-t border-white/10 text-[11.5px] text-white/55 leading-relaxed">
                Cada gesto exige 3 cuadros consecutivos estables antes de dispararse, y el
                pellizco usa histéresis calibrable para evitar falsos positivos.
              </div>
            </div>
          </div>
        </Reveal>

        {/* Guarantees & honest limits */}
        <Reveal delay={0.1} className="mt-6 grid sm:grid-cols-2 lg:grid-cols-4 gap-3.5">
          {GUARANTEES.map((g) => (
            <div key={g.title} className="pro-card p-4 sm:p-5 flex flex-col gap-2">
              <span className="pro-icon-well text-[var(--ad-crimson)]">
                <g.icon className="size-4" aria-hidden="true" />
              </span>
              <h3 className="m-0 text-[14px] font-semibold text-[var(--ink)]">
                {g.title}
              </h3>
              <p className="m-0 text-[12.5px] leading-relaxed text-[var(--muted)]">
                {g.desc}
              </p>
            </div>
          ))}
        </Reveal>
      </div>
    </FrameBand>
  );
}
