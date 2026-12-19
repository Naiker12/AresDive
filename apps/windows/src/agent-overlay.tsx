import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, m } from "motion/react";
import idleIcon from "@/assets/brand/state-idle.svg";
import listeningIcon from "@/assets/brand/state-listening.svg";
import workingIcon from "@/assets/brand/state-working.svg";
import pausedIcon from "@/assets/brand/state-paused.svg";
import { spring } from "@/motion/tokens";

type OverlayEvent =
  | { type: "select-window"; seconds: number }
  | { type: "confirm_request" }
  | { type: "state"; state: string }
  | { type: "error" | "client_error" | "stopped"; message?: string };

type Mode = "idle" | "listening" | "working" | "paused";
type Copy = { title: string; detail: string };

const icons: Record<Mode, string> = {
  idle: idleIcon,
  listening: listeningIcon,
  working: workingIcon,
  paused: pausedIcon,
};

const copy: Record<Mode, Copy> = {
  idle: { title: "AresDive", detail: "Preparado" },
  listening: { title: "Escuchando", detail: "Puedes hablar" },
  working: { title: "AresDive está trabajando", detail: "Detén la tarea con Esc dos veces" },
  paused: { title: "Esperando confirmación", detail: "Revisa el panel de AresDive" },
};

export function AgentOverlay() {
  const [mode, setMode] = useState<Mode>("idle");
  const [copyOverride, setCopyOverride] = useState<Copy | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let mounted = true;
    void listen<OverlayEvent>("brain-event", ({ payload }) => {
      if (payload.type === "select-window") {
        setMode("idle");
        setCopyOverride({ title: "Selecciona una ventana", detail: `Tienes ${payload.seconds} s` });
      } else if (payload.type === "confirm_request") {
        setMode("paused");
        setCopyOverride(null);
      } else if (payload.type === "state" && payload.state === "listening") {
        setMode("listening");
        setCopyOverride(null);
      } else if (payload.type === "state" && ["thinking", "working"].includes(payload.state)) {
        setMode("working");
        setCopyOverride(null);
      } else if (payload.type === "state" && payload.state === "paused") {
        setMode("paused");
        setCopyOverride(null);
      } else if (["error", "client_error", "stopped"].includes(payload.type)
        || (payload.type === "state" && payload.state === "done")) {
        setMode("idle");
        setCopyOverride(null);
      }
    }).then((dispose) => {
      if (mounted) unlisten = dispose;
      else dispose();
    });
    return () => {
      mounted = false;
      unlisten?.();
    };
  }, []);

  const text = copyOverride ?? copy[mode];
  return (
    <main className="agent-overlay-host">
      <section className="agent-overlay" role="status" aria-live="polite">
        <AnimatePresence mode="wait" initial={false}>
          <m.span
            key={mode}
            className={`agent-overlay-mark ${mode}`}
            style={{ maskImage: `url(${icons[mode]})` }}
            initial={{ opacity: 0, scale: 0.84 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.94 }}
            transition={spring.snappy}
            aria-hidden="true"
          />
        </AnimatePresence>
        <span className="agent-overlay-copy">
          <strong>{text.title}</strong>
          <span>{text.detail}</span>
        </span>
      </section>
    </main>
  );
}
