// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
/** Logarithmic spectrum banding and framerate-independent asymmetric smoothing. */
export const VOICE_BANDS = 24;

export function bandEdges(bins: number, bands = VOICE_BANDS, minBin = 2): number[] {
  const edges: number[] = [];
  for (let i = 0; i <= bands; i++) {
    edges.push(Math.round(minBin * Math.pow(bins / minBin, i / bands)));
  }
  for (let i = 1; i < edges.length; i++) {
    if (edges[i] <= edges[i - 1]) edges[i] = edges[i - 1] + 1;
  }
  return edges;
}

export function bandLevels(spectrum: Uint8Array, edges: number[]): Float32Array {
  const out = new Float32Array(edges.length - 1);
  for (let b = 0; b < out.length; b++) {
    let sum = 0;
    let n = 0;
    const end = Math.min(edges[b + 1], spectrum.length);
    for (let k = edges[b]; k < end; k++) {
      sum += spectrum[k];
      n++;
    }
    out[b] = n ? sum / n / 255 : 0;
  }
  return out;
}

/** Fast attack, slow release; result is independent of framerate. */
export function smooth(
  prev: Float32Array,
  next: Float32Array,
  dtMs: number,
  attackMs = 60,
  releaseMs = 180,
): Float32Array {
  const dt = Math.max(0, Math.min(dtMs, 250));
  for (let i = 0; i < prev.length; i++) {
    const tau = next[i] > prev[i] ? attackMs : releaseMs;
    prev[i] += (next[i] - prev[i]) * (1 - Math.exp(-dt / tau));
  }
  return prev;
}
