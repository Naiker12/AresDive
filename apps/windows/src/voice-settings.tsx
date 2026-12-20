import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Button } from "@/components/ui/button";
import { ApiAddress, voiceProviders } from "./provider-picker";
import { classifyModels } from "./provider-autofill";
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
import { ProviderCredentials } from "./provider-credentials";
import type { Preferences } from "./preferences";

const local = "Whisper local";
const engines = [local, ...voiceProviders];

function WhisperPanel({
  model,
  change,
}: {
  model: string;
  change: (s: string) => void;
}) {
  const [ready, setReady] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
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
    const off = listen<string>("whisper:stage", (e) => {
      if (active) setStatus(e.payload);
    });
    return () => {
      active = false;
      void off.then((fn) => fn());
    };
  }, [model]);
  async function install() {
    setBusy(true);
    setStatus("Preparando instalación…");
    try {
      await invoke("install_whisper", { model });
      setReady(true);
      setStatus("");
    } catch (e) {
      setStatus(String(e));
    } finally {
      setBusy(false);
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
          <Button
            type="button"
            disabled={ready !== false || busy}
            onClick={() => void install()}
          >
            {busy ? "Instalando…" : ready ? "Instalado" : "Instalar"}
          </Button>
        </div>
      </div>
      <FieldDescription role="status">
        {status ||
          (ready
            ? "Listo para transcribir en español con la CPU."
            : ready === null
              ? "Comprobando archivos…"
              : "Instalar descarga el motor y el modelo desde PyPI y Hugging Face. Requiere Python 3 de 64 bits con py y espacio libre.")}
      </FieldDescription>
      <FieldDescription>
        El audio se procesa en este equipo. El texto se envía al modelo de
        tareas seleccionado al hablar.
      </FieldDescription>
    </>
  );
}
export function VoiceSettings({
  value,
  onChange,
}: {
  value: Preferences;
  onChange: (value: Preferences) => void;
}) {
  const profile = {
    ...value,
    provider: value.voice_provider,
    model: value.voice_model,
    endpoint: value.voice_endpoint,
  };
  const models = useModelCatalog(profile);
  // Autofill voice model from live provider STT catalog when empty (always editable afterwards).
  useEffect(() => {
    if (value.voice_provider === local || value.voice_model.trim() || !models.models.length) {
      return;
    }
    const { stt } = classifyModels(models.models);
    const chosen = stt[0] ?? models.models[0];
    if (chosen) {
      onChange({ ...value, voice_model: chosen });
    }
  }, [models.models, value.voice_provider, value.voice_model]);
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
          {value.voice_provider === "ElevenLabs"
            ? " Para transcripción con ElevenLabs usa el ID manual scribe_v1 si no aparece en la lista."
            : ""}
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
            catalog={models}
            value={value.voice_model}
            select={(voice_model) => onChange({ ...value, voice_model })}
            speech
          />
          <ApiAddress
            key={value.voice_provider}
            id="speech-url"
            provider={value.voice_provider}
            value={value.voice_endpoint}
            onChange={(voice_endpoint) =>
              onChange({ ...value, voice_endpoint })
            }
          />
          <ProviderCredentials
            catalog={models}
            key={JSON.stringify([profile.provider, profile.endpoint])}
            profile={profile}
            speech
          />
        </>
      )}
    </>
  );
}
