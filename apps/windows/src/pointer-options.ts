// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
export type TrailMode = "off" | "short" | "long";
export function trailLength(mode: string | undefined, reducedMotion: boolean): number {
  if (reducedMotion || mode === "off") return 0;
  return mode === "long" ? 16 : 8;
}
export function rippleEnabled(value: string | undefined): boolean { return value !== "off"; }

export type PointerPhase = "proposed" | "confirming" | "approved" | "acting" | "done" | "rejected";
export type PointerStep = { cmd_id: string; phase: PointerPhase; click: boolean };

export function pointerTransition(current: PointerStep | null, next: PointerStep) {
  if (next.phase === "done" || next.phase === "rejected") {
    if (!current || next.cmd_id !== current.cmd_id) return "ignore";
    return next.phase === "done" && next.click && current.click && current.phase === "acting"
      ? "ripple" : "clear";
  }
  return "track";
}

// Exact solution of a critically damped spring. Avoid overshoot on slow frames.
export function advanceAxis(value: number, speed: number, goal: number, dt: number) {
  const omega = 23;
  const offset = value - goal;
  const c = speed + omega * offset;
  const decay = Math.exp(-omega * dt);
  return { value: goal + (offset + c * dt) * decay, speed: (speed - omega * c * dt) * decay };
}

export function cssTarget(rect: {x:number; y:number; w:number; h:number}, ox: number, oy: number, scale: number) {
  const x = (rect.x + rect.w / 2 - ox) / scale;
  const y = (rect.y + rect.h / 2 - oy) / scale;
  const w = Math.max(20, rect.w / scale);
  const h = Math.max(20, rect.h / scale);
  return { center: { x, y }, bounds: { x: x - w / 2, y: y - h / 2, w, h } };
}

export function driveSample(step: PointerStep | null, sample: { id: string; x: number; y: number },
  ox: number, oy: number, scale: number) {
  if (!step?.click || step.phase !== "acting" || step.cmd_id !== sample.id ||
      !Number.isFinite(sample.x) || !Number.isFinite(sample.y) || !(scale > 0)) return null;
  return { x: (sample.x - ox) / scale, y: (sample.y - oy) / scale };
}

export function isBarSettingsClick(text: string) {
  const command = text.trim().toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "")
    .replace(/[.!?]+$/, "").replace(/\s+/g, " ");
  return /^(?:haz )?clic(?:k)? en (?:la |el )?(?:configuracion|engranaje|ajustes|icono de configuracion) de (?:aresdive|la barra de aresdive)$/.test(command);
}
