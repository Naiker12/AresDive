// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useState } from "react";
import { RefreshCw } from "lucide-react";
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
import { Button } from "@/components/ui/button";
import { providerCatalog } from "./provider-picker";
import type { Preferences } from "./app/preferences";

type Result = {
  scope: string;
  models: string[];
  code: string | null;
  message: string;
  loading: boolean;
};
const empty: Result = { scope: "", models: [], code: null, message: "", loading: false };
export function useModelCatalog(profile: Preferences) {
  const scope = JSON.stringify([
    profile.provider,
    profile.endpoint,
    profile.region,
    profile.project,
    profile.api_version,
  ]);
  const [result, publish] = useState(empty);
  const [revision, refresh] = useState(0);
  return {
    ...(result.scope === scope ? result : empty),
    scope,
    publish,
    revision,
    refresh,
    provider: profile.provider,
  };
}
export type ModelCatalog = ReturnType<typeof useModelCatalog>;

export function suggestedModelsFor(provider: string, speech = false): { list: string[]; date: string } {
  const meta = providerCatalog[provider];
  if (!meta?.suggested_models) return { list: [], date: "" };
  const list = speech ? meta.suggested_models.stt : meta.suggested_models.text;
  return { list: list ?? [], date: meta.catalog_date ?? "" };
}

export function ModelPicker({
  catalog,
  value,
  select,
  speech = false,
}: {
  catalog: ModelCatalog;
  value: string;
  select: (id: string) => void;
  speech?: boolean;
}) {
  const [manual, setManual] = useState(false);
  const { models, loading, code, message } = catalog;
  const id = speech ? "speech-model" : "model";
  const count = models.length;
  const suggested = suggestedModelsFor(catalog.provider, speech);

  // When discovery fails with missing_scope / blocked / no_catalog, jump to manual mode cleanly
  // so the user is never stuck in a dead dropdown.
  useEffect(() => {
    if (code && ["missing_scope", "blocked", "no_catalog"].includes(code)) {
      setManual(true);
    }
  }, [code]);

  const showErrorBanner = !loading && Boolean(code && message);

  return (
    <Field className="model-field">
      <div className="model-caption">
        <FieldLabel htmlFor={id}>
          {speech ? "Modelo de voz" : "Modelo"}
          {count > 0 && " · " + count}
        </FieldLabel>
        <button type="button" onClick={() => setManual(!manual)}>
          {manual ? "Ver lista" : "ID manual"}
        </button>
        <button
          type="button"
          title="Actualizar modelos"
          aria-label="Actualizar modelos"
          disabled={loading}
          onClick={() => catalog.refresh((v) => v + 1)}
        >
          <RefreshCw size={12} className={loading ? "animate-spin" : ""} />
        </button>
      </div>
      {manual ? (
        <Input
          id={id}
          value={value}
          maxLength={200}
          placeholder={
            suggested.list[0]
              ? `ej. ${suggested.list[0]}`
              : speech
                ? "Escribe el ID del modelo de voz"
                : "Escribe el ID del modelo"
          }
          onChange={(e) => select(e.target.value)}
        />
      ) : (
        <Combobox
          items={models}
          value={value || null}
          onValueChange={(v) => {
            if (v) select(v);
          }}
        >
          <ComboboxInput
            id={id}
            title={value || undefined}
            placeholder={
              loading
                ? "Consultando…"
                : count
                  ? "Buscar modelo…"
                  : "Seleccionar modelo…"
            }
          />
          {count > 0 && (
            <ComboboxContent className="model-list">
              <ComboboxEmpty>Sin coincidencias</ComboboxEmpty>
              <ComboboxList>
                {(m: string) => (
                  <ComboboxItem key={m} value={m}>
                    <span title={m} className="truncate">
                      {m}
                    </span>
                  </ComboboxItem>
                )}
              </ComboboxList>
            </ComboboxContent>
          )}
        </Combobox>
      )}
      {showErrorBanner && (
        <div
          role="alert"
          style={{
            marginTop: 6,
            padding: "8px 10px",
            borderRadius: 8,
            border: "1px solid color-mix(in srgb, var(--ad-warning, #f59e0b) 45%, transparent)",
            background: "color-mix(in srgb, var(--ad-warning, #f59e0b) 10%, transparent)",
            fontSize: 12,
            display: "grid",
            gap: 6,
          }}
        >
          <span>{message}</span>
          <div className="flex flex-wrap gap-2">
            {!manual && (
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => setManual(true)}
              >
                Usar ID manual
              </Button>
            )}
            {["network", "rate_limited", "blocked", "unknown"].includes(code!) && (
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => catalog.refresh((v) => v + 1)}
              >
                Reintentar
              </Button>
            )}
          </div>
        </div>
      )}
      {suggested.list.length > 0 && (
        <div
          style={{
            marginTop: 6,
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            gap: 6,
            fontSize: 11,
          }}
        >
          <span style={{ opacity: 0.7 }}>
            Sugeridos{suggested.date ? ` (${suggested.date})` : ""}:
          </span>
          {suggested.list.map((idChip) => (
            <button
              key={idChip}
              type="button"
              onClick={() => select(idChip)}
              style={{
                padding: "2px 8px",
                borderRadius: 999,
                border:
                  value === idChip
                    ? "1px solid var(--primary)"
                    : "1px solid var(--border)",
                background:
                  value === idChip
                    ? "color-mix(in srgb, var(--primary) 18%, transparent)"
                    : "transparent",
                color: "inherit",
                cursor: "pointer",
                font: "inherit",
              }}
            >
              {idChip}
            </button>
          ))}
        </div>
      )}
    </Field>
  );
}
