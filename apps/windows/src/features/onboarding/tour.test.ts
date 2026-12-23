// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import test from "node:test";
import { clampOnboardingStep, ONBOARDING_STEPS, TOTAL_ONBOARDING_STEPS } from "./steps.ts";

test("onboarding defines exactly 6 ordered steps and clamps navigation", () => {
  assert.equal(TOTAL_ONBOARDING_STEPS, 6);
  assert.equal(ONBOARDING_STEPS.length, 6);
  assert.equal(clampOnboardingStep(-5), 0);
  assert.equal(clampOnboardingStep(0), 0);
  assert.equal(clampOnboardingStep(3.8), 3);
  assert.equal(clampOnboardingStep(99), 5);
  assert.equal(clampOnboardingStep(Number.NaN), 0);
});
