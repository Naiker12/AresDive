// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
/**
 * Pure state-routing, queueing, and quota rules for hands-free session mode.
 * Security invariant: voice input can NEVER approve a confirmation prompt.
 */

export type ControlCommand = "stop" | "pause" | "cancel";

export type SessionRouteState = {
  busy: boolean;
  confirmationPending: boolean;
  consentPending: boolean;
  speaking: boolean;
};

export type SessionRouteDecision =
  | { action: "submit"; text: string }
  | { action: "control"; command: ControlCommand }
  | { action: "ignore"; reason: "empty" | "busy" | "confirm_only_manual" | "consent_pending" | "speaking" };

const STOP_WORDS = new Set([
  "para",
  "stop",
  "detente",
  "detén",
  "deten",
  "alto",
  "basta",
  "para ya",
  "detente ya",
  "parar",
  "detener",
]);

const CANCEL_WORDS = new Set([
  "cancela",
  "cancelar",
  "cancel",
  "no",
  "rechaza",
  "rechazar",
  "olvídalo",
  "olvidalo",
]);

const PAUSE_WORDS = new Set([
  "pausa",
  "pausar",
  "pause",
  "espera",
]);

function normalizeCommand(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[.,!¡?¿;:]+/g, "")
    .replace(/\s+/g, " ");
}

/** Match only very short explicit control utterances (<= 3 words). */
export function classifySessionControl(text: string): ControlCommand | null {
  const norm = normalizeCommand(text);
  if (!norm || norm.split(" ").length > 3) return null;
  if (STOP_WORDS.has(norm)) return "stop";
  if (PAUSE_WORDS.has(norm)) return "pause";
  if (CANCEL_WORDS.has(norm)) return "cancel";
  return null;
}

/**
 * Decide what to do with a recognized phrase in session mode.
 * Approving confirmations by voice is forbidden by design.
 */
export function routeSessionPhrase(
  rawText: string,
  state: SessionRouteState,
): SessionRouteDecision {
  const text = rawText.trim();
  if (!text) return { action: "ignore", reason: "empty" };

  if (state.speaking) {
    return { action: "ignore", reason: "speaking" };
  }

  if (state.consentPending) {
    const cmd = classifySessionControl(text);
    if (cmd === "stop" || cmd === "cancel") return { action: "control", command: cmd };
    return { action: "ignore", reason: "consent_pending" };
  }

  if (state.confirmationPending) {
    const cmd = classifySessionControl(text);
    if (cmd === "stop" || cmd === "cancel") return { action: "control", command: cmd };
    return { action: "ignore", reason: "confirm_only_manual" };
  }

  if (state.busy) {
    const cmd = classifySessionControl(text);
    if (cmd) return { action: "control", command: cmd };
    return { action: "ignore", reason: "busy" };
  }

  return { action: "submit", text };
}

/** Bounded FIFO queue for segmented phrases awaiting transcription (max 3). */
export class PhraseQueue<T> {
  private readonly items: T[] = [];
  private readonly maxItems: number;

  constructor(maxItems = 3) {
    this.maxItems = Math.max(1, Math.floor(maxItems));
  }

  get length(): number {
    return this.items.length;
  }

  enqueue(item: T): { accepted: boolean; dropped: boolean } {
    if (this.items.length >= this.maxItems) {
      return { accepted: false, dropped: true };
    }
    this.items.push(item);
    return { accepted: true, dropped: false };
  }

  dequeue(): T | undefined {
    return this.items.shift();
  }

  clear(onDrop?: (item: T) => void): void {
    while (this.items.length > 0) {
      const item = this.items.shift()!;
      onDrop?.(item);
    }
  }
}

export type QuotaCheckResult = {
  allowed: boolean;
  reason?: "max_per_min" | "max_duration";
  warning?: "near_per_min" | "near_duration";
  phrasesLastMinute: number;
  elapsedMinutes: number;
};

/** Enforces per-minute phrase count and maximum session duration limits. */
export class SessionQuota {
  private timestamps: number[] = [];
  private readonly startedAt: number;
  private maxPhrasesPerMin: number;
  private maxMinutes: number;

  constructor(
    maxPhrasesPerMin = 30,
    maxMinutes = 60,
    startedAt = Date.now(),
  ) {
    this.maxPhrasesPerMin = Math.max(1, Math.floor(maxPhrasesPerMin));
    this.maxMinutes = Math.max(1, Math.floor(maxMinutes));
    this.startedAt = startedAt;
  }

  updateLimits(maxPhrasesPerMin: number, maxMinutes: number): void {
    this.maxPhrasesPerMin = Math.max(1, Math.floor(maxPhrasesPerMin));
    this.maxMinutes = Math.max(1, Math.floor(maxMinutes));
  }

  private prune(now: number): void {
    const cutoff = now - 60_000;
    this.timestamps = this.timestamps.filter((t) => t > cutoff);
  }

  check(now = Date.now()): QuotaCheckResult {
    this.prune(now);
    const elapsedMinutes = Math.max(0, (now - this.startedAt) / 60_000);
    const count = this.timestamps.length;

    if (elapsedMinutes >= this.maxMinutes) {
      return {
        allowed: false,
        reason: "max_duration",
        phrasesLastMinute: count,
        elapsedMinutes,
      };
    }
    if (count >= this.maxPhrasesPerMin) {
      return {
        allowed: false,
        reason: "max_per_min",
        phrasesLastMinute: count,
        elapsedMinutes,
      };
    }

    let warning: QuotaCheckResult["warning"];
    if (this.maxMinutes - elapsedMinutes <= Math.min(5, this.maxMinutes * 0.1)) {
      warning = "near_duration";
    } else if (count >= Math.ceil(this.maxPhrasesPerMin * 0.85)) {
      warning = "near_per_min";
    }

    return {
      allowed: true,
      warning,
      phrasesLastMinute: count,
      elapsedMinutes,
    };
  }

  record(now = Date.now()): QuotaCheckResult {
    const result = this.check(now);
    if (result.allowed) {
      this.timestamps.push(now);
      return {
        ...result,
        phrasesLastMinute: this.timestamps.length,
      };
    }
    return result;
  }
}
