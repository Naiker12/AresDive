// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import ts from "typescript";

const require = createRequire(import.meta.url);
const flush = () => new Promise(resolve => setImmediate(resolve));

// Exercise the real component callbacks with controlled hardware, IPC and clocks.
function harness() {
  const slots = [], timers = new Map(), events = {}, calls = [];
  let index, effects, frame, ended, stopped = 0;
  const react = {
    useRef(initial) { return slots[index++] ??= { current: initial }; },
    useState(initial) {
      const slot = react.useRef(initial);
      return [slot.current, value => { slot.current = value; }];
    },
    useEffect(fn, deps) {
      const slot = react.useRef(null);
      if (slot.current && deps.every((v,i) => v === slot.current.deps[i])) return;
      effects.push(() => {
        slot.current?.cleanup?.();
        slot.current = { deps, cleanup: fn() };
      });
    }
  };
  const render = (component, props) => {
    index = 0;
    effects = [];
    const result = component(props);
    effects.forEach(run => run());
    return result;
  };
  const window = {
    setTimeout(fn, ms) { timers.set(fn, ms); return fn; },
    clearTimeout(fn) { timers.delete(fn); },
    matchMedia: () => ({ matches: false })
  };
  const track = { stop() { stopped++; }, addEventListener(_, handler) { ended = handler; } };
  const stream = {getAudioTracks: () => [track], getTracks: () => [track]};
  const mediaDevices = {getUserMedia: async () => stream};
  class MediaRecorder {
    static isTypeSupported() { return true; }
    start() { this.state = "recording"; }
    stop() { this.state = "inactive"; queueMicrotask(() => this.onstop()); }
  }
  class AudioContext {
    async resume() {}
    async close() {}
    createMediaStreamSource() { return {connect() {}}; }
    createAnalyser() {
      return { frequencyBinCount: 128, getByteTimeDomainData(data) { data.fill(160); }, getByteFrequencyData() {} };
    }
  }
  const core = {async invoke(name, args) { calls.push([name, args]); return null; }};
  const modules = {
    react, "@tauri-apps/api/core": core,
    "@tauri-apps/api/event": { async listen(id, fn) { events[id] = fn; return () => {}; } },
    "./notice.css": {}, "react-i18next": { useTranslation: () => ({t: x => x}) }
  };
  function load(file) {
    const source = readFileSync(new URL("../src/" + file, import.meta.url), "utf8");
    const code = ts.transpileModule(source, {fileName: file, compilerOptions: {
      target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX
    }}).outputText;
    const env = {exports: {}, require: name => modules[name] ?? require(name), window,
      navigator: {mediaDevices}, MediaRecorder, AudioContext, clearTimeout: window.clearTimeout,
      requestAnimationFrame: fn => { frame = fn; return 1; }, cancelAnimationFrame() {}};
    Function(...Object.keys(env), code)(...Object.values(env));
    return env.exports;
  }
  modules["./voice-meter"] = load("voice-meter.ts");
  const errors = [], texts = [];
  const {useVoice} = load("use-voice.ts");
  const voice = () => render(useVoice, {meter:{current:null},profile:{sensitivity:50},
    onPartial() {},onError: e => errors.push(e),onText: text => texts.push(text)});
  return {voice, load, render, events, calls, timers, core, errors, texts, mediaDevices,
    sample: () => frame(), disconnect: () => ended(), stopped: () => stopped,
    expire(ms) {
      const entry = [...timers].find(([, delay]) => ms === delay);
      assert.ok(entry, "missing timer " + ms);
      timers.delete(entry[0]);
      entry[0]();
    }};
}

test("late microphone permission cannot start a cancelled recording", async () => {
  const h = harness();
  const open = h.mediaDevices.getUserMedia;
  let release;
  h.mediaDevices.getUserMedia = () => new Promise(resolve => { release = resolve; });
  h.voice().toggle();
  await flush();
  assert.equal(h.voice().phase, "requesting");
  h.expire(12000);
  release(await open());
  await flush();
  assert.equal(h.voice().phase, "idle");
  assert.equal(h.stopped(), 1);
  assert.deepEqual(h.errors, ["La voz tardó demasiado."]);
});

test("silence allows retry and a disconnected microphone stops recording", async () => {
  const h = harness();
  h.voice().toggle();
  await flush();
  assert.equal(h.voice().phase, "recording");
  h.voice().toggle();
  await flush();
  assert.match(h.errors[0], /No detecté voz/);
  h.voice().toggle();
  await flush();
  h.disconnect();
  await flush();
  assert.equal(h.voice().phase, "idle");
  assert.equal(h.errors[1], "Micrófono desconectado.");
  assert.ok(!h.calls.some(([name]) => name === "transcribe_audio"));
});

test("slow transcription never submits its late result", async () => {
  const h = harness();
  let resolve;
  h.core.invoke = async name => name === "transcribe_audio" ? new Promise(done => { resolve = done; }) : null;
  h.voice().toggle();
  await flush();
  for (let i = 0; i < 6; i++) h.sample();
  h.voice().toggle();
  await flush();
  assert.equal(h.voice().phase, "transcribing");
  h.expire(30000);
  resolve("abre el bloc de notas");
  await flush();
  assert.equal(h.voice().phase, "idle");
  assert.deepEqual(h.errors, ["La voz tardó demasiado."]);
  assert.deepEqual(h.texts, []);
});

test("notice hover pauses dismissal and retry targets the current error", async () => {
  const h = harness();
  const {Notice} = h.load("notice.tsx");
  h.render(Notice);
  await flush();
  const info = {kind:"info", text:"Listo", duration_ms:2500};
  h.events["notice:show"]({payload:info});
  const pill = h.render(Notice);
  pill.props.onMouseEnter();
  assert.equal(h.timers.size, 0);
  pill.props.onMouseLeave();
  h.expire(2500);
  assert.deepEqual(h.calls.at(-1), ["notice_action",{id:"close",expected:info}]);
  const error = {kind:"error", text:"Sin voz", action:"retry-voice", duration_ms:0};
  h.events["notice:show"]({payload:error});
  const alert = h.render(Notice);
  assert.equal(alert.props.role, "alert");
  assert.equal(h.timers.size, 0);
  alert.props.children.at(-1).props.onClick();
  assert.deepEqual(h.calls.at(-1),["notice_action",{id:"retry-voice",expected:error}]);
  h.events["notice:clear"]();
  assert.equal(h.render(Notice), null);
});
