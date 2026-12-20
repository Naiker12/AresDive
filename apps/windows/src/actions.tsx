import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Button } from "@/components/ui/button";
import type { ConfirmRequest } from "../../../packages/protocol/message";
import { stepDescription, type TaskStep } from "./task-steps";
import "./actions.css";

type Snapshot = {
  activity: string; notice: string; transcript: string; steps: TaskStep[];
  confirmation: ConfirmRequest | null; remaining: number; consent: { provider: string; endpoint: string } | null; consentToken: string;
  setup: { tab: "voice" | "models"; title: string; message: string } | null; clipboard: string | null; clipboardToken: string;
  busy: boolean; paused: boolean; speaking: boolean; mode: string; provider: string; model: string; executable: string; elapsedMs: number;
};
type Update = [number, Snapshot | null];
export function Actions() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const revision = useRef(0);
  const cancel = useRef<HTMLButtonElement>(null);
  const request = (id: string, token?: string) => { void invoke("actions_request", { id, token: token ?? null }); };
  useEffect(() => {
    let active = true; let dispose: (() => void) | undefined;
    const apply = ([version, value]: Update) => { if (active && version > revision.current) { revision.current = version; setSnapshot(value); } };
    void listen<Update>("actions:snapshot", ({ payload }) => apply(payload)).then(unlisten => {
      if (!active) { unlisten(); return; }
      dispose = unlisten;
      void invoke<Update>("actions_ready").then(apply);
    });
    return () => { active = false; dispose?.(); };
  }, []);
  useEffect(() => { if (snapshot?.confirmation || snapshot?.consent) cancel.current?.focus(); }, [snapshot?.confirmation?.id, snapshot?.consentToken]);
  if (!snapshot) return null;
  const s = snapshot;
  const token = s.confirmation?.id;
  const modeLabel = ({ "dictate": "Dictado", "dry-run": "Ensayo", "background": "Segundo plano", "drive": "Teclado y ratón" } as Record<string, string>)[s.mode] ?? s.mode;
  return <main className="actions-window" aria-label="Actividad de AresDive" onKeyDown={e => {
    if (e.key === "Escape") { e.preventDefault(); if (s.confirmation) request("cancel-confirm", token); else if (s.consent) request("cancel-consent", s.consentToken); else request("close"); }
  }}>
    <header><div><strong>{s.activity || "Actividad"}</strong><small>{s.executable || "AresDive"} · {modeLabel} {s.provider && `· ${s.provider}${s.model ? ` · ${s.model}` : ""}`}</small></div><button aria-label="Cerrar actividad" onClick={() => request("close")}>×</button></header>
    <div className="actions-body">
      <p role="status">{s.notice || "Habla para iniciar una tarea."}{s.busy && s.elapsedMs > 0 ? ` · ${(s.elapsedMs / 1000).toFixed(1)} s` : ""}</p>
      {s.transcript && <blockquote><strong>Tu petición</strong><p>{s.transcript}</p></blockquote>}
      {s.steps.length > 0 && <ol className="actions-steps" aria-label="Pasos de la tarea">{s.steps.map(step => <li key={step.id} data-status={step.status}>
        <span className="step-icon" aria-hidden="true">{{ pending: "○", running: "◌", done: "✓", failed: "×" }[step.status]}</span>
        <span><strong>{stepDescription(step)}</strong><small>{{ pending: "Pendiente", running: "En curso", done: "Completado", failed: "Falló" }[step.status]}</small><code>{step.line}</code></span>
      </li>)}</ol>}
      {s.setup && <section className="actions-decision" role="alert"><strong>{s.setup.title}</strong><p>{s.setup.message}</p><div><Button variant="outline" onClick={() => request("dismiss-setup")}>Cerrar</Button><Button onClick={() => request("open-setup")}>Configurar {s.setup.tab === "voice" ? "voz" : "modelo"}</Button></div></section>}
      {s.clipboard && !s.busy && !s.confirmation && <section className="actions-decision"><strong>Texto del portapapeles</strong><p className="actions-clipboard">{s.clipboard.slice(0, 320)}{s.clipboard.length > 320 ? "…" : ""}</p><div><Button variant="outline" onClick={() => request("discard-clipboard", s.clipboardToken)}>Descartar</Button><Button onClick={() => request("submit-clipboard", s.clipboardToken)}>Analizar texto</Button></div></section>}
      {s.consent && <section className="actions-decision" aria-label="Consentimiento de datos remotos"><strong>Envío externo · {s.consent.provider}</strong><p>Este proveedor no es local. Se enviará tu petición transcrita{s.mode !== "dry-run" ? " y nombres saneados de controles" : ""}{s.consent.endpoint ? ` a ${s.consent.endpoint}` : ""}. Puedes revocar este permiso en Configuración → Privacidad.</p><div><Button ref={cancel} variant="outline" onClick={() => request("cancel-consent", s.consentToken)}>Cancelar</Button><Button onClick={() => request("approve-consent", s.consentToken)}>Permitir este proveedor</Button></div></section>}
      {s.confirmation && <section className="actions-decision" aria-label="Confirmación requerida"><strong>Revisa esta acción · {s.confirmation.risk}</strong><p>{s.confirmation.reason}</p><code>{s.confirmation.action}</code><p>Destino: {s.confirmation.target.app ?? s.confirmation.target.device} · {s.remaining} s para responder</p><div><Button ref={cancel} variant="outline" onClick={() => request("cancel-confirm", token)}>Cancelar</Button><Button disabled={s.remaining <= 0} onClick={() => request("approve-confirm", token)}>Aprobar acción</Button><Button variant="secondary" disabled={s.remaining <= 0} onClick={() => request("approve-task", token)}>Aprobar esta tarea</Button></div></section>}
      {s.speaking && <Button variant="outline" onClick={() => request("stop-speech")}>Detener voz</Button>}
      {s.busy && <div className="actions-controls"><Button variant="outline" onClick={() => request("pause")}>{s.paused ? "Reanudar" : "Pausar"}</Button><Button variant="outline" onClick={() => request("stop")}>Detener tarea</Button></div>}
    </div>
  </main>;
}
