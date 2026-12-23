// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
/**
 * Pure finite-state machine for gesture control.
 * States: off -> idle -> active <-> dragging.
 * Safety invariant: fist (0.5s), missing hand (2s), or disable ALWAYS release buttons.
 */
export type GestureState = "off" | "idle" | "active" | "dragging";

export type RecognizedGesture =
  | "none"
  | "open_palm"
  | "fist"
  | "pointing_up"
  | "thumb_up"
  | "thumb_down"
  | "victory";

export interface GestureFrameInput {
  nowMs: number;
  handPresent: boolean;
  gesture: RecognizedGesture;
  indexPinch: boolean;
  middlePinch: boolean;
  cursor?: { x: number; y: number };
  agentBusy?: boolean;
}

export type GestureCommand =
  | { type: "move"; x: number; y: number }
  | { type: "stop" }
  | { type: "scroll"; delta: number }
  | { type: "click" }
  | { type: "double_click" }
  | { type: "right_click" }
  | { type: "drag_start" }
  | { type: "drag_end" }
  | { type: "release_all" }
  | { type: "confirm_non_sensitive" }
  | { type: "reject" }
  | { type: "start_listening" };

export interface MachineResult {
  state: GestureState;
  commands: GestureCommand[];
}

export class GestureMachine {
  private state: GestureState = "off";
  private lastHandMs = 0;
  private holdGesture: RecognizedGesture = "none";
  private holdStartMs = 0;
  private holdFired = false;
  private pinchStartMs: number | null = null;
  private lastShortClickMs = -10_000;
  private wasMiddlePinch = false;

  enable(): void {
    if (this.state === "off") this.state = "idle";
  }

  disable(): MachineResult {
    const commands: GestureCommand[] =
      this.state === "dragging" ? [{ type: "drag_end" }, { type: "release_all" }] : [{ type: "release_all" }];
    this.state = "off";
    this.resetTimers();
    return { state: this.state, commands };
  }

  currentState(): GestureState {
    return this.state;
  }

  private resetTimers(): void {
    this.holdGesture = "none";
    this.lastShortClickMs = -10_000;
    this.holdStartMs = 0;
    this.holdFired = false;
    this.pinchStartMs = null;
    this.wasMiddlePinch = false;
  }

  step(input: GestureFrameInput): MachineResult {
    if (this.state === "off") return { state: "off", commands: [] };
    const commands: GestureCommand[] = [];
    const { nowMs, handPresent, gesture, indexPinch, middlePinch, cursor, agentBusy } = input;

    if (handPresent) {
      this.lastHandMs = nowMs;
    } else if (this.state !== "idle" && nowMs - this.lastHandMs >= 2000) {
      if (this.state === "dragging") commands.push({ type: "drag_end" });
      commands.push({ type: "release_all" });
      this.state = "idle";
      this.resetTimers();
      return { state: this.state, commands };
    }

    if (!handPresent) {
      this.holdGesture = "none";
      if (this.state !== "dragging") this.pinchStartMs = null;
      return { state: this.state, commands };
    }

    if (gesture !== this.holdGesture) {
      this.holdGesture = gesture;
      this.holdStartMs = nowMs;
      this.holdFired = false;
    }
    const heldMs = nowMs - this.holdStartMs;

    // Highest priority: fist for 0.5s always stops and releases buttons, even when agent is busy.
    if (handPresent && gesture === "fist" && heldMs >= 500 && !this.holdFired) {
      this.holdFired = true;
      if (this.state === "dragging") commands.push({ type: "drag_end" });
      commands.push({ type: "release_all" });
      this.state = "idle";
      this.pinchStartMs = null;
      return { state: this.state, commands };
    }

    if (gesture === "fist") {
      if (this.state !== "dragging") this.pinchStartMs = null;
      return { state: this.state, commands };
    }
    if (agentBusy && gesture !== "thumb_up" && gesture !== "thumb_down") {
      this.pinchStartMs = null;
      if (this.state === "dragging") this.state = "idle";
      return { state: this.state, commands };
    }

    if (this.state === "idle") {
      if (handPresent && gesture === "open_palm" && heldMs >= 1000 && !this.holdFired) {
        this.holdFired = true;
        this.state = "active";
      }
      return { state: this.state, commands };
    }

    // Active / Dragging: handle hold-based confirmations & voice trigger.
    if (handPresent && gesture === "thumb_up" && heldMs >= 1000 && !this.holdFired) {
      this.holdFired = true;
      commands.push({ type: "confirm_non_sensitive" });
    } else if (handPresent && gesture === "thumb_down" && heldMs >= 700 && !this.holdFired) {
      this.holdFired = true;
      commands.push({ type: "reject" });
    } else if (handPresent && gesture === "victory" && heldMs >= 1000 && !this.holdFired) {
      this.holdFired = true;
      commands.push({ type: "start_listening" });
    }

    if (agentBusy) return { state: this.state, commands };
    if (cursor && (gesture === "pointing_up" || this.state === "dragging")) {
      commands.push({ type: "move", x: cursor.x, y: cursor.y });
    }

    if (!indexPinch && this.pinchStartMs === null && middlePinch && !this.wasMiddlePinch) {
      commands.push({ type: "right_click" });
    }
    this.wasMiddlePinch = middlePinch;

    if (indexPinch) {
      if (this.pinchStartMs === null) {
        this.pinchStartMs = nowMs;
      } else if (this.state === "active" && nowMs - this.pinchStartMs > 300) {
        this.state = "dragging";
        commands.push({ type: "drag_start" });
      }
    } else if (this.pinchStartMs !== null) {
      const duration = nowMs - this.pinchStartMs;
      this.pinchStartMs = null;
      if (this.state === "dragging") {
        this.state = "active";
        commands.push({ type: "drag_end" });
      } else if (duration < 300) {
        if (nowMs - this.lastShortClickMs < 500) {
          commands.push({ type: "double_click" });
          this.lastShortClickMs = -10_000;
        } else {
          commands.push({ type: "click" });
          this.lastShortClickMs = nowMs;
        }
      }
    }

    return { state: this.state, commands };
  }
}
