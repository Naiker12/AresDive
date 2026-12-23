// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
export const TOTAL_ONBOARDING_STEPS = 6;

export function clampOnboardingStep(step: number): number {
  if (!Number.isFinite(step)) return 0;
  return Math.max(0, Math.min(TOTAL_ONBOARDING_STEPS - 1, Math.trunc(step)));
}

export interface OnboardingStepMeta {
  id: string;
  label: string;
}

export const ONBOARDING_STEPS: readonly OnboardingStepMeta[] = [
  { id: "welcome", label: "Bienvenido" },
  { id: "provider", label: "Proveedor de IA" },
  { id: "voice", label: "Voz y micrófono" },
  { id: "privacy", label: "Privacidad y capturas" },
  { id: "gestures", label: "Gestos (opcional)" },
  { id: "ready", label: "Listo" },
];
