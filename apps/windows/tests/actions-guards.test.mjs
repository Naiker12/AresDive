// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import test from "node:test";
import { readFile } from "node:fs/promises";
import ts from "typescript";

const source = await readFile(new URL("../src/actions-guards.ts", import.meta.url), "utf8");
const compiled = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext } }).outputText;
const { decisionMatches } = await import(`data:text/javascript,${encodeURIComponent(compiled)}`);
const current = { confirmationId: "request-2", consentToken: "7", deadline: 1000, now: 999 };

test("approval is tied to the current request and expires", () => {
  assert.equal(decisionMatches("approve-confirm", "request-2", current), true);
  assert.equal(decisionMatches("approve-task", "request-1", current), false);
  assert.equal(decisionMatches("approve-confirm", "request-2", { ...current, now: 1000 }), false);
  assert.equal(decisionMatches("cancel-confirm", "request-2", { ...current, now: 1000 }), true);
});
test("consent requires the current prompt and rejects unrelated actions", () => {
  assert.equal(decisionMatches("approve-consent", "7", current), true);
  assert.equal(decisionMatches("approve-consent", "6", current), false);
  assert.equal(decisionMatches("approve-consent", "7", { ...current, consentToken: null }), false);
  assert.equal(decisionMatches("run-command", "7", current), false);
});
