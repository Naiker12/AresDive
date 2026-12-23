// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
/** Normalized landmark helpers for MediaPipe's 21-point hand model. */
export interface Landmark {
  x: number;
  y: number;
  z?: number;
}

export const WRIST = 0;
export const THUMB_TIP = 4;
export const INDEX_MCP = 5;
export const INDEX_TIP = 8;
export const MIDDLE_TIP = 12;
export const MIDDLE_MCP = 9;
export const PINKY_MCP = 17;

export const PINCH_ENTER_THRESHOLD = 0.25;
export const PINCH_EXIT_THRESHOLD = 0.35;

export function distance(a: Landmark, b: Landmark): number {
  const dx = a.x - b.x;
  const dy = a.y - b.y;
  return Math.hypot(dx, dy);
}

/** Palm reference size for scale-invariant pinch detection. */
export function palmSize(landmarks: readonly Landmark[]): number {
  if (landmarks.length < 18) return 0;
  const wristToMiddle = distance(landmarks[WRIST], landmarks[MIDDLE_MCP]);
  const acrossPalm = distance(landmarks[INDEX_MCP], landmarks[PINKY_MCP]);
  return Math.max(0.001, (wristToMiddle + acrossPalm) / 2);
}

export function pinchRatio(
  landmarks: readonly Landmark[],
  tipA: number = THUMB_TIP,
  tipB: number = INDEX_TIP,
): number {
  const scale = palmSize(landmarks);
  if (scale <= 0 || landmarks.length <= Math.max(tipA, tipB)) return Infinity;
  return distance(landmarks[tipA], landmarks[tipB]) / scale;
}

/** Hysteresis update for thumb-index or thumb-middle pinch. */
export function updatePinchState(
  wasPinching: boolean,
  ratio: number,
  enter = PINCH_ENTER_THRESHOLD,
  exit = PINCH_EXIT_THRESHOLD,
): boolean {
  if (wasPinching) return ratio <= exit;
  return ratio < enter;
}

/** Map central 70% of mirrored camera frame into normalized [0, 1] screen coords. */
export function mapToScreen(
  nx: number,
  ny: number,
  activeFraction = 0.7,
): { x: number; y: number } {
  const margin = (1 - activeFraction) / 2;
  const mirroredX = 1 - nx;
  const clamp = (v: number) => Math.max(0, Math.min(1, v));
  return {
    x: clamp((mirroredX - margin) / activeFraction),
    y: clamp((ny - margin) / activeFraction),
  };
}
