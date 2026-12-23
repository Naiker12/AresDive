// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import type { Preferences } from "@/app/preferences";
import type { ProviderStatusInfo } from "@/actions";
import type { Message } from "../../../../../packages/protocol/message";

export const LOCAL_PROVIDERS = new Set(["Ollama", "LM Studio"]);

export function deriveProviderStatus(
  profile: Preferences,
  lastLatencyMs: number | null,
  lastError: string | null,
): ProviderStatusInfo {
  if (!profile.provider.trim()) {
    return { state: "unconfigured", label: "Sin proveedor" };
  }
  const shortModel = profile.model ? ` · ${profile.model}` : "";
  if (LOCAL_PROVIDERS.has(profile.provider)) {
    return {
      state: lastError ? "down" : "local",
      label: lastError
        ? `${profile.provider} · Sin conexión`
        : `${profile.provider} · local${shortModel}`,
      latencyMs: lastLatencyMs,
    };
  }
  if (lastError) {
    const quota = /cuota|quota|rate.?limit|429/i.test(lastError);
    return {
      state: quota ? "slow" : "down",
      label: quota ? `${profile.provider} · Límite de cuota` : `${profile.provider} · Sin conexión`,
    };
  }
  if (lastLatencyMs !== null) {
    const slow = lastLatencyMs > 5000;
    return {
      state: slow ? "slow" : "connected",
      label: slow
        ? `${profile.provider} · Respuesta lenta (${lastLatencyMs} ms)`
        : `${profile.provider}${shortModel} · ${lastLatencyMs} ms`,
      latencyMs: lastLatencyMs,
    };
  }
  return {
    state: "untested",
    label: `${profile.provider}${shortModel} · Sin probar`,
  };
}

export type Event =
  | { type: "live_transcript"; role: string; text: string }
  | { type: "live_action_blocked" }
  | Message
  | { type: "capture_warning"; message: string }
  | { type: "client_error"; message: string }
  | { type: "stopped" }
  | { type: "select-window"; seconds: number }
  | { type: "action-start"; line: string }
  | { type: "action-result"; ok: boolean; cmd_id: string };
export type ConsentPrompt = { provider: string; endpoint: string; pendingText?: string };
export type SetupPrompt = { tab: "voice" | "models"; title: string; message: string };
export type AppContextInfo = {
  executable: string;
  category: string;
  excluded: boolean;
  auto_punctuate_recommended: boolean;
};

export function parseSetupError(
  raw: string,
  defaultTab: "voice" | "models",
): SetupPrompt | null {
  for (const [prefix, title] of [
    ["NO_API_KEY:", defaultTab === "voice" ? "Falta la clave de voz" : "Falta la clave del modelo"],
    ["NO_PROVIDER:", defaultTab === "voice" ? "Sin proveedor de voz" : "Sin proveedor de IA"],
    ["NO_MODEL:", defaultTab === "voice" ? "Falta modelo de voz" : "Falta modelo de IA"],
  ] as const) {
    const idx = raw.indexOf(prefix);
    if (idx !== -1) {
      return {
        tab: defaultTab,
        title,
        message: raw.slice(idx + prefix.length).trim(),
      };
    }
  }
  return null;
}

export function parseConsentError(raw: string): { provider: string; endpoint: string } | null {
  const marker = "CONSENT_REQUIRED:";
  const idx = raw.indexOf(marker);
  if (idx === -1) return null;
  const rest = raw.slice(idx + marker.length);
  const [provider, endpoint = ""] = rest.split("|");
  return provider ? { provider, endpoint } : null;
}
export function formatOutcomeMessage(
  outcome?: {
    verdict: string;
    executed?: number;
    simulated?: number;
    blocked?: number;
    reason?: string | null;
    answer?: string | null;
  } | null,
): string | null {
  if (!outcome) return null;
  switch (outcome.verdict) {
    case "answered":
      return outcome.answer || "Respuesta del modelo";
    case "executed":
      return `Hecho: ${outcome.executed ?? 0} acciones ejecutadas`;
    case "simulated":
      return "No se ejecutó ninguna acción.";
    case "needs_confirmation":
      return "Esperando tu confirmación";
    case "blocked":
      return `Bloqueado: ${outcome.reason || "política de seguridad"}`;
    case "no_safe_action":
      return "No encontré una acción segura para esto";
    case "incomplete":
      return `El modelo no terminó la tarea: ${outcome.reason || "sin comando final"}`;
    case "stopped":
      return "Detenido";
    case "error":
      return `No se pudo completar: ${outcome.reason || "error"}`;
    default:
      return null;
  }
}

