// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
/**
 * One Euro Filter for low-latency smoothing of hand landmark coordinates.
 * Reference: Casiez, Roussel, Vogel (CHI 2012).
 */
export class OneEuroFilter {
  private prevX: number | null = null;
  private prevDx = 0;
  private prevT: number | null = null;
  private readonly minCutoff: number;
  private readonly beta: number;
  private readonly dCutoff: number;

  constructor(minCutoff = 1.2, beta = 0.02, dCutoff = 1.0) {
    this.minCutoff = minCutoff;
    this.beta = beta;
    this.dCutoff = dCutoff;
  }

  reset(): void {
    this.prevX = null;
    this.prevDx = 0;
    this.prevT = null;
  }

  private alpha(cutoff: number, dt: number): number {
    const tau = 1 / (2 * Math.PI * cutoff);
    return 1 / (1 + tau / dt);
  }

  filter(value: number, timestampMs: number): number {
    if (this.prevX === null || this.prevT === null) {
      this.prevX = value;
      this.prevT = timestampMs;
      this.prevDx = 0;
      return value;
    }
    const dt = Math.max(0.001, (timestampMs - this.prevT) / 1000);
    const dx = (value - this.prevX) / dt;
    const aD = this.alpha(this.dCutoff, dt);
    const edx = aD * dx + (1 - aD) * this.prevDx;
    const cutoff = this.minCutoff + this.beta * Math.abs(edx);
    const a = this.alpha(cutoff, dt);
    const filtered = a * value + (1 - a) * this.prevX;
    this.prevX = filtered;
    this.prevDx = edx;
    this.prevT = timestampMs;
    return filtered;
  }
}
