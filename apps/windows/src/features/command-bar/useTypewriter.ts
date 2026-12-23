// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useState } from "react";

export const TYPEWRITER_CHARS_PER_SEC = 200;

/** Pure helper: compute how many characters should be visible after `elapsedMs`. */
export function typewriterLength(
  targetLength: number,
  elapsedMs: number,
  charsPerSec = TYPEWRITER_CHARS_PER_SEC,
): number {
  if (targetLength <= 0 || elapsedMs <= 0 || charsPerSec <= 0) return 0;
  return Math.min(targetLength, Math.floor((elapsedMs / 1000) * charsPerSec));
}

/** Smooth typewriter reveal inspired by Benson's TypewriterReplyCard (~200 chars/s). */
export function useTypewriter(text: string, charsPerSec = TYPEWRITER_CHARS_PER_SEC): string {
  const [shown, setShown] = useState(text);

  useEffect(() => {
    if (!text) {
      setShown("");
      return;
    }
    const reduced =
      typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    if (reduced) {
      setShown(text);
      return;
    }
    const start = performance.now();
    let raf = 0;
    const tick = (now: number) => {
      const len = typewriterLength(text.length, now - start, charsPerSec);
      setShown(text.slice(0, len));
      if (len < text.length) {
        raf = requestAnimationFrame(tick);
      }
    };
    setShown(text.slice(0, 1));
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [text, charsPerSec]);

  return shown;
}
