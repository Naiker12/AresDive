// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { FrameBand } from "@/components/frame-rail";
import {
  AnthropicMark,
  GeminiMark,
  GroqMark,
  OllamaMark,
  OpenAIMark,
  OpenRouterMark,
  WhisperMark,
} from "@/components/provider-icons";
import { PROVIDERS } from "@/data/landing-content";

const PROVIDER_ICONS = {
  OpenAI: OpenAIMark,
  Anthropic: AnthropicMark,
  Gemini: GeminiMark,
  Groq: GroqMark,
  OpenRouter: OpenRouterMark,
  Ollama: OllamaMark,
  "Whisper local": WhisperMark,
} as const;

export function TrustStrip() {
  return (
    <FrameBand>
      <div className="trust-strip">
        <p className="trust-label">
          Funciona con el proveedor de IA y motor de voz que tú elijas
        </p>
        <div className="trust-row">
          {PROVIDERS.map((provider) => {
            const Icon = PROVIDER_ICONS[provider.name];
            return (
              <div key={provider.name} className="trust-item">
                <Icon className="size-4 flex-none" />
                <span>{provider.name}</span>
                <span className="text-[11px] font-medium text-[var(--muted)] rounded-full bg-[#f4f4f7] px-2 py-0.5 hidden sm:inline">
                  {provider.tag}
                </span>
              </div>
            );
          })}
        </div>
      </div>
    </FrameBand>
  );
}
