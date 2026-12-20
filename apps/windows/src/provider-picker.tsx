import { ModelPicker, type ModelCatalog } from "./model-picker";
import {
  Combobox,
  ComboboxContent,
  ComboboxEmpty,
  ComboboxInput,
  ComboboxItem,
  ComboboxList,
} from "@/components/ui/combobox";
import { Field, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";

import catalog from "../../../packages/protocol/providers.json";
import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { ExternalLink } from "lucide-react";
import type { ProviderCapabilityMeta } from "./provider-autofill";

export const providerCatalog = catalog as Record<string, ProviderCapabilityMeta>;
export const providers = Object.keys(providerCatalog).filter(
  (name) => providerCatalog[name]?.supports_text !== false,
);
export const voiceProviders = Object.keys(providerCatalog).filter(
  (name) => providerCatalog[name]?.supports_voice === true,
);
export const ttsProviders = Object.keys(providerCatalog).filter(
  (name) => providerCatalog[name]?.supports_tts === true,
);
export function ApiAddress({
  provider,
  value,
  onChange,
  id = "endpoint",
}: {
  provider: string;
  value: string;
  onChange: (s: string) => void;
  id?: string;
}) {
  const [error, setError] = useState(false);
  const meta = providerCatalog[provider];
  const automatic = meta?.default_url ?? "";
  const url = meta?.portal_url ?? "";
  const label = meta?.portal_label ?? "";
  return (
    <div className="wide api-address">
      <label htmlFor={id}>URL de API</label>
      <Input
        id={id}
        type="url"
        autoComplete="off"
        title={value || automatic || "URL de tu recurso"}
        placeholder={automatic || "URL de tu recurso"}
        value={value}
        maxLength={500}
        onChange={(e) => onChange(e.target.value)}
      />
      {url ? (
        <button
          className="api-link"
          type="button"
          title={url}
          onClick={() => {
            setError(false);
            void invoke("open_provider_portal", { provider }).catch(() =>
              setError(true),
            );
          }}
        >
          {label || "Clave de " + provider}
          <ExternalLink size={12} />
        </button>
      ) : (
        <small>Consulta tu servidor</small>
      )}
      {error && <small role="alert">No se pudo abrir {url}</small>}
    </div>
  );
}
export type ProviderProfile = {
  provider: string;
  model: string;
  endpoint: string;
  region: string;
  project: string;
  api_version: string;
};
export function ProviderPicker({
  models,
  value,
  onChange,
}: {
  models: ModelCatalog;
  value: ProviderProfile;
  onChange: (next: ProviderProfile) => void;
}) {
  return (
    <>
      <Field>
        <FieldLabel htmlFor="provider">Proveedor de IA</FieldLabel>
        <Combobox
          items={providers}
          value={value.provider}
          onValueChange={(provider) => {
            if (provider && provider !== value.provider)
              onChange({
                ...value,
                provider,
                model: "",
                endpoint: "",
                region: "",
                project: "",
                api_version: "",
              });
          }}
        >
          <ComboboxInput id="provider" placeholder="Buscar proveedor…" />
          <ComboboxContent>
            <ComboboxEmpty>
              No hay coincidencias. Usa API compatible personalizada.
            </ComboboxEmpty>
            <ComboboxList>
              {(provider: string) => (
                <ComboboxItem key={provider} value={provider}>
                  {provider}
                </ComboboxItem>
              )}
            </ComboboxList>
          </ComboboxContent>
        </Combobox>
      </Field>
      <ModelPicker
        key={models.scope}
        catalog={models}
        value={value.model}
        select={(model) => onChange({ ...value, model })}
      />
      <ApiAddress
        key={value.provider}
        provider={value.provider}
        value={value.endpoint}
        onChange={(endpoint) => onChange({ ...value, endpoint })}
      />
      {["Amazon Bedrock", "Google Vertex AI"].includes(value.provider) && (
        <Field>
          <FieldLabel htmlFor="region">Región</FieldLabel>
          <Input
            id="region"
            value={value.region}
            maxLength={100}
            onChange={(e) => onChange({ ...value, region: e.target.value })}
          />
        </Field>
      )}
      {value.provider === "Google Vertex AI" && (
        <Field>
          <FieldLabel htmlFor="project">Proyecto de Google Cloud</FieldLabel>
          <Input
            id="project"
            value={value.project}
            maxLength={200}
            onChange={(e) => onChange({ ...value, project: e.target.value })}
          />
        </Field>
      )}
      {value.provider === "Azure OpenAI" && (
        <Field>
          <FieldLabel htmlFor="api-version">Versión de API de Azure</FieldLabel>
          <Input
            id="api-version"
            value={value.api_version}
            maxLength={100}
            placeholder="Versión habilitada en tu recurso"
            onChange={(e) =>
              onChange({ ...value, api_version: e.target.value })
            }
          />
        </Field>
      )}
    </>
  );
}
