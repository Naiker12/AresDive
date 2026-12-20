import type { ModelCatalog } from "./model-picker";
import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import type { Preferences } from "./preferences";

export function ProviderCredentials({
  profile,
  catalog,
  speech = false,
}: {
  profile: Preferences;
  catalog: ModelCatalog;
  speech?: boolean;
}) {
  const [key, setKey] = useState("");
  const [hasKey, setHasKey] = useState(false);
  const [busy, setBusy] = useState(false);
  const [checking, setChecking] = useState(true);
  const [status, setStatus] = useState("");
  const identity = JSON.stringify(profile);
  const current = useRef(identity);
  current.current = identity;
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
    ) => {
      if (active) publish({ scope, message, models, loading });
    };
    const { provider, endpoint, region, project } = profile;
    if (!provider.trim()) {
      return result("Selecciona un proveedor para continuar.");
    }
    const typed = key.trim();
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
      !hasKey &&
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
    result("Consultando modelos…", [], true);
    const timer = window.setTimeout(
      () => {
        void invoke<string[]>("list_provider_models", {
          profile,
          key: typed || null,
        })
          .then((list) => {
            const items =
              speech && ["OpenAI", "Groq"].includes(provider)
                ? list.filter((id) => /whisper|transcribe/i.test(id))
                : list;
            result(
              !items.length
                ? provider === "Ollama"
                  ? "Sin modelos instalados. Usa ID manual para instalar."
                  : "El proveedor no devolvió modelos compatibles."
                : provider === "Azure OpenAI"
                  ? "Azure puede requerir el nombre del despliegue."
                  : typed
                    ? "Guarda la clave para usar el modelo."
                    : "",
              items,
            );
          })
          .catch((e) => result(String(e)));
      },
      typed ? 800 : 350,
    );
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [scope, publish, revision, checking, hasKey, key, speech]);
  async function credential(action: "save" | "delete") {
    setBusy(true);
    setStatus("");
    try {
      if (action === "save")
        await invoke("save_provider_key", { profile, key });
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
  async function test() {
    setBusy(true);
    setStatus("Consultando el modelo…");
    try {
      const result = await invoke<{
        ok: boolean;
        latency_ms?: number;
        message?: string;
      }>(speech ? "test_speech_connection" : "test_provider_connection", {
        profile,
      });
      if (current.current !== identity) return;
      setStatus(
        result.ok
          ? `Conexión correcta · ${result.latency_ms} ms. Guarda los cambios para usar este perfil en las próximas tareas.`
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
              hasKey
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
              onClick={() => void credential("save")}
            >
              Guardar clave
            </Button>
            <Button
              type="button"
              variant="outline"
              disabled={!hasKey}
              onClick={() => void credential("delete")}
            >
              Borrar clave
            </Button>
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
          disabled={!profile.model.trim() || !!key.trim() || busy || checking}
          onClick={() => void test()}
        >
          {busy ? "Procesando…" : "Probar conexión"}
        </Button>
        <p role="status" aria-live="polite">
          {status ||
            catalog.message ||
            (hasKey
              ? "Credencial disponible en Windows."
              : "Sin clave guardada en Windows.")}{" "}
          <span>· Puede consumir cuota.</span>
        </p>
      </div>
    </fieldset>
  );
}
