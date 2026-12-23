// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
/** Semantic audio cues scaled by user preferences. Never used as the sole signal. */
export type SoundCue =
  | "listen-start"
  | "listen-end"
  | "step"
  | "confirm"
  | "done"
  | "error"
  | "stop";

type CuePattern = {
  tones: Array<{ hz: number; offsetS: number; durationS: number; type?: OscillatorType }>;
  category: "sound" | "alert";
};

const PATTERNS: Record<SoundCue, CuePattern> = {
  "listen-start": {
    tones: [{ hz: 587, offsetS: 0, durationS: 0.09, type: "sine" }],
    category: "sound",
  },
  "listen-end": {
    tones: [{ hz: 440, offsetS: 0, durationS: 0.08, type: "sine" }],
    category: "sound",
  },
  step: {
    tones: [{ hz: 523, offsetS: 0, durationS: 0.06, type: "triangle" }],
    category: "sound",
  },
  confirm: {
    tones: [
      { hz: 494, offsetS: 0, durationS: 0.08, type: "sine" },
      { hz: 659, offsetS: 0.08, durationS: 0.1, type: "sine" },
    ],
    category: "alert",
  },
  done: {
    tones: [
      { hz: 523, offsetS: 0, durationS: 0.08, type: "sine" },
      { hz: 659, offsetS: 0.08, durationS: 0.12, type: "sine" },
    ],
    category: "sound",
  },
  error: {
    tones: [
      { hz: 262, offsetS: 0, durationS: 0.1, type: "triangle" },
      { hz: 220, offsetS: 0.1, durationS: 0.14, type: "triangle" },
    ],
    category: "alert",
  },
  stop: {
    tones: [{ hz: 311, offsetS: 0, durationS: 0.1, type: "sine" }],
    category: "sound",
  },
};

export function playCue(
  cue: SoundCue,
  prefs: { sounds: boolean; alerts: boolean; volume: number },
): void {
  const pattern = PATTERNS[cue];
  if (!pattern) return;
  const enabled = pattern.category === "alert" ? prefs.alerts : prefs.sounds;
  if (!enabled || prefs.volume <= 0) return;
  if (typeof AudioContext === "undefined") return;

  const volume = Math.max(0, Math.min(1, prefs.volume / 100)) * 0.06;
  let context: AudioContext;
  try {
    context = new AudioContext();
  } catch {
    return;
  }
  const now = context.currentTime;
  const lastEnd = Math.max(...pattern.tones.map((t) => t.offsetS + t.durationS));
  pattern.tones.forEach((tone) => {
    const osc = context.createOscillator();
    const gain = context.createGain();
    osc.type = tone.type ?? "sine";
    osc.frequency.value = tone.hz;
    gain.gain.setValueAtTime(0.0001, now + tone.offsetS);
    gain.gain.linearRampToValueAtTime(volume, now + tone.offsetS + 0.01);
    gain.gain.exponentialRampToValueAtTime(
      0.0001,
      now + tone.offsetS + tone.durationS,
    );
    osc.connect(gain).connect(context.destination);
    osc.start(now + tone.offsetS);
    osc.stop(now + tone.offsetS + tone.durationS + 0.01);
  });
  window.setTimeout(() => void context.close().catch(() => undefined), Math.ceil((lastEnd + 0.1) * 1000));
}
