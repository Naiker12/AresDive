// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
/**
 * Secret-filtered 30-entry command history inspired by Benson's StatusPillWindow.cs (MIT).
 */
export const MAX_HISTORY_ENTRIES = 30;

const SECRET_PATTERN =
  /(sk-[A-Za-z0-9_-]{12,}|AIza[0-9A-Za-z_-]{20,}|ghp_[A-Za-z0-9]{20,}|Bearer\s+[A-Za-z0-9._-]{16,}|\b(?:password|contraseña|api[_ -]?key|secret)\s*[:=]\s*\S+)/i;

export function containsSecret(text: string): boolean {
  return SECRET_PATTERN.test(text);
}

export function pushHistory(history: readonly string[], raw: string): string[] {
  const trimmed = raw.trim();
  if (!trimmed || containsSecret(trimmed)) return [...history];
  if (history.length > 0 && history[history.length - 1] === trimmed) return [...history];
  const next = [...history, trimmed];
  return next.length > MAX_HISTORY_ENTRIES ? next.slice(next.length - MAX_HISTORY_ENTRIES) : next;
}

export interface HistoryNavResult {
  index: number | null;
  value: string;
  draft: string;
}

export function navigateHistoryUp(
  history: readonly string[],
  currentIndex: number | null,
  currentText: string,
  savedDraft: string,
): HistoryNavResult {
  if (history.length === 0) return { index: null, value: currentText, draft: savedDraft };
  if (currentIndex !== null) {
    const next = Math.max(0, currentIndex - 1);
    return { index: next, value: history[next], draft: savedDraft };
  }
  const last = history.length - 1;
  return { index: last, value: history[last], draft: currentText };
}

export function navigateHistoryDown(
  history: readonly string[],
  currentIndex: number | null,
  currentText: string,
  savedDraft: string,
): HistoryNavResult {
  if (currentIndex === null) return { index: null, value: currentText, draft: savedDraft };
  if (currentIndex + 1 < history.length) {
    const next = currentIndex + 1;
    return { index: next, value: history[next], draft: savedDraft };
  }
  return { index: null, value: savedDraft, draft: "" };
}
