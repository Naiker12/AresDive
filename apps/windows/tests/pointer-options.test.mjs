// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import test from "node:test";
import { readFile } from "node:fs/promises";
import ts from "typescript";
const source = await readFile(new URL("../src/pointer-options.ts", import.meta.url), "utf8");
const code = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext } }).outputText;
const { isBarSettingsClick, driveSample, trailLength, rippleEnabled, pointerTransition, advanceAxis, cssTarget } = await import(`data:text/javascript,${encodeURIComponent(code)}`);
test("trail length respects the selected mode and reduced motion", () => {
  assert.equal(trailLength("off", false), 0);
  assert.equal(trailLength("short", false), 8);
  assert.equal(trailLength("long", false), 16);
  assert.equal(trailLength("long", true), 0);
  assert.equal(trailLength(undefined, false), 8);
});
test("click ripples can be disabled without changing their default", () => {
  assert.equal(rippleEnabled("off"), false);
  assert.equal(rippleEnabled("on"), true);
  assert.equal(rippleEnabled(undefined), true);
});

test("only completion of the active click produces a wave", () => {
  const click = { cmd_id: "a", phase: "acting", click: true };
  const done = { ...click, phase: "done" };
  assert.equal(pointerTransition(click, done), "ripple");
  assert.equal(pointerTransition(click, click), "track");
  assert.equal(pointerTransition(click, { ...done, phase: "rejected" }), "clear");
  assert.equal(pointerTransition({ ...click, phase: "confirming" }, done), "clear");
  assert.equal(pointerTransition({ ...click, click: false }, { ...done, click: false }), "clear");
  assert.equal(pointerTransition(click, { ...done, cmd_id: "old" }), "ignore");
  assert.equal(pointerTransition(null, done), "ignore");
});

test("virtual desktop origin and scale preserve the exact center of a small target", () => {
  const { center, bounds } = cssTarget({ x: -1773, y: -153, w: 6, h: 6 }, -1920, -300, 1.5);
  assert.deepEqual(center, { x: 100, y: 100 });
  assert.deepEqual(bounds, { x: 90, y: 90, w: 20, h: 20 });
});

test("cursor converges without overshoot at 20, 60 and 120 fps", () => {
  for (const fps of [20, 60, 120]) {
    let state = { value: 0, speed: 0 };
    for (let i = 0; i < fps; i++) {
      const next = advanceAxis(state.value, state.speed, 1000, 1 / fps);
      assert.ok(next.value >= state.value && next.value <= 1000);
      state = next;
    }
    assert.ok(1000 - state.value < 0.01);
  }
});

test("only trace the active Drive click and preserve the physical hot spot", () => {
  const step = { cmd_id: "click1", phase: "acting", click: true };
  const sample = { id: "click1", x: -1620, y: 150 };
  const convert = s => driveSample(s, sample, -1920, -300, 1.5);
  assert.deepEqual(convert(step), { x: 200, y: 300 });
  for (const phase of ["confirming", "proposed", "done", "rejected"]) {
    assert.equal(convert({...step, phase}), null);
  }
  assert.equal(convert(null), null);
  assert.equal(convert({...step, cmd_id: "other"}), null);
  assert.equal(convert({...step, click: false}), null);
});

test("local gear activation requires AresDive as the exact target", () => {
  assert.ok(isBarSettingsClick("Haz clic en configuración de AresDive."));
  assert.ok(isBarSettingsClick("clic en el engranaje de AresDive"));
  assert.ok(!isBarSettingsClick("haz clic en configuración de Chrome"));
  assert.ok(!isBarSettingsClick("haz clic en configuración de AresDive y borra todo"));
});
