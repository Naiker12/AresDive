// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Check } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ApiAddress, voiceProviders } from "./provider-picker";
import {
  Combobox,
  ComboboxContent,
  ComboboxEmpty,
  ComboboxInput,
  ComboboxItem,
  ComboboxList,
} from "@/components/ui/combobox";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import { ModelPicker, useModelCatalog } from "./model-picker";
import {
  ProviderCredentials,
  type PendingKeyAction,
} from "./provider-credentials";
import type { Preferences } from "./app/preferences";

const local = "Whisper local";
const engines = [local, ...voiceProviders];

type InstallProgress = {
  id: string;
  title: string;
  stage: string;
  percent: number | null;
  bytes_done: number | null;
  bytes_total: number | null;
  eta_s: number | null;
  state: "running" | "done" | "error" | "cancelled";
  message: string | null;
};

function fmtMb(bytes: number | null) {
  if (!bytes || bytes <= 0) return "";
  return `${Math.round(bytes / 1_000_000)} MB`;
}

function WhisperPanel({
  model,
  change,
}: {
  model: string;
  change: (s: string) => void;
}) {
  const [ready, setReady] = useState<boolean | null>(null);
  const [progress, setProgress] = useState<InstallProgress | null>(null);
  const [status, setStatus] = useState("");
  const installId = `whisper:${model}`;
  const busy = progress?.state === "running";

  useEffect(() => {
    let active = true;
    setReady(null);
    setStatus("");
    void invoke<boolean>("whisper_status", { model })
      .then((ok) => {
        if (active) setReady(ok);
      })
      .catch((e) => {
        if (active) setStatus(String(e));
      });
    void invoke<InstallProgress | null>("install_status", { id: installId })
      .then((snap) => {
        if (active && snap) setProgress(snap);
      })
      .catch(() => undefined);
    const offProg = listen<InstallProgress>("install:progress", ({ payload }) => {
      if (!active || payload.id !== installId) return;
      setProgress(payload);
      if (payload.state === "done") {
        setReady(true);
        setStatus("Listo para transcribir.");
      } else if (payload.state === "error" || payload.state === "cancelled") {
        setStatus(payload.message ?? "");
      }
    });
    const offStage = listen<string>("whisper:stage", (e) => {
      if (active) setStatus(e.payload);
    });
    return () => {
      active = false;
      void offProg.then((fn) => fn());
      void offStage.then((fn) => fn());
    };
  }, [model, installId]);

  async function install() {
    setStatus("Preparando instalación…");
    try {
      await invoke("install_whisper", { model });
      setReady(true);
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function removeModel() {
    setStatus("Eliminando modelo…");
    try {
      await invoke("delete_whisper_model", { model });
      setReady(false);
      setProgress(null);
      setStatus("Modelo eliminado.");
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function reinstall() {
    try {
      await invoke("delete_whisper_model", { model });
      setReady(false);
      setProgress(null);
      await install();
    } catch (e) {
      setStatus(String(e));
    }
  }

  return (
    <>
      <div className="option-row">
        <span>Modelo multilingüe</span>
        <div className="actions">
          <select
            aria-label="Modelo de Whisper local"
            disabled={busy}
            value={model}
            onChange={(e) => change(e.target.value)}
          >
            {["tiny", "base", "small", "medium"].map((m) => (
              <option key={m}>{m}</option>
            ))}
          </select>
          {ready ? (
            <>
              <span
                role="status"
                style={{
                  display: "inline-flex",
                  alignItems: "center",
                  gap: 5,
                  padding: "4px 10px",
                  borderRadius: 6,
                  fontSize: 12,
                  fontWeight: 600,
                  color: "var(--ad-success, #22c55e)",
                  border:
                    "1px solid color-mix(in srgb, var(--ad-success, #22c55e) 40%, transparent)",
                  background:
                    "color-mix(in srgb, var(--ad-success, #22c55e) 12%, transparent)",
                }}
              >
                <Check size={13} /> Instalado
              </span>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => void reinstall()}
              >
                Reinstalar
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => void removeModel()}
              >
                Eliminar
              </Button>
            </>
          ) : busy ? (
            <Button
              type="button"
              variant="outline"
              onClick={() => void invoke("cancel_install", { id: installId })}
            >
              Cancelar
            </Button>
          ) : (
            <Button
              type="button"
              disabled={ready !== false}
              onClick={() => void install()}
            >
              Instalar
            </Button>
          )}
        </div>
      </div>
      {busy && progress && (
        <div style={{ display: "grid", gap: 4, marginTop: 4 }}>
          <progress
            aria-label={`Progreso de ${progress.title}`}
            max={100}
            value={progress.percent ?? undefined}
            style={{ width: "100%", height: 6 }}
          />
          <small role="status" aria-live="polite">
            {progress.stage}
            {progress.percent != null ? ` · ${progress.percent} %` : ""}
            {progress.bytes_done && progress.bytes_total
              ? ` · ${fmtMb(progress.bytes_done)} / ≈ ${fmtMb(progress.bytes_total)}`
              : ""}
          </small>
        </div>
      )}
      <FieldDescription role="status" aria-live="polite">
        {status ||
          (ready
            ? "Listo para transcribir en español con la CPU."
            : "Descarga el motor oficial de Python y el modelo local.")}
      </FieldDescription>
      <FieldDescription>
        El audio se procesa en este equipo. El texto se envía al modelo de tareas
        seleccionado al hablar.
      </FieldDescription>
    </>
  );
}

export function VoiceSettings({
  value,
  onChange,
  pendingAction,
  onQueueKey,
}: {
  value: Preferences;
  onChange: (next: Preferences) => void;
  pendingAction?: PendingKeyAction;
  onQueueKey?: (id: string, action: PendingKeyAction | null) => void;
}) {
  const profile: Preferences = {
    ...value,
    provider: value.voice_provider,
    model: value.voice_model,
    endpoint: value.voice_endpoint,
  };
  const models = useModelCatalog(profile);
  return (
    <>
      <Field>
        <FieldLabel htmlFor="speech-provider">
          Motor de transcripción
        </FieldLabel>
        <Combobox
          items={engines}
          value={value.voice_provider}
          onValueChange={(provider) => {
            if (provider && provider !== value.voice_provider)
              onChange({
                ...value,
                voice_provider: provider,
                voice_model: provider === local ? "base" : "",
                voice_endpoint: "",
              });
          }}
        >
          <ComboboxInput
            id="speech-provider"
            placeholder="Buscar motor de voz…"
          />
          <ComboboxContent>
            <ComboboxEmpty>Sin coincidencias</ComboboxEmpty>
            <ComboboxList>
              {(item: string) => (
                <ComboboxItem key={item} value={item}>
                  {item}
                </ComboboxItem>
              )}
            </ComboboxList>
          </ComboboxContent>
        </Combobox>
        <FieldDescription>
          Puede ser distinto del modelo que ejecuta las tareas.
        </FieldDescription>
      </Field>
      {value.voice_provider === local ? (
        <WhisperPanel
          model={value.voice_model}
          change={(voice_model) => onChange({ ...value, voice_model })}
        />
      ) : (
        <>
          <ModelPicker
            key={models.scope}
            speech
            catalog={models}
            value={value.voice_model}
            select={(voice_model) => onChange({ ...value, voice_model })}
          />
          <ApiAddress
            key={value.voice_provider}
            id="speech-endpoint"
            provider={value.voice_provider}
            value={value.voice_endpoint}
            onChange={(voice_endpoint) =>
              onChange({ ...value, voice_endpoint })
            }
          />
          <ProviderCredentials
            speech
            catalog={models}
            key={JSON.stringify([value.voice_provider, value.voice_endpoint])}
            profile={profile}
            pendingAction={pendingAction}
            onQueueKey={onQueueKey}
          />
        </>
      )}
    </>
  );
}
