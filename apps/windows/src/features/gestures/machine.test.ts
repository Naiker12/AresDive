// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import test from "node:test";
import { OneEuroFilter } from "./filter.ts";
import { mapToScreen, updatePinchState } from "./landmarks.ts";
import { GestureMachine } from "./machine.ts";

test("OneEuroFilter smooths step input without NaN", () => {
  const f = new OneEuroFilter();
  assert.equal(f.filter(0, 0), 0);
  const y1 = f.filter(1, 16);
  const y2 = f.filter(1, 32);
  assert.ok(y1 > 0 && y1 < 1);
  assert.ok(y2 > y1 && y2 <= 1);
});

test("pinch hysteresis enters below 0.25 and exits above 0.35", () => {
  assert.equal(updatePinchState(false, 0.26), false);
  assert.equal(updatePinchState(false, 0.24), true);
  assert.equal(updatePinchState(true, 0.30), true);
  assert.equal(updatePinchState(true, 0.36), false);
});

test("mapToScreen mirrors X and clamps outside active zone", () => {
  const center = mapToScreen(0.5, 0.5, 0.7);
  assert.ok(Math.abs(center.x - 0.5) < 1e-6);
  assert.ok(Math.abs(center.y - 0.5) < 1e-6);
  assert.equal(mapToScreen(0, 0, 0.7).x, 1);
  assert.equal(mapToScreen(1, 1, 0.7).x, 0);
});

test("GestureMachine activates on palm, drags, and releases on fist or missing hand", () => {
  const m = new GestureMachine();
  m.enable();
  assert.equal(m.currentState(), "idle");

  m.step({ nowMs: 0, handPresent: true, gesture: "open_palm", indexPinch: false, middlePinch: false });
  const act = m.step({ nowMs: 1000, handPresent: true, gesture: "open_palm", indexPinch: false, middlePinch: false });
  assert.equal(act.state, "active");

  // Short pinch -> click, second short pinch within 500ms -> double_click
  m.step({ nowMs: 1100, handPresent: true, gesture: "pointing_up", indexPinch: true, middlePinch: false });
  const clickRes = m.step({ nowMs: 1200, handPresent: true, gesture: "pointing_up", indexPinch: false, middlePinch: false });
  assert.deepEqual(clickRes.commands, [{ type: "click" }]);
  m.step({ nowMs: 1300, handPresent: true, gesture: "pointing_up", indexPinch: true, middlePinch: false });
  const dblRes = m.step({ nowMs: 1400, handPresent: true, gesture: "pointing_up", indexPinch: false, middlePinch: false });
  assert.deepEqual(dblRes.commands, [{ type: "double_click" }]);

  // Sustained pinch -> dragging, fist even while agentBusy -> drag_end + release_all + idle
  m.step({ nowMs: 2000, handPresent: true, gesture: "pointing_up", indexPinch: true, middlePinch: false });
  const dragStart = m.step({ nowMs: 2350, handPresent: true, gesture: "pointing_up", indexPinch: true, middlePinch: false });
  assert.equal(dragStart.state, "dragging");
  assert.deepEqual(dragStart.commands, [{ type: "drag_start" }]);

  m.step({ nowMs: 2400, handPresent: true, gesture: "fist", indexPinch: true, middlePinch: false, agentBusy: true });
  const fistStop = m.step({ nowMs: 2950, handPresent: true, gesture: "fist", indexPinch: true, middlePinch: false, agentBusy: true });
  assert.equal(fistStop.state, "idle");
  assert.deepEqual(fistStop.commands, [{ type: "drag_end" }, { type: "release_all" }]);
});

test("a lost hand cancels short pinches and releases a drag after two seconds", () => {
  const m = new GestureMachine();
  m.enable();
  const step = (nowMs: number, indexPinch = false, handPresent = true) =>
    m.step({ nowMs, handPresent, gesture: nowMs <= 1000 ? "open_palm" : "none", indexPinch, middlePinch: false });
  step(0);
  step(1000);
  step(1100, true);
  assert.deepEqual(step(1150, false, false).commands, []);
  assert.deepEqual(step(1200).commands, []);
  step(1300, true);
  assert.equal(step(1700, true).state, "dragging");
  assert.deepEqual(step(3700, false, false), {
    state: "idle", commands: [{ type: "drag_end" }, { type: "release_all" }],
  });
});
