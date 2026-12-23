// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import type { Preferences } from "./app/preferences";

export type ProviderCapabilityMeta = {
  route: string;
  default_url: string;
  portal_url: string;
  portal_label: string;
  local: boolean;
  external_auth: boolean;
  supports_text: boolean;
  supports_voice: boolean;
  supports_tts: boolean;
  suggested_models?: {
    text: string[];
    stt: string[];
    tts: string[];
  };
  catalog_date?: string;
};

export type ClassifiedModels = {
  text: string[];
  stt: string[];
  tts: string[];
};

const STT_RE = /(whisper|scribe|transcrib|speech-to-text|stt|distil-whisper)/i;
const TTS_RE = /(^tts-|[-_/]tts\b|eleven_(flash|multilingual|turbo|monolingual|v\d))/i;
const NON_TEXT_RE = /(embed|moderation|dall-e|gpt-image|imagen|rerank|babbage|davinci|audio-preview)/i;

/** Classify real model IDs returned by a connected provider by capability. */
export function classifyModels(models: string[]): ClassifiedModels {
  const text: string[] = [];
  const stt: string[] = [];
  const tts: string[] = [];
  for (const id of models) {
    if (STT_RE.test(id)) {
      stt.push(id);
    } else if (TTS_RE.test(id)) {
      tts.push(id);
    } else if (!NON_TEXT_RE.test(id)) {
      text.push(id);
    }
  }
  return { text, stt, tts };
}

/**
 * Compute non-destructive autofill updates from a provider's live catalog.
 * Only populates empty fields so user choices are never overwritten.
 */
export function computeAutofill(
  draft: Preferences,
  provider: string,
  endpoint: string,
  liveModels: string[],
  meta: ProviderCapabilityMeta | undefined,
): { patch: Partial<Preferences>; summary: string[] } {
  const patch: Partial<Preferences> = {};
  const summary: string[] = [];
  if (!meta || liveModels.length === 0) return { patch, summary };

  const classified = classifyModels(liveModels);

  if (
    meta.supports_text &&
    draft.provider === provider &&
    !draft.model.trim() &&
    classified.text.length > 0
  ) {
    patch.model = classified.text[0];
    summary.push(`Texto (${provider} · ${classified.text[0]})`);
  }

  if (meta.supports_voice && classified.stt.length > 0) {
    const voiceEmpty = !draft.voice_provider.trim() || !draft.voice_model.trim();
    const sameVoiceProvider = !draft.voice_provider.trim() || draft.voice_provider === provider;
    if (voiceEmpty && sameVoiceProvider) {
      patch.voice_provider = provider;
      patch.voice_model = classified.stt[0];
      if (!draft.voice_provider.trim()) {
        patch.voice_endpoint = endpoint;
      }
      summary.push(`Voz STT (${provider} · ${classified.stt[0]})`);
    }
  }

  if (meta.supports_tts && classified.tts.length > 0) {
    const ttsEmpty = !draft.tts_provider.trim() || !draft.tts_model.trim();
    const sameTtsProvider = !draft.tts_provider.trim() || draft.tts_provider === provider;
    if (ttsEmpty && sameTtsProvider) {
      patch.tts_provider = provider;
      patch.tts_model = classified.tts[0];
      if (!draft.tts_provider.trim()) {
        patch.tts_endpoint = endpoint;
      }
      summary.push(`Salida TTS (${provider} · ${classified.tts[0]})`);
    }
  }

  return { patch, summary };
}
