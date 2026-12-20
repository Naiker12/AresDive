import { useState } from "react";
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
import type { Preferences } from "./preferences";

type Result = {
  scope: string;
  models: string[];
  message: string;
  loading: boolean;
};
const empty: Result = { scope: "", models: [], message: "", loading: false };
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
  };
}
export type ModelCatalog = ReturnType<typeof useModelCatalog>;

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
  const { models, loading } = catalog;
  const id = speech ? "speech-model" : "model";
  const count = models.length;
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
          <ComboboxContent className="model-list">
            <ComboboxEmpty>
              {loading
                ? "Consultando…"
                : count
                  ? "Sin coincidencias"
                  : catalog.message || "Sin modelos disponibles"}
            </ComboboxEmpty>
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
        </Combobox>
      )}
    </Field>
  );
}
