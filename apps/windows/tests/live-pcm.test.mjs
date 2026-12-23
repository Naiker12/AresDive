// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { test } from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";
import { readFileSync } from "node:fs";

test("live microphone streams 100ms PCM16 packets across rendering boundaries", () => {
  const sent = [];
  let processor;
  vm.runInNewContext(readFileSync(new URL("../public/live-pcm.js", import.meta.url), "utf8"), {
    AudioWorkletProcessor: class { port = { postMessage: data => sent.push(new Int16Array(data)) }; },
    registerProcessor: (name, Ctor) => { assert.equal(name, "live-pcm"); processor = new Ctor(); },
  });
  processor.process([]);
  for (let i = 0; i < 25; i++) processor.process([[new Float32Array(128).fill(i ? 1.1 : -1.2)]]);
  assert.equal(sent.length, 2);
  assert.equal(sent[0].byteLength, 3200);
  assert.equal(sent[0][0], -32768);
  assert.equal(sent[1][1599], 32767);
});
