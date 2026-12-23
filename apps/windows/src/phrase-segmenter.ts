// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
/**
 * Pure, testable continuous phrase segmenter for hands-free listening mode.
 * Operates on 16 kHz mono PCM16 frames (zero DOM / Web Audio dependencies).
 */

export const SAMPLE_RATE = 16_000;
export const DEFAULT_FRAME_SAMPLES = 320; // 20 ms at 16 kHz
export const MAX_WAV_BYTES = 2 * 1024 * 1024; // Must match Rust transcribe_audio limit.

export type SegmenterOptions = {
  sampleRate?: number;
  /** RMS threshold to enter speech capture (typically derived from sensitivity). */
  enterThreshold: number;
  /** Exit threshold multiplier relative to enterThreshold (hysteresis). */
  hysteresis?: number;
  /** Minimum consecutive voiced frames required to start a phrase. */
  startFrames?: number;
  /** Audio kept from before speech onset so the first syllable is preserved. */
  preAudioMs?: number;
  /** Trailing silence required to close a phrase (clamped to 700..2000 ms). */
  silenceMs?: number;
  /** Shorter phrases are discarded as clicks, knocks, or coughs. */
  minDurationMs?: number;
  /** Maximum duration of a single phrase (capped to stay <= 2 MB WAV). */
  maxDurationMs?: number;
};

export type SegmentedPhrase = {
  wav: Uint8Array;
  durationMs: number;
  samples: number;
  sampleRate: number;
  reason: "silence" | "max_duration" | "flush";
};

export function sensitivityToGate(sensitivity: number): number {
  const clamped = Math.max(0, Math.min(100, sensitivity));
  return 0.008 * 2 ** ((50 - clamped) / 20);
}

export function clampSilenceMs(silenceMs: number): number {
  if (!Number.isFinite(silenceMs)) return 1200;
  return Math.max(700, Math.min(2000, Math.round(silenceMs)));
}

export function rmsFromPcm16(frame: Int16Array): number {
  if (frame.length === 0) return 0;
  let sum = 0;
  for (let i = 0; i < frame.length; i++) {
    const sample = frame[i] / 32768;
    sum += sample * sample;
  }
  return Math.sqrt(sum / frame.length);
}

/** Encode mono 16-bit PCM chunks into a standard RIFF/WAVE binary buffer. */
export function encodeWav16Mono(
  chunks: readonly Int16Array[],
  sampleRate = SAMPLE_RATE,
): Uint8Array {
  let totalSamples = 0;
  for (const chunk of chunks) totalSamples += chunk.length;
  const dataBytes = totalSamples * 2;
  const out = new Uint8Array(44 + dataBytes);
  const view = new DataView(out.buffer);

  const writeAscii = (offset: number, text: string) => {
    for (let i = 0; i < text.length; i++) out[offset + i] = text.charCodeAt(i);
  };

  writeAscii(0, "RIFF");
  view.setUint32(4, 36 + dataBytes, true);
  writeAscii(8, "WAVE");
  writeAscii(12, "fmt ");
  view.setUint32(16, 16, true); // PCM fmt chunk size
  view.setUint16(20, 1, true); // AudioFormat = 1 (PCM)
  view.setUint16(22, 1, true); // NumChannels = 1 (mono)
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate * 2, true); // ByteRate = sampleRate * channels * 2
  view.setUint16(32, 2, true); // BlockAlign
  view.setUint16(34, 16, true); // BitsPerSample
  writeAscii(36, "data");
  view.setUint32(40, dataBytes, true);

  let offset = 44;
  for (const chunk of chunks) {
    for (let i = 0; i < chunk.length; i++) {
      view.setInt16(offset, chunk[i], true);
      offset += 2;
    }
  }
  return out;
}

export class PhraseSegmenter {
  private readonly sampleRate: number;
  private enterThreshold: number;
  private readonly hysteresis: number;
  private readonly startFrames: number;
  private readonly preAudioSamples: number;
  private silenceSamples: number;
  private readonly minSamples: number;
  private readonly maxSamples: number;

  private preBuffer: Int16Array[] = [];
  private preSamples = 0;
  private pendingOnset: Int16Array[] = [];
  private phraseChunks: Int16Array[] = [];
  private phraseSamples = 0;
  private voicedRun = 0;
  private silentSamples = 0;
  private capturing = false;
  private lastRms = 0;

