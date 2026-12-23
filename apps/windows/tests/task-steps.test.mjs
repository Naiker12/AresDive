// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import test from "node:test";
import { readFile } from "node:fs/promises";
import ts from "typescript";
const source = await readFile(new URL("../src/task-steps.ts", import.meta.url), "utf8");
const code = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext } }).outputText;
const { updateTarget, updateResult, stepDescription } = await import(`data:text/javascript,${encodeURIComponent(code)}`);
test("target updates and results affect only their command", () => {
  const steps = [{ id: "a", line: "click 20 40", status: "pending" }, { id: "b", line: "type 1 hello", status: "pending" }];
  const running = updateTarget(steps, "a", "acting", "Buscar");
  assert.equal(running[0].status, "running");
  assert.equal(stepDescription(running[0]), "Hacer clic · Buscar");
  assert.equal(running[1].status, "pending");
  const finished = updateResult(running, "a", true);
  assert.equal(finished[0].status, "done");
  assert.equal(updateTarget(finished, "b", "rejected")[1].status, "failed");
  assert.equal(steps[0].status, "pending");
});
