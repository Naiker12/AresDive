import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, m } from "motion/react";
import idleIcon from "@/assets/brand/state-idle.svg";
import listeningIcon from "@/assets/brand/state-listening.svg";
import workingIcon from "@/assets/brand/state-working.svg";
import pausedIcon from "@/assets/brand/state-paused.svg";
import { spring } from "@/motion/tokens";

export type AgentPhase =
  | "idle"
  | "listening"
  | "session"
  | "transcribing"
  | "interpreting"
  | "proposing"
  | "awaiting_confirmation"
  | "acting"
  | "verifying"
  | "done"
  | "error"
  | "stopped";

type AgentPhaseEvent = {
  phase: AgentPhase;
  detail?: string | null;
  ts: number;
};

type IconMode = "idle" | "listening" | "working" | "paused";
type Copy = { title: string; detail: string; icon: IconMode };

const icons: Record<IconMode, string> = {
  idle: idleIcon,
  listening: listeningIcon,
  working: workingIcon,
  paused: pausedIcon,
};

const phaseCopy: Record<AgentPhase, Copy> = {
  idle: { title: "AresDive", detail: "Preparado", icon: "idle" },
  listening: { title: "Escuchando", detail: "Puedes hablar", icon: "listening" },
  session: { title: "Sesión de escucha", detail: "Micrófono abierto · Esc Esc para detener", icon: "listening" },
  transcribing: { title: "Transcribiendo", detail: "Procesando tu voz", icon: "listening" },
  interpreting: { title: "Interpretando", detail: "Analizando tu petición", icon: "working" },
  proposing: { title: "Proponiendo acción", detail: "Preparando el siguiente paso", icon: "working" },
  awaiting_confirmation: { title: "Esperando confirmación", detail: "Revisa el panel de AresDive", icon: "paused" },
  acting: { title: "AresDive está trabajando", detail: "Detén la tarea con Esc dos veces", icon: "working" },
  verifying: { title: "Verificando", detail: "Comprobando el resultado", icon: "working" },
  done: { title: "Tarea terminada", detail: "Listo", icon: "idle" },
  error: { title: "Error", detail: "Revisa el panel de AresDive", icon: "paused" },
  stopped: { title: "Tarea detenida", detail: "Listo", icon: "idle" },
};

export function AgentOverlay() {
  const [phase, setPhase] = useState<AgentPhase>("idle");
  const [detailOverride, setDetailOverride] = useState<string | null>(null);
  const orbRef = useRef<HTMLSpanElement>(null);

  useEffect(() => {
    let unlistenPhase: (() => void) | undefined;
    let unlistenLevel: (() => void) | undefined;
    let mounted = true;
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    void listen<AgentPhaseEvent>("agent-phase", ({ payload }) => {
      if (payload.phase in phaseCopy) {
        setPhase(payload.phase);
        setDetailOverride(payload.detail ?? null);
        if (payload.phase !== "listening" && payload.phase !== "session" && orbRef.current) {
          orbRef.current.style.transform = "";
          orbRef.current.style.opacity = "";
        }
      }
    }).then((dispose) => {
      if (mounted) unlistenPhase = dispose;
      else dispose();
    });
    void listen<number>("mic-level", ({ payload }) => {
      if (!orbRef.current) return;
      const lvl = Math.max(0, Math.min(1, Number(payload) || 0));
      if (reducedMotion) {
        orbRef.current.style.opacity = (0.65 + lvl * 0.35).toFixed(2);
      } else {
        orbRef.current.style.transform = `scale(${(1 + lvl * 0.24).toFixed(3)})`;
        orbRef.current.style.opacity = (0.65 + lvl * 0.35).toFixed(2);
      }
    }).then((dispose) => {
      if (mounted) unlistenLevel = dispose;
      else dispose();
    });
    return () => {
      mounted = false;
      unlistenPhase?.();
      unlistenLevel?.();
    };
  }, []);

  const current = phaseCopy[phase];
  const detail = detailOverride ?? current.detail;
  return (
    <main className="agent-overlay-host">
      <section className="agent-overlay" role="status" aria-live="polite" data-phase={phase}>
        <span ref={orbRef} style={{ display: "inline-flex", willChange: "transform, opacity" }}>
          <AnimatePresence mode="wait" initial={false}>
            <m.span
              key={phase}
              className={`agent-overlay-mark ${current.icon}`}
              style={{ maskImage: `url(${icons[current.icon]})` }}
              initial={{ opacity: 0, scale: 0.84 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.94 }}
              transition={spring.snappy}
              aria-hidden="true"
            />
          </AnimatePresence>
        </span>
        <span className="agent-overlay-copy">
          <strong>{current.title}</strong>
          <span>{detail}</span>
        </span>
      </section>
    </main>
  );
}
