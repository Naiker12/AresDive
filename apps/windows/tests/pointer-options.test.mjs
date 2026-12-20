import assert from "node:assert/strict";
import test from "node:test";
import { readFile } from "node:fs/promises";
import ts from "typescript";
const source = await readFile(new URL("../src/pointer-options.ts", import.meta.url), "utf8");
const code = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext } }).outputText;
const { trailLength, rippleEnabled } = await import(`data:text/javascript,${encodeURIComponent(code)}`);
test("trail length respects the selected mode and reduced motion", () => {
  assert.equal(trailLength("off", false), 0);
  assert.equal(trailLength("short", false), 8);
  assert.equal(trailLength("long", false), 16);
  assert.equal(trailLength("long", true), 0);
  assert.equal(trailLength(undefined, false), 8);
});
test("click ripples can be disabled without changing their default", () => {
  assert.equal(rippleEnabled("off"), false);
  assert.equal(rippleEnabled("on"), true);
  assert.equal(rippleEnabled(undefined), true);
});
