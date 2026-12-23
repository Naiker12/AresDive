// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import test from "node:test";
import { typewriterLength, TYPEWRITER_CHARS_PER_SEC } from "./useTypewriter.ts";

test("typewriterLength reveals ~200 chars/sec and clamps bounds", () => {
  assert.equal(TYPEWRITER_CHARS_PER_SEC, 200);
  assert.equal(typewriterLength(50, 0), 0);
  assert.equal(typewriterLength(50, 100), 20);
  assert.equal(typewriterLength(50, 250), 50);
  assert.equal(typewriterLength(50, 1000), 50);
  assert.equal(typewriterLength(0, 500), 0);
});
