// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useRef, useState, type CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ConfirmRequest } from "../../../packages/protocol/message";
import "./confirmation.css";

type Anchor = { id: string; label: string | null };
type Snapshot = { confirmation: ConfirmRequest | null; remaining: number };
type Update = [number, Snapshot | null];

export function Confirmation() {
  const [anchor, setAnchor] = useState<Anchor | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const revision = useRef(0);
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    let active = true; let anchorRevision = 0; const dispose: Array<() => void> = [];
    const apply = ([version, value]: Update) => { if (active && version > revision.current) { revision.current = version; setSnapshot(value); } };
    void Promise.all([
      listen<Update>("actions:snapshot", ({ payload }) => apply(payload)),
      listen<Anchor>("confirmation:show", ({ payload }) => { anchorRevision++; setAnchor(payload); }),
      listen("confirmation:clear", () => { anchorRevision++; setAnchor(null); }),
    ]).then(async unlisten => {
      if (!active) { unlisten.forEach(fn => fn()); return; }
      dispose.push(...unlisten);
      const observedRevision = anchorRevision;
      const [current, saved] = await Promise.all([invoke<Anchor | null>("confirmation_ready"), invoke<Update>("actions_ready")]);
      if (active) { if (anchorRevision === observedRevision) setAnchor(current); apply(saved); }
    }).catch(() => undefined);
    return () => { active = false; dispose.forEach(fn => fn()); };
  }, []);
  const confirmation = snapshot?.confirmation;
  useEffect(() => { if (anchor && confirmation?.id === anchor.id) cancel.current?.focus(); }, [anchor?.id, confirmation?.id]);
  if (!anchor || !confirmation || confirmation.id !== anchor.id || !snapshot) return null;
  const remaining = snapshot.remaining;
  const total = Math.max(1, confirmation.timeout_s);
  const progress = Math.max(0, Math.min(1, remaining / total));
  const send = (id: "cancel-confirm" | "approve-confirm") => { void invoke("actions_request", { id, token: confirmation.id }); };
  return <main className="anchored-confirmation" role="alertdialog" aria-labelledby="confirm-title" aria-describedby="confirm-description" onKeyDown={e => { if (e.key === "Escape") { e.preventDefault(); send("cancel-confirm"); } }}>
    <div className="confirm-companion" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M4.5 3.5L19.5 11.2L12.6 13.1L9.9 20L4.5 3.5Z"/></svg></div>
    <div className="confirm-pill">
      <div className="confirm-count" style={{ "--count-progress": `${progress * 100}%` } as CSSProperties} aria-label={`${remaining} segundos restantes`}><span>{remaining}</span></div>
      <div className="confirm-copy"><strong id="confirm-title">{anchor.label ? `Acción en ${anchor.label}` : "Revisar acción"}</strong><span id="confirm-description">{confirmation.reason} · {confirmation.risk}</span><code title={confirmation.action}>{confirmation.action}</code></div>
      <button ref={cancel} type="button" onClick={() => send("cancel-confirm")}>Cancelar</button>
      <button type="button" className="confirm-approve" disabled={remaining <= 0} onClick={() => send("approve-confirm")}>Aprobar</button>
    </div>
  </main>;
}
