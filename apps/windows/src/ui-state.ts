// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
export type UiState = "idle" | "listening" | "thinking" | "working" | "waiting" | "paused" | "error" | "done";
export const uiLabels: Record<UiState, string> = {
  idle: "Preparado", listening: "Escuchando", thinking: "Pensando", working: "Trabajando",
  waiting: "Esperando confirmación", paused: "En pausa", error: "Error", done: "Terminado",
};
export function validUiState(value: string): value is UiState { return Object.hasOwn(uiLabels, value); }
