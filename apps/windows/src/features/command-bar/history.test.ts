// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import test from "node:test";
import {
  containsSecret,
  MAX_HISTORY_ENTRIES,
  navigateHistoryDown,
  navigateHistoryUp,
  pushHistory,
} from "./history.ts";

test("pushHistory filters secrets, deduplicates tail, and caps at 30", () => {
  assert.equal(containsSecret("sk-1234567890abcdef"), true);
  assert.equal(containsSecret("abre el bloc de notas"), false);

  let h: string[] = [];
  h = pushHistory(h, "abre youtube");
  h = pushHistory(h, "abre youtube");
  h = pushHistory(h, "usa sk-1234567890abcdef");
  h = pushHistory(h, "password=supersecret");
  assert.deepEqual(h, ["abre youtube"]);

  for (let i = 0; i < 40; i++) h = pushHistory(h, `cmd ${i}`);
  assert.equal(h.length, MAX_HISTORY_ENTRIES);
  assert.equal(h[h.length - 1], "cmd 39");
});

test("history navigation restores draft when stepping back down", () => {
  const h = ["primero", "segundo"];
  const up1 = navigateHistoryUp(h, null, "borrador", "");
  assert.deepEqual(up1, { index: 1, value: "segundo", draft: "borrador" });
  const up2 = navigateHistoryUp(h, up1.index, up1.value, up1.draft);
  assert.deepEqual(up2, { index: 0, value: "primero", draft: "borrador" });
  const dn1 = navigateHistoryDown(h, up2.index, up2.value, up2.draft);
  assert.deepEqual(dn1, { index: 1, value: "segundo", draft: "borrador" });
  const dn2 = navigateHistoryDown(h, dn1.index, dn1.value, dn1.draft);
  assert.deepEqual(dn2, { index: null, value: "borrador", draft: "" });
});
