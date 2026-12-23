// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
export type DecisionContext = {
  confirmationId: string | null;
  consentToken: string | null;
  deadline: number;
  now: number;
};

export function decisionMatches(id: string, token: string | null, context: DecisionContext): boolean {
  if (id === "cancel-confirm" || id === "approve-confirm" || id === "approve-task") {
    return context.confirmationId !== null && token === context.confirmationId &&
      (id === "cancel-confirm" || context.now < context.deadline);
  }
  if (id === "cancel-consent" || id === "approve-consent") {
    return context.consentToken !== null && token === context.consentToken;
  }
  return false;
}
