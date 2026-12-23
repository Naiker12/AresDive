// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import test from "node:test";
import { readFile } from "node:fs/promises";
import ts from "typescript";
const source = await readFile(new URL("../src/ui-state.ts", import.meta.url), "utf8");
const code = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext } }).outputText;
const { uiLabels, validUiState } = await import(`data:text/javascript,${encodeURIComponent(code)}`);
test("the eight lifecycle states have readable labels", () => {
  assert.equal(Object.keys(uiLabels).length, 8);
  for (const state of ["idle", "listening", "thinking", "working", "waiting", "paused", "error", "done"]) {
    assert.equal(validUiState(state), true);
    assert.ok(uiLabels[state]);
  }
  assert.equal(validUiState("constructor"), false);
  assert.equal(validUiState("unknown"), false);
});
