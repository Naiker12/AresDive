// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import test from "node:test";
import { readFile } from "node:fs/promises";
import ts from "typescript";
const source = await readFile(new URL("../src/human-notice.ts", import.meta.url), "utf8");
const code = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext } }).outputText;
const { voiceSummary, noticeFor, knownNoticeCodes } = await import(`data:text/javascript,${encodeURIComponent(code)}`);
test("known errors give concise and actionable messages", () => {
  for (const code of knownNoticeCodes) {
    const notice = noticeFor(code, "detalle");
    assert.ok([...notice.short].length <= 40, code);
    assert.ok(notice.full && notice.nextStep, code);
    assert.notEqual(notice.action, "retry-voice");
  }
});
test("unknown errors retain their details in activity", () => {
  const notice = noticeFor("new-code", "Mensaje original");
  assert.equal(notice.full, "Mensaje original");
  assert.ok(notice.short && notice.nextStep);
});

test("provider errors distinguish credentials, quota and timeouts", () => {
  assert.equal(noticeFor("provider_error", "HTTP 401").short, "La clave fue rechazada");
  assert.equal(noticeFor("provider_error", "HTTP 429 rate limit").short, "Límite de cuota alcanzado");
  assert.equal(noticeFor("provider_error", "request timed out").short, "El proveedor tardó demasiado");
  assert.equal(noticeFor("provider_error", "unknown issue").short, "Error del proveedor");
});

test("voice notices distinguish capture errors from transcription delays", () => {
  assert.equal(voiceSummary("NotAllowedError"), "Sin permiso de micrófono");
  assert.equal(voiceSummary("NotFoundError"), "Sin micrófono conectado");
  assert.equal(voiceSummary("NotReadableError"), "Micrófono ocupado");
  assert.equal(voiceSummary("No detecté voz"), "No se oyó tu voz");
  assert.equal(voiceSummary("Transcripción: timeout"), "La voz tardó demasiado");
});
