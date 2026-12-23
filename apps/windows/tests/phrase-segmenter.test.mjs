// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import test from "node:test";
import { readFile } from "node:fs/promises";
import ts from "typescript";

async function loadTs(relPath) {
  const source = await readFile(new URL(relPath, import.meta.url), "utf8");
  const code = ts.transpileModule(source, {
    compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  return import(`data:text/javascript,${encodeURIComponent(code)}`);
}

const {
  SAMPLE_RATE,
  DEFAULT_FRAME_SAMPLES,
  MAX_WAV_BYTES,
  PhraseSegmenter,
  clampSilenceMs,
  sensitivityToGate,
} = await loadTs("../src/phrase-segmenter.ts");

const {
  classifySessionControl,
  routeSessionPhrase,
  PhraseQueue,
  SessionQuota,
} = await loadTs("../src/listen-rules.ts");

function toneFrame(amplitude, samples = DEFAULT_FRAME_SAMPLES, freq = 440, phaseOffset = 0) {
  const frame = new Int16Array(samples);
  for (let i = 0; i < samples; i++) {
    const t = (phaseOffset + i) / SAMPLE_RATE;
    frame[i] = Math.round(Math.sin(2 * Math.PI * freq * t) * amplitude * 32767);
  }
  return frame;
}

function silenceFrame(samples = DEFAULT_FRAME_SAMPLES) {
  return new Int16Array(samples);
}

test("pure silence never produces a phrase", () => {
  const seg = new PhraseSegmenter({ enterThreshold: sensitivityToGate(50) });
  for (let i = 0; i < 200; i++) {
    assert.equal(seg.pushFrame(silenceFrame()), null);
  }
  assert.equal(seg.isCapturing, false);
  assert.equal(seg.flush(), null);
});

test("short noise burst below startFrames or minDuration is discarded", () => {
  const seg = new PhraseSegmenter({
    enterThreshold: 0.02,
    startFrames: 5,
    minDurationMs: 400,
    preAudioMs: 0,
    silenceMs: 700,
  });
  // Only 3 loud frames (< 5 startFrames)
  for (let i = 0; i < 3; i++) assert.equal(seg.pushFrame(toneFrame(0.2)), null);
  assert.equal(seg.isCapturing, false);
  // 5 loud frames (100 ms) followed by 700 ms silence — Wait: with 0 pre-audio total is 800 ms,
  // so test minDurationMs larger than captured phrase:
  const strictSeg = new PhraseSegmenter({
    enterThreshold: 0.02,
    startFrames: 5,
    minDurationMs: 1200,
    preAudioMs: 0,
    silenceMs: 700,
  });
  for (let i = 0; i < 5; i++) assert.equal(strictSeg.pushFrame(toneFrame(0.2)), null);
  assert.equal(strictSeg.isCapturing, true);
  for (let i = 0; i < 40; i++) assert.equal(strictSeg.pushFrame(silenceFrame()), null);
  assert.equal(strictSeg.isCapturing, false);
});

test("short phrase preserves 300 ms pre-audio and outputs valid 16 kHz mono WAV", () => {
  const seg = new PhraseSegmenter({
    enterThreshold: 0.02,
    startFrames: 5,
    preAudioMs: 300,
    silenceMs: 800,
    minDurationMs: 400,
  });

  // Push 20 silent frames (400 ms) to populate pre-audio ring buffer (300 ms = 15 frames).
  for (let i = 0; i < 20; i++) seg.pushFrame(silenceFrame());
  // Tag the very last pre-audio frame with a small below-threshold marker.
  const marker = toneFrame(0.005);
  assert.equal(seg.pushFrame(marker), null);

  // 25 voiced frames (500 ms)
  for (let i = 0; i < 25; i++) assert.equal(seg.pushFrame(toneFrame(0.2)), null);
  assert.equal(seg.isCapturing, true);

  // 40 silent frames (800 ms) should close the phrase.
  let phrase = null;
  for (let i = 0; i < 45 && !phrase; i++) {
    phrase = seg.pushFrame(silenceFrame());
  }
  assert.ok(phrase, "expected phrase to close after silence");
  assert.equal(phrase.reason, "silence");
  assert.equal(phrase.sampleRate, 16000);
  // Pre-audio (300 ms) + voice (500 ms) + silence (800 ms) = ~1600 ms
  assert.ok(phrase.durationMs >= 1500 && phrase.durationMs <= 1700, `unexpected duration ${phrase.durationMs}`);
  assert.ok(phrase.wav.byteLength <= MAX_WAV_BYTES);

  const view = new DataView(phrase.wav.buffer, phrase.wav.byteOffset, phrase.wav.byteLength);
  const riff = String.fromCharCode(...phrase.wav.slice(0, 4));
  const wave = String.fromCharCode(...phrase.wav.slice(8, 12));
  assert.equal(riff, "RIFF");
  assert.equal(wave, "WAVE");
  assert.equal(view.getUint16(20, true), 1); // PCM
  assert.equal(view.getUint16(22, true), 1); // mono
  assert.equal(view.getUint32(24, true), 16000);
  assert.equal(view.getUint16(34, true), 16);
  assert.equal(view.getUint32(40, true), phrase.samples * 2);

  // Verify pre-audio was preserved (non-zero marker sample appears before main tone).
  let nonZeroBeforeMain = false;
  for (let i = 44; i < 44 + 15 * DEFAULT_FRAME_SAMPLES * 2; i += 2) {
    if (view.getInt16(i, true) !== 0) {
      nonZeroBeforeMain = true;
      break;
    }
  }
  assert.equal(nonZeroBeforeMain, true, "expected pre-audio buffer samples to be included");
});

test("internal pause shorter than silenceMs and hysteresis keep phrase intact", () => {
  const seg = new PhraseSegmenter({
    enterThreshold: 0.04,
    hysteresis: 0.7, // exit threshold = 0.028
    startFrames: 5,
    preAudioMs: 100,
    silenceMs: 1200,
  });

  for (let i = 0; i < 10; i++) seg.pushFrame(toneFrame(0.2));
  // Pause of 500 ms (25 silent frames < 60 frames)
  for (let i = 0; i < 25; i++) assert.equal(seg.pushFrame(silenceFrame()), null);
  // Soft syllable between exit (0.028) and enter (0.04) resets silence counter.
  for (let i = 0; i < 5; i++) assert.equal(seg.pushFrame(toneFrame(0.05)), null);
  // Another 500 ms pause still shouldn't split.
  for (let i = 0; i < 25; i++) assert.equal(seg.pushFrame(silenceFrame()), null);
  assert.equal(seg.isCapturing, true);

  // Now full 1200 ms silence closes it as a single phrase.
  let phrase = null;
  for (let i = 0; i < 65 && !phrase; i++) phrase = seg.pushFrame(silenceFrame());
  assert.ok(phrase);
  assert.equal(phrase.reason, "silence");
});

test("long continuous speech splits at 20 s max duration and stays <= 2 MB", () => {
  const seg = new PhraseSegmenter({
    enterThreshold: 0.02,
    startFrames: 5,
    preAudioMs: 300,
    silenceMs: 1200,
    maxDurationMs: 20_000,
  });

  let phrase = null;
  for (let i = 0; i < 1100 && !phrase; i++) {
    phrase = seg.pushFrame(toneFrame(0.2));
  }
  assert.ok(phrase, "expected max_duration split");
  assert.equal(phrase.reason, "max_duration");
  assert.equal(phrase.durationMs, 20_000);
  assert.ok(phrase.wav.byteLength <= MAX_WAV_BYTES);
  assert.equal(seg.isCapturing, false);
});

test("clampSilenceMs enforces 700..2000 ms", () => {
  assert.equal(clampSilenceMs(100), 700);
  assert.equal(clampSilenceMs(1200), 1200);
  assert.equal(clampSilenceMs(5000), 2000);
  assert.equal(clampSilenceMs(Number.NaN), 1200);
});

test("phrase queue holds at most 3 items", () => {
  const q = new PhraseQueue(3);
  assert.deepEqual(q.enqueue("a"), { accepted: true, dropped: false });
  assert.deepEqual(q.enqueue("b"), { accepted: true, dropped: false });
  assert.deepEqual(q.enqueue("c"), { accepted: true, dropped: false });
  assert.deepEqual(q.enqueue("d"), { accepted: false, dropped: true });
  assert.equal(q.length, 3);
  assert.equal(q.dequeue(), "a");
  assert.equal(q.dequeue(), "b");
  assert.equal(q.dequeue(), "c");
  assert.equal(q.dequeue(), undefined);
});

test("session routing never approves confirmations by voice and honors control words", () => {
  assert.equal(classifySessionControl("detente"), "stop");
  assert.equal(classifySessionControl("¡Pausa!"), "pause");
  assert.equal(classifySessionControl("Cancela."), "cancel");
  assert.equal(classifySessionControl("sí aprueba la acción"), null);

  // Idle: normal submission
  assert.deepEqual(
    routeSessionPhrase("abre el bloc de notas", {
      busy: false,
      confirmationPending: false,
      consentPending: false,
      speaking: false,
    }),
    { action: "submit", text: "abre el bloc de notas" },
  );

  // Active task: only short control commands pass
  assert.deepEqual(
    routeSessionPhrase("abre otra ventana", {
      busy: true,
      confirmationPending: false,
      consentPending: false,
      speaking: false,
    }),
    { action: "ignore", reason: "busy" },
  );
  assert.deepEqual(
    routeSessionPhrase("Detente", {
      busy: true,
      confirmationPending: false,
      consentPending: false,
      speaking: false,
    }),
    { action: "control", command: "stop" },
  );

  // Confirmation pending: "sí" / "dale" / "aprueba" MUST be ignored
  for (const attempt of ["sí", "si, adelante", "aprueba", "confirmar"]) {
    assert.deepEqual(
      routeSessionPhrase(attempt, {
        busy: true,
        confirmationPending: true,
        consentPending: false,
        speaking: false,
      }),
      { action: "ignore", reason: "confirm_only_manual" },
    );
  }
  assert.deepEqual(
    routeSessionPhrase("cancela", {
      busy: true,
      confirmationPending: true,
      consentPending: false,
      speaking: false,
    }),
    { action: "control", command: "cancel" },
  );

  // TTS speaking: ignore everything to avoid self-triggering
  assert.deepEqual(
    routeSessionPhrase("para", {
      busy: false,
      confirmationPending: false,
      consentPending: false,
      speaking: true,
    }),
    { action: "ignore", reason: "speaking" },
  );
});

test("session quota enforces per-minute and total-duration limits", () => {
  const start = 1_000_000;
  const quota = new SessionQuota(3, 10, start);
  assert.equal(quota.record(start + 100).allowed, true);
  assert.equal(quota.record(start + 200).allowed, true);
  const third = quota.record(start + 300);
  assert.equal(third.allowed, true);
  assert.equal(third.phrasesLastMinute, 3);
  const fourth = quota.record(start + 400);
  assert.equal(fourth.allowed, false);
  assert.equal(fourth.reason, "max_per_min");
  // After 61 seconds the sliding window resets.
  assert.equal(quota.check(start + 61_000).allowed, true);
  // After 10 minutes session duration limit hits.
  const expired = quota.check(start + 10 * 60_000);
  assert.equal(expired.allowed, false);
  assert.equal(expired.reason, "max_duration");
});
