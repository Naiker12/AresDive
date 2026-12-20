import { suggestedModelsFor, type ModelCatalog } from "./model-picker";
import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import type { Preferences } from "./preferences";

export type PendingKeyAction =
  | { kind: "save"; profile: Preferences; key: string }
  | { kind: "delete"; profile: Preferences };

export function profileKeyId(profile: Pick<Preferences, "provider" | "endpoint">) {
  return `${profile.provider}|${profile.endpoint.trim().replace(/\/+$/, "").toLowerCase()}`;
}

type CatalogResponse = {
  models: string[];
  code: string | null;
  error: string | null;
};

export function ProviderCredentials({
  profile,
  catalog,
  speech = false,
  pendingAction,
  onQueueKey,
}: {
  profile: Preferences;
  catalog: ModelCatalog;
  speech?: boolean;
  pendingAction?: PendingKeyAction;
  onQueueKey?: (id: string, action: PendingKeyAction | null) => void;
}) {
  const [key, setKey] = useState("");
  const [hasKey, setHasKey] = useState(false);
  const [busy, setBusy] = useState(false);
  const [checking, setChecking] = useState(true);
  const [status, setStatus] = useState("");
  const identity = JSON.stringify(profile);
  const current = useRef(identity);
  current.current = identity;
  const keyId = profileKeyId(profile);
  const queuedSave = pendingAction?.kind === "save" ? pendingAction.key : "";
  const queuedDelete = pendingAction?.kind === "delete";
  const effectiveHasKey = queuedSave ? true : queuedDelete ? false : hasKey;
  const effectiveTyped = key.trim() || queuedSave;

  useEffect(() => {
    setStatus("");
  }, [identity]);

  useEffect(() => {
    setKey("");
    setHasKey(false);
    setChecking(true);
    let active = true;
    if (!isTauri() || !profile.provider.trim()) {
      setChecking(false);
      return;
    }
    void invoke<boolean>("has_provider_key", { profile })
      .then((exists) => {
        if (active) setHasKey(exists);
      })
      .catch(() => {
        if (active) setStatus("No se pudo consultar el almacén de Windows.");
      })
      .finally(() => {
        if (active) setChecking(false);
      });
    return () => {
      active = false;
    };
  }, [profile.provider, profile.endpoint]);

  const { scope, publish, revision } = catalog;
  useEffect(() => {
    if (checking || !isTauri()) return;
    let active = true;
    const result = (
      message: string,
      models: string[] = [],
      loading = false,
      code: string | null = null,
    ) => {
      if (active) publish({ scope, message, models, loading, code });
    };
    const { provider, endpoint, region, project } = profile;
    if (!provider.trim()) {
      return result("Selecciona un proveedor para continuar.");
    }
    const typed = effectiveTyped;
    if (
      [
        "Azure OpenAI",
        "Cloudflare Workers AI",
        "API compatible personalizada",
      ].includes(provider) &&
      !endpoint.trim()
    )
      return result("Indica la URL para listar modelos.");
    if (
      ["Amazon Bedrock", "Google Vertex AI"].includes(provider) &&
      (!region || (provider === "Google Vertex AI" && !project))
    )
      return result("Completa la región y los datos del proveedor.");
    if (
      !typed &&
      !effectiveHasKey &&
      ![
        "Amazon Bedrock",
        "Google Vertex AI",
        "Ollama",
        "LM Studio",
        "vLLM",
        "llama.cpp",
        "API compatible personalizada",
      ].includes(provider)
    )
      return result("Introduce tu clave para cargar los modelos.");
    result("Consultando modelos…", [], true, null);
    const timer = window.setTimeout(
      () => {
        void invoke<CatalogResponse>("list_provider_models", {
          profile,
          key: typed || null,
        })
          .then((resp) => {
            if (resp.error) {
              return result(resp.error, [], false, resp.code ?? "unknown");
            }
            const list = resp.models ?? [];
            const items =
              speech && ["OpenAI", "Groq"].includes(provider)
                ? list.filter((id) => /whisper|transcribe/i.test(id))
                : list;
            result(
              !items.length
                ? provider === "Ollama"
                  ? "Sin modelos instalados. Usa ID manual para instalar."
                  : "El proveedor no devolvió modelos compatibles. Usa ID manual o elige uno sugerido."
                : provider === "Azure OpenAI"
                  ? "Azure puede requerir el nombre del despliegue."
                  : typed
                    ? "Pulsa «Guardar cambios» para persistir la clave."
                    : "",
              items,
              false,
              !items.length ? "no_catalog" : null,
            );
          })
          .catch((e) => result(String(e), [], false, "unknown"));
      },
      typed ? 800 : 350,
    );
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [scope, publish, revision, checking, effectiveHasKey, effectiveTyped, speech]);

  function queueAction(action: "save" | "delete") {
    if (onQueueKey) {
      if (action === "save") {
        onQueueKey(keyId, { kind: "save", profile: { ...profile }, key: key.trim() });
        setKey("");
        setStatus("Clave lista. Se guardará en Windows al pulsar «Guardar cambios».");
      } else {
        onQueueKey(keyId, { kind: "delete", profile: { ...profile } });
        setKey("");
        setStatus("Clave marcada para eliminarse al pulsar «Guardar cambios».");
      }
      return;
    }
    void immediateCredential(action);
  }

  async function immediateCredential(action: "save" | "delete") {
    setBusy(true);
    setStatus("");
    try {
      if (action === "save") await invoke("save_provider_key", { profile, key });
      else await invoke("delete_provider_key", { profile });
      setHasKey(action === "save");
      setKey("");
      setStatus(
        action === "save" ? "Clave guardada en Windows." : "Clave eliminada.",
      );
    } catch (e) {
      setStatus(String(e));
    } finally {
      setBusy(false);
    }
  }

  const suggested = suggestedModelsFor(profile.provider, speech);
  const testModel = profile.model.trim() || suggested.list[0] || "";
  const canTest = Boolean(profile.provider.trim() && testModel && !busy && !checking);

  async function test() {
    setBusy(true);
    const usingUnsavedKey = Boolean(effectiveTyped);
    setStatus(
      usingUnsavedKey
        ? `Probando ${testModel} con la clave sin guardar…`
        : `Consultando ${testModel}…`,
    );
    try {
      const testProfile = { ...profile, model: testModel };
      const result = await invoke<{
        ok: boolean;
        latency_ms?: number;
        message?: string;
      }>(speech ? "test_speech_connection" : "test_provider_connection", {
        profile: testProfile,
        key: effectiveTyped || null,
      });
      if (current.current !== identity) return;
      setStatus(
        result.ok
          ? `Clave válida · ${testModel} · ${result.latency_ms} ms.${usingUnsavedKey ? " Pulsa «Guardar cambios» para usarla." : ""}`
          : (result.message ?? "No se pudo conectar."),
      );
    } catch (e) {
      setStatus(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <fieldset disabled={busy || checking} className="credentials">
      <legend className="sr-only">Credenciales y prueba de conexión</legend>
      {profile.provider !== "Google Vertex AI" && (
        <Field>
          <FieldLabel htmlFor="provider-key">
            {profile.provider === "Amazon Bedrock"
              ? "Credenciales AWS (JSON opcional)"
              : "Clave API"}
          </FieldLabel>
          <Input
            id="provider-key"
            type="password"
            autoComplete="off"
            spellCheck={false}
            maxLength={2400}
            value={key}
            onChange={(e) => setKey(e.target.value)}
            placeholder={
              queuedSave
                ? "Clave nueva lista para guardar"
                : queuedDelete
                  ? "Se eliminará al guardar"
                  : hasKey
                    ? "Clave guardada · escribe para reemplazar"
                    : "Introduce una clave"
            }
          />

          {profile.provider === "Amazon Bedrock" && (
            <FieldDescription>
              {
                'Formato: {"aws_access_key_id":"…","aws_secret_access_key":"…","aws_session_token":"…"}. Sin JSON se usa la cadena AWS del equipo.'
              }
            </FieldDescription>
          )}
          <div className="actions">
            <Button
              type="button"
              variant="outline"
              disabled={!key.trim()}
              onClick={() => queueAction("save")}
            >
              {onQueueKey ? "Usar esta clave" : "Guardar clave"}
            </Button>
            {onQueueKey && pendingAction ? (
              <Button
                type="button"
                variant="ghost"
                onClick={() => {
                  onQueueKey(keyId, null);
                  setStatus("Cambio de clave deshecho.");
                }}
              >
                Deshacer
              </Button>
            ) : (
              <Button
                type="button"
                variant="outline"
                disabled={!effectiveHasKey}
                onClick={() => queueAction("delete")}
              >
                Borrar clave
              </Button>
            )}
          </div>
        </Field>
      )}
      {profile.provider === "Google Vertex AI" && (
        <FieldDescription>
          Vertex utiliza Application Default Credentials del equipo. Ejecuta
          gcloud auth application-default login y configura proyecto y región.
        </FieldDescription>
      )}
      <div className="credentials-footer">
        <Button
          type="button"
          variant="outline"
          disabled={!canTest}
          title={
            !canTest && !busy && !checking
              ? "Elige un modelo o usa uno sugerido para probar."
              : undefined
          }
          onClick={() => void test()}
        >
          {busy ? "Procesando…" : "Probar conexión"}
        </Button>
        <p role="status" aria-live="polite">
          {status ||
            (queuedSave
              ? "Clave pendiente · pulsa «Guardar cambios»."
              : queuedDelete
                ? "Eliminación de clave pendiente."
                : catalog.message ||
                  (hasKey
                    ? "Credencial disponible en Windows."
                    : "Sin clave guardada en Windows."))}{" "}
          <span>· Puede consumir cuota.</span>
        </p>
      </div>
    </fieldset>
  );
}