  constructor(options: SegmenterOptions) {
    this.sampleRate = options.sampleRate ?? SAMPLE_RATE;
    this.enterThreshold = Math.max(0.0005, options.enterThreshold);
    this.hysteresis = Math.max(0.2, Math.min(0.95, options.hysteresis ?? 0.7));
    this.startFrames = Math.max(1, Math.round(options.startFrames ?? 5));
    const preMs = Math.max(0, options.preAudioMs ?? 300);
    this.preAudioSamples = Math.round((this.sampleRate * preMs) / 1000);
    this.silenceSamples = Math.round(
      (this.sampleRate * clampSilenceMs(options.silenceMs ?? 1200)) / 1000,
    );
    this.minSamples = Math.round(
      (this.sampleRate * Math.max(100, options.minDurationMs ?? 400)) / 1000,
    );
    const maxFromBytes = Math.floor((MAX_WAV_BYTES - 44) / 2);
    const maxFromMs = Math.round(
      (this.sampleRate * Math.max(1000, options.maxDurationMs ?? 20_000)) / 1000,
    );
    this.maxSamples = Math.min(maxFromMs, maxFromBytes);
  }

  updateConfig(enterThreshold: number, silenceMs: number): void {
    this.enterThreshold = Math.max(0.0005, enterThreshold);
    this.silenceSamples = Math.round(
      (this.sampleRate * clampSilenceMs(silenceMs)) / 1000,
    );
  }

  get isCapturing(): boolean {
    return this.capturing;
  }

  get currentRms(): number {
    return this.lastRms;
  }

  /** Clear all buffered audio and zero out sample arrays in place. */
  reset(): void {
    for (const c of this.preBuffer) c.fill(0);
    for (const c of this.pendingOnset) c.fill(0);
    for (const c of this.phraseChunks) c.fill(0);
    this.preBuffer = [];
    this.preSamples = 0;
    this.pendingOnset = [];
    this.phraseChunks = [];
    this.phraseSamples = 0;
    this.voicedRun = 0;
    this.silentSamples = 0;
    this.capturing = false;
    this.lastRms = 0;
  }

  private pushPre(frame: Int16Array): void {
    if (this.preAudioSamples <= 0) return;
    this.preBuffer.push(frame);
    this.preSamples += frame.length;
    while (this.preSamples > this.preAudioSamples && this.preBuffer.length > 1) {
      const oldest = this.preBuffer.shift()!;
      this.preSamples -= oldest.length;
      oldest.fill(0);
    }
  }

  private finalize(reason: SegmentedPhrase["reason"]): SegmentedPhrase | null {
    const chunks = this.phraseChunks;
    const samples = this.phraseSamples;
    this.phraseChunks = [];
    this.phraseSamples = 0;
    this.voicedRun = 0;
    this.silentSamples = 0;
    this.capturing = false;

    if (samples < this.minSamples) {
      for (const c of chunks) c.fill(0);
      return null;
    }

    const wav = encodeWav16Mono(chunks, this.sampleRate);
    for (const c of chunks) c.fill(0);
    return {
      wav,
      durationMs: Math.round((samples / this.sampleRate) * 1000),
      samples,
      sampleRate: this.sampleRate,
      reason,
    };
  }

  /** Feed one mono PCM16 frame; returns a finished WAV phrase when a boundary is hit. */
  pushFrame(input: Int16Array): SegmentedPhrase | null {
    if (input.length === 0) return null;
    const frame = input.slice();
    const rms = rmsFromPcm16(frame);
    this.lastRms = rms;

    if (!this.capturing) {
      if (rms >= this.enterThreshold) {
        this.voicedRun++;
        this.pendingOnset.push(frame);
        if (this.voicedRun >= this.startFrames) {
          this.capturing = true;
          this.silentSamples = 0;
          this.phraseChunks = [];
          this.phraseSamples = 0;
          for (const pre of this.preBuffer) {
            this.phraseChunks.push(pre);
            this.phraseSamples += pre.length;
          }
          this.preBuffer = [];
          this.preSamples = 0;
          for (const onset of this.pendingOnset) {
            this.phraseChunks.push(onset);
            this.phraseSamples += onset.length;
          }
          this.pendingOnset = [];
          if (this.phraseSamples >= this.maxSamples) {
            return this.finalize("max_duration");
          }
        }
      } else {
        if (this.pendingOnset.length > 0) {
          for (const onset of this.pendingOnset) this.pushPre(onset);
          this.pendingOnset = [];
        }
        this.voicedRun = 0;
        this.pushPre(frame);
      }
      return null;
    }

    // Active capture: hysteresis lowers the exit threshold to avoid cutting natural pauses.
    const exitThreshold = this.enterThreshold * this.hysteresis;
    this.phraseChunks.push(frame);
    this.phraseSamples += frame.length;

    if (rms >= exitThreshold) {
      this.silentSamples = 0;
    } else {
      this.silentSamples += frame.length;
    }

    if (this.phraseSamples >= this.maxSamples) {
      return this.finalize("max_duration");
    }
    if (this.silentSamples >= this.silenceSamples) {
      return this.finalize("silence");
    }
    return null;
  }

  /** Flush any in-progress phrase (e.g., when the user stops the session manually). */
  flush(): SegmentedPhrase | null {
    if (!this.capturing) {
      this.reset();
      return null;
    }
    return this.finalize("flush");
  }
}
