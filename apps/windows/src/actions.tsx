// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { Pin, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { ConfirmRequest } from "../../../packages/protocol/message";
import { stepDescription, type TaskStep } from "./task-steps";
import { useTypewriter } from "./features/command-bar/useTypewriter";
import "./actions.css";

export type ProviderHealthState = "connected" | "untested" | "slow" | "down" | "unconfigured" | "local";

export type ProviderStatusInfo = {
  state: ProviderHealthState;
  label: string;
  latencyMs?: number | null;
  fallbackActive?: boolean;
  fallbackFrom?: string | null;
};

type Snapshot = {
  activity: string;
  notice: string;
  transcript: string;
  steps: TaskStep[];
  confirmation: ConfirmRequest | null;
  remaining: number;
  consent: { provider: string; endpoint: string } | null;
  consentToken: string;
  setup: { tab: "voice" | "models"; title: string; message: string } | null;
  clipboard: string | null;
  clipboardToken: string;
  busy: boolean;
  paused: boolean;
  speaking: boolean;
  mode: string;
  provider: string;
  model: string;
  executable: string;
  elapsedMs: number;
  providerStatus?: ProviderStatusInfo;
};
type Update = [number, Snapshot | null];

export function Actions() {
  const { t } = useTranslation();
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [pinned, setPinned] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const revision = useRef(0);
  const cancel = useRef<HTMLButtonElement>(null);
  const rootRef = useRef<HTMLElement>(null);
  const lastHeight = useRef(0);
  const autoClose = useRef<number | undefined>(undefined);
  const wasBusy = useRef(false);

  const request = (id: string, token?: string) => {
    setActionError(null);
    void invoke("actions_request", { id, token: token ?? null }).catch((err) => {
      setActionError(String(err));
    });
  };

  useEffect(() => {
    let active = true;
    let dispose: (() => void) | undefined;
    const apply = ([version, value]: Update) => {
      if (active && version > revision.current) {
        revision.current = version;
        setSnapshot(value);
      }
    };
    void listen<Update>("actions:snapshot", ({ payload }) => apply(payload)).then((unlisten) => {
      if (!active) {
        unlisten();
        return;
      }
      dispose = unlisten;
      void invoke<Update>("actions_ready").then(apply);
    });
    return () => {
      active = false;
      dispose?.();
    };
  }, []);

  useEffect(() => {
    if ((snapshot?.confirmation || snapshot?.consent) && document.hasFocus()) cancel.current?.focus();
  }, [snapshot?.confirmation?.id, snapshot?.consentToken]);
  useEffect(() => {
    if (!snapshot?.confirmation && !snapshot?.consent) return;
    const focusDecision = () => requestAnimationFrame(() => cancel.current?.focus());
    window.addEventListener("focus", focusDecision);
    return () => window.removeEventListener("focus", focusDecision);
  }, [snapshot?.confirmation?.id, snapshot?.consentToken]);

  // Dynamic height fit to content (110..=380 px)
  useEffect(() => {
    const el = rootRef.current;
    if (!el || !snapshot) return;
    const measure = () => {
      const header = el.querySelector("header")?.getBoundingClientRect().height ?? 48;
      const body = el.querySelector(".actions-body")?.scrollHeight ?? 80;
      const target = Math.max(110, Math.min(380, Math.ceil(header + body + 18)));
      if (Math.abs(target - lastHeight.current) >= 4) {
        lastHeight.current = target;
        void invoke("actions_resize", { width: 390, height: target });
      }
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [snapshot]);

  // Auto-close 5s after task completes if not pinned, not hovered, and no decision pending
  useEffect(() => {
    window.clearTimeout(autoClose.current);
    if (!snapshot) return;
    const hasDecision = Boolean(
      snapshot.confirmation || snapshot.consent || snapshot.setup || snapshot.clipboard,
    );
    if (snapshot.busy) {
      wasBusy.current = true;
      return;
    }
    if (wasBusy.current && !hasDecision && !pinned && !hovered && !snapshot.speaking) {
      autoClose.current = window.setTimeout(() => {
        wasBusy.current = false;
        request("close");
      }, 5000);
    }
    return () => window.clearTimeout(autoClose.current);
  }, [snapshot, pinned, hovered]);

  const rawNotice = snapshot?.notice || "";
  const typedNotice = useTypewriter(rawNotice);
  if (!snapshot) return null;
  const s = snapshot;
  const token = s.confirmation?.id;
  const modeLabel = "Automático";
  const ps = s.providerStatus;
  const clipboardActive = Boolean(s.clipboard && !s.busy && !s.confirmation);
  const duplicateClipboardTitle = s.activity === "Texto del portapapeles";

  return (
    <main
      ref={rootRef}
      className="actions-window"
      aria-label="Actividad de AresDive"
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          if (s.confirmation) request("cancel-confirm", token);
          else if (s.consent) request("cancel-consent", s.consentToken);
          else if (s.clipboard) request("discard-clipboard", s.clipboardToken);
          else request("close");
        }
      }}
    >
      <header>
        <div>
          <strong>{s.activity || "Actividad"}</strong>
          <small>
            {(clipboardActive ? "Portapapeles" : s.executable || "AresDive")} · {modeLabel}
          </small>
          {ps && (
            <div className="provider-chip-row">
              <button
                type="button"
                className="provider-chip"
                data-state={ps.state}
                title={t("provider_edit")}
                onClick={() => request("open-models")}
              >
                <span className="provider-dot" aria-hidden="true" />
                <span>{ps.label}</span>
              </button>
              {ps.state !== "unconfigured" && (
                <button
                  type="button"
                  className="provider-chip-btn"
                  onClick={() => request("test-provider")}
                >
                  {t("provider_test_now")}
                </button>
              )}
            </div>
          )}
        </div>
        <div className="actions-header-btns">
          <button
            type="button"
            className="actions-pin"
            data-pinned={pinned}
            aria-pressed={pinned}
            aria-label={pinned ? t("actions_unpin") : t("actions_pin")}
            title={pinned ? t("actions_unpin") : t("actions_pin")}
            onClick={() => setPinned((p) => !p)}
          >
            <Pin size={13} />
          </button>
          <button type="button" aria-label={t("actions_close")} title={t("actions_close")} onClick={() => request("close")}>
            <X size={14} />
          </button>
        </div>
      </header>
      <div className="actions-body">
        <p role="status">
          {typedNotice || "Habla para iniciar una tarea."}
          {s.busy && s.elapsedMs > 0 ? ` · ${(s.elapsedMs / 1000).toFixed(1)} s` : ""}
        </p>
        {s.transcript && (
          <blockquote>
            <strong>Tu petición</strong>
            <p>{s.transcript}</p>
          </blockquote>
        )}
        {s.steps.length > 0 && (
          <ol className="actions-steps" aria-label="Pasos de la tarea">
            {s.steps.map((step) => (
              <li key={step.id} data-status={step.status}>
                <span className="step-icon" aria-hidden="true">
                  {{ pending: "○", running: "◌", done: "✓", failed: "×" }[step.status]}
                </span>
                <span>
                  <strong>{stepDescription(step)}</strong>
                  <small>
                    {{ pending: "Pendiente", running: "En curso", done: "Completado", failed: "Falló" }[step.status]}
                  </small>
                  <code>{step.line}</code>
                </span>
              </li>
            ))}
          </ol>
        )}
        {s.setup && (
          <section className="actions-decision" role="alert">
            <strong>{s.setup.title}</strong>
            <p>{s.setup.message}</p>
            <div>
              <Button variant="outline" onClick={() => request("dismiss-setup")}>
                Cerrar
              </Button>
              <Button onClick={() => request("open-setup")}>
                Configurar {s.setup.tab === "voice" ? "voz" : "modelo"}
              </Button>
            </div>
          </section>
        )}
        {actionError && (
          <p className="actions-error" role="alert">
            {actionError}
          </p>
        )}
        {clipboardActive && s.clipboard && (
          <section className="actions-decision">
            {!duplicateClipboardTitle && <strong>Texto del portapapeles</strong>}
            <p className="actions-clipboard">
              {s.clipboard.slice(0, 320)}
              {s.clipboard.length > 320 ? "…" : ""}
            </p>
            <div className="actions-decision-actions">
              <Button variant="outline" onClick={() => request("discard-clipboard", s.clipboardToken)}>
                Descartar
              </Button>
              <Button onClick={() => request("submit-clipboard", s.clipboardToken)}>
                Analizar texto
              </Button>
            </div>
          </section>
        )}
        {s.consent && (
          <section className="actions-decision" aria-label="Consentimiento de datos remotos">
            <strong>Envío externo · {s.consent.provider}</strong>
            <p>
              Este proveedor no es local. Se enviará tu petición transcrita
              {s.mode !== "dictate" ? " y nombres saneados de controles" : ""}
              {s.consent.endpoint ? ` a ${s.consent.endpoint}` : ""}. Puedes revocar este permiso en
              Configuración → Privacidad.
            </p>
            <div>
              <Button ref={cancel} variant="outline" onClick={() => request("cancel-consent", s.consentToken)}>
                Cancelar
              </Button>
              <Button onClick={() => request("approve-consent", s.consentToken)}>
                Permitir este proveedor
              </Button>
            </div>
          </section>
        )}
        {s.confirmation && (
          <section className="actions-decision" aria-label="Confirmación requerida">
            <strong>
              Revisa esta acción · {s.confirmation.risk}
            </strong>
            <p>{s.confirmation.reason}</p>
            <code>{s.confirmation.action}</code>
            <p>
              Destino: {s.confirmation.target.app ?? s.confirmation.target.device} · {s.remaining} s
              para responder
            </p>
            <div>
              <Button ref={cancel} variant="outline" onClick={() => request("cancel-confirm", token)}>
                Cancelar
              </Button>
              <Button disabled={s.remaining <= 0} onClick={() => request("approve-confirm", token)}>
                Aprobar acción
              </Button>
              <Button
                variant="secondary"
                disabled={s.remaining <= 0}
                onClick={() => request("approve-task", token)}
              >
                Aprobar esta tarea
              </Button>
            </div>
          </section>
        )}
        {s.speaking && (
          <Button variant="outline" onClick={() => request("stop-speech")}>
            Detener voz
          </Button>
        )}
        {s.busy && (
          <div className="actions-controls">
            <Button variant="outline" onClick={() => request("pause")}>
              {s.paused ? "Reanudar" : "Pausar"}
            </Button>
            <Button variant="outline" onClick={() => request("stop")}>
              Detener tarea
            </Button>
          </div>
        )}
      </div>
    </main>
  );
}
