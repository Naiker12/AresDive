// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import type { Transition, Variants } from "motion/react";

export const spring = {
  snappy: { type: "spring", stiffness: 520, damping: 38, mass: 0.8 },
  smooth: { type: "spring", stiffness: 320, damping: 32, mass: 0.9 },
  gentle: { type: "spring", stiffness: 180, damping: 26, mass: 1 },
} as const;

export const fade: Record<"in" | "out", Transition> = {
  in: { duration: 0.18, ease: [0.16, 1, 0.3, 1] },
  out: { duration: 0.12, ease: [0.7, 0, 0.84, 0] },
};

export const variants: Record<"floatIn", Variants> = {
  floatIn: {
    hidden: { opacity: 0, y: 8, scale: 0.97 },
    visible: { opacity: 1, y: 0, scale: 1, transition: spring.smooth },
    exit: { opacity: 0, y: 4, scale: 0.98, transition: fade.out },
  },
};
