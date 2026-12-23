// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { OneEuroFilter } from "./filter";
import { mapToScreen, pinchRatio, updatePinchState, type Landmark } from "./landmarks";
import { GestureMachine, type RecognizedGesture } from "./machine";

const labels: Record<string, RecognizedGesture> = {
  Open_Palm: "open_palm", Closed_Fist: "fist", Pointing_Up: "pointing_up",
  Thumb_Up: "thumb_up", Thumb_Down: "thumb_down", Victory: "victory",
};

function stable<T>(initial: T) {
  let last = initial, current = initial, count = 0;
  return (value: T) => {
    count = value === last ? count + 1 : 1;
    last = value;
    if (count >= 3) current = value;
    return current;
  };
}

export function createMapper(zone: number, threshold: number) {
  const machine = new GestureMachine();
  machine.enable();
  const x = new OneEuroFilter(4, 6), y = new OneEuroFilter(4, 6);
  const label = stable<RecognizedGesture>("none");
  const index = stable(false), middle = stable(false);
  let pinched = false, secondary = false;
  let scrollY: number | undefined, scrolling = false;
  return (points: Landmark[], category: string, nowMs: number, agentBusy: boolean) => {
    const handPresent = points.length === 21;
    const raw = labels[category] ?? "none";
    const gesture = label(raw);
    const pinch = (previous: boolean, tip: number) =>
      updatePinchState(previous, pinchRatio(points, 4, tip), threshold, threshold + 0.1);
    pinched = pinch(pinched, 8);
    secondary = pinch(secondary, 12);
    const indexPinch = index(pinched), middlePinch = middle(secondary);
    const cursor = handPresent ? mapToScreen(x.filter(points[8].x, nowMs), y.filter(points[8].y, nowMs), zone) : undefined;
    if (!handPresent) { x.reset(); y.reset(); }
    let delta = 0;
    if (cursor && gesture === "victory" && machine.currentState() === "active" && !agentBusy) {
      scrollY ??= cursor.y;
      delta = Math.trunc((scrollY - cursor.y) / 0.055);
      if (delta) { scrollY = cursor.y; scrolling = true; }
    } else { scrollY = undefined; scrolling = false; }
    const result = machine.step({
      nowMs, handPresent, agentBusy, cursor,
      gesture: scrolling ? "none" : gesture,
      indexPinch: raw === "fist" ? false : indexPinch,
      middlePinch: raw === "fist" ? false : middlePinch,
    });
    if (gesture === "fist" && result.commands.some(c => c.type === "release_all")) {
      result.commands.push({ type: "stop" });
    }
    if (delta) result.commands.push({ type: "scroll", delta });
    if (raw === "fist") result.commands = result.commands.filter(c =>
      ["drag_end", "release_all", "stop"].includes(c.type));
    return result;
  };
}
