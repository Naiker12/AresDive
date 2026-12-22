import type { CSSProperties } from "react";

export type OrbMood =
  | "idle"
  | "listening"
  | "thinking"
  | "working"
  | "confirming"
  | "paused"
  | "error"
  | "done";

const PALETTES: Record<OrbMood, { rim: string; outer: string; core: string; glow: string }> = {
  idle: { rim: "#e2e8f0", outer: "#64748b", core: "#334155", glow: "rgba(148,163,184,0.22)" },
  listening: { rim: "#b8ecff", outer: "#38bdf8", core: "#0284c7", glow: "rgba(56,189,248,0.45)" },
  thinking: { rim: "#ffb3c1", outer: "#e11d48", core: "#9f1239", glow: "rgba(225,29,72,0.42)" },
  working: { rim: "#ff99ac", outer: "#c8102e", core: "#800f2f", glow: "rgba(200,16,46,0.48)" },
  confirming: { rim: "#ffe599", outer: "#f59e0b", core: "#b45309", glow: "rgba(245,158,11,0.45)" },
  paused: { rim: "#ffe599", outer: "#d97706", core: "#92400e", glow: "rgba(217,119,6,0.32)" },
  error: { rim: "#fecaca", outer: "#ef4444", core: "#991b1b", glow: "rgba(239,68,68,0.48)" },
  done: { rim: "#a7f3d0", outer: "#10b981", core: "#047857", glow: "rgba(16,185,129,0.35)" },
};

const LOBE_ANGLES = [0, 72, 144, 216, 288];

/**
 * 5-lobe luminous glass orb inspired by Benson's StatusPillWindow.cs (MIT).
 * Rotates over 9s and breathes over 1.5s only while active (0% animation when idle/done).
 */
export function LuminousOrb({ mood, size = 22 }: { mood: OrbMood; size?: number }) {
  const palette = PALETTES[mood] ?? PALETTES.idle;
  const active = mood === "listening" || mood === "thinking" || mood === "working" || mood === "confirming";
  const style = {
    width: size,
    height: size,
    "--orb-rim": palette.rim,
    "--orb-outer": palette.outer,
    "--orb-core": palette.core,
    "--orb-glow": palette.glow,
  } as CSSProperties;

  return (
    <span
      className="ad-orb"
      data-mood={mood}
      data-active={active ? "true" : "false"}
      style={style}
      aria-hidden="true"
    >
      <span className="ad-orb-glow" />
      <span className="ad-orb-lobes">
        {LOBE_ANGLES.map((deg) => (
          <span
            key={deg}
            className="ad-orb-lobe"
            style={{ transform: `rotate(${deg}deg) translateY(-22%)` }}
          />
        ))}
      </span>
      <span className="ad-orb-core" />
    </span>
  );
}
