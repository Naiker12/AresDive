// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import type { CSSProperties } from "react";
import { AgentMark } from "@/components/agent-mark";
import type { UiState } from "../../ui-state";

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
  idle: { rim: "#fca5a5", outer: "#c8102e", core: "#7f1d1d", glow: "rgba(200,16,46,0.22)" },
  listening: { rim: "#b8ecff", outer: "#38bdf8", core: "#0284c7", glow: "rgba(56,189,248,0.48)" },
  thinking: { rim: "#ffb3c1", outer: "#e11d48", core: "#9f1239", glow: "rgba(225,29,72,0.44)" },
  working: { rim: "#ff99ac", outer: "#c8102e", core: "#800f2f", glow: "rgba(200,16,46,0.52)" },
  confirming: { rim: "#ffe599", outer: "#f59e0b", core: "#b45309", glow: "rgba(245,158,11,0.48)" },
  paused: { rim: "#ffe599", outer: "#d97706", core: "#92400e", glow: "rgba(217,119,6,0.34)" },
  error: { rim: "#fecaca", outer: "#ef4444", core: "#991b1b", glow: "rgba(239,68,68,0.5)" },
  done: { rim: "#a7f3d0", outer: "#10b981", core: "#047857", glow: "rgba(16,185,129,0.38)" },
};

const MOOD_TO_MARK: Record<OrbMood, UiState> = {
  idle: "idle",
  listening: "listening",
  thinking: "thinking",
  working: "working",
  confirming: "waiting",
  paused: "paused",
  error: "error",
  done: "done",
};

/**
 * Animated AresDive logo badge inspired by Benson's StatusPillWindow.cs:
 * keeps the real AresDive AgentMark at the center with a rotating luminous ring (9s)
 * and subtle breathing (1.5s) ONLY while active (0% animation when idle/done).
 */
export function LuminousOrb({ mood, size = 24 }: { mood: OrbMood; size?: number }) {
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
      <span className="ad-orb-ring" />
      <span className="ad-orb-logo">
        <AgentMark state={MOOD_TO_MARK[mood]} />
      </span>
    </span>
  );
}
