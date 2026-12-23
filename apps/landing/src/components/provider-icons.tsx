// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import type { ComponentType } from "react";
import openaiSvg from "@/assets/svgl/openai.svg";
import anthropicSvg from "@/assets/svgl/anthropic.svg";
import geminiSvg from "@/assets/svgl/gemini.svg";
import openrouterSvg from "@/assets/svgl/openrouter.svg";
import azureSvg from "@/assets/svgl/azure.svg";
import awsSvg from "@/assets/svgl/aws.svg";
import googleCloudSvg from "@/assets/svgl/google-cloud.svg";
import deepseekSvg from "@/assets/svgl/deepseek.svg";
import mistralSvg from "@/assets/svgl/mistral.svg";
import cohereSvg from "@/assets/svgl/cohere.svg";
import groqSvg from "@/assets/svgl/groq.svg";
import perplexitySvg from "@/assets/svgl/perplexity.svg";
import xaiSvg from "@/assets/svgl/xai.svg";
import huggingfaceSvg from "@/assets/svgl/huggingface.svg";
import replicateSvg from "@/assets/svgl/replicate.svg";
import nvidiaSvg from "@/assets/svgl/nvidia.svg";
import cloudflareSvg from "@/assets/svgl/cloudflare.svg";
import ollamaSvg from "@/assets/svgl/ollama.svg";

type IconProps = { className?: string };

function svglMark(src: string, alt: string): ComponentType<IconProps> {
  return function SvglLogo({ className = "size-5" }: IconProps) {
    return (
      <img
        src={src}
        alt={alt}
        width={20}
        height={20}
        loading="lazy"
        decoding="async"
        className={`${className} object-contain select-none`}
      />
    );
  };
}

/* Official logos downloaded from https://svgl.app/ */
export const OpenAIMark = svglMark(openaiSvg, "OpenAI");
export const AnthropicMark = svglMark(anthropicSvg, "Anthropic");
export const GeminiMark = svglMark(geminiSvg, "Google Gemini");
export const OpenRouterMark = svglMark(openrouterSvg, "OpenRouter");
export const AzureMark = svglMark(azureSvg, "Azure OpenAI");
export const BedrockMark = svglMark(awsSvg, "Amazon Bedrock");
export const VertexMark = svglMark(googleCloudSvg, "Google Vertex AI");
export const DeepSeekMark = svglMark(deepseekSvg, "DeepSeek");
export const MistralMark = svglMark(mistralSvg, "Mistral");
export const CohereMark = svglMark(cohereSvg, "Cohere");
export const GroqMark = svglMark(groqSvg, "Groq");
export const TogetherMark = ({ className = "size-5" }: IconProps) => (
  <svg viewBox="0 0 24 24" fill="none" aria-hidden="true" className={className}>
    <circle cx="8" cy="8" r="3.2" fill="#0F6FFF" />
    <circle cx="16" cy="8" r="3.2" fill="#0F6FFF" opacity="0.52" />
    <circle cx="8" cy="16" r="3.2" fill="#0F6FFF" opacity="0.52" />
    <circle cx="16" cy="16" r="3.2" fill="#0F6FFF" />
  </svg>
);
export const PerplexityMark = svglMark(perplexitySvg, "Perplexity");
export const XAIMark = svglMark(xaiSvg, "xAI");
export const HuggingFaceMark = svglMark(huggingfaceSvg, "Hugging Face");
export const ReplicateMark = svglMark(replicateSvg, "Replicate");
export const NvidiaMark = svglMark(nvidiaSvg, "NVIDIA NIM");
export const CloudflareMark = svglMark(cloudflareSvg, "Cloudflare Workers AI");
export const OllamaMark = svglMark(ollamaSvg, "Ollama");

/* Crisp bespoke geometric SVG marks for engines not listed on SVGL */
export const FireworksMark = ({ className = "size-5" }: IconProps) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" aria-hidden="true" className={className}>
    <path d="M12 2.8v5.4M12 15.8v5.4M2.8 12h5.4M15.8 12h5.4M5.6 5.6l3.8 3.8M14.6 14.6l3.8 3.8M18.4 5.6l-3.8 3.8M9.4 14.6l-3.8 3.8" />
    <circle cx="12" cy="12" r="2.2" fill="currentColor" stroke="none" />
  </svg>
);

export const CerebrasMark = ({ className = "size-5" }: IconProps) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" aria-hidden="true" className={className}>
    <path d="M17.2 7.2a6.8 6.8 0 1 0 0 9.6" />
    <path d="M14.5 9.8a3.2 3.2 0 1 0 0 4.4" opacity="0.7" />
    <circle cx="18.5" cy="12" r="1.5" fill="currentColor" stroke="none" />
  </svg>
);

export const SambaNovaMark = ({ className = "size-5" }: IconProps) => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
    <path d="M12 2.6 15.2 9l6.4 3-6.4 3-3.2 6.4L8.8 15 2.4 12l6.4-3L12 2.6Z" />
    <circle cx="12" cy="12" r="2.2" fill="#ffffff" />
  </svg>
);

export const LMStudioMark = ({ className = "size-5" }: IconProps) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className={className}>
    <rect x="3.5" y="4.5" width="17" height="15" rx="3.2" />
    <path d="M7.5 14.5v-5l2.5 3 2.5-3v5M16 9.5v5" />
  </svg>
);

export const VLLMMark = ({ className = "size-5" }: IconProps) => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
    <path d="M4.2 5.2h4.2l4.2 13.6H9L4.2 5.2Zm8.8 13.6 3.5-13.6h3.8L16.5 18.8H13Z" />
  </svg>
);

export const LlamaCppMark = ({ className = "size-5" }: IconProps) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className={className}>
    <path d="M6.5 7.5 4 12l2.5 4.5M17.5 7.5 20 12l-2.5 4.5M13.5 6.5l-3 11" />
  </svg>
);

export const ElevenLabsMark = ({ className = "size-5" }: IconProps) => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
    <rect x="7" y="4" width="3.5" height="16" rx="1.2" />
    <rect x="13.5" y="4" width="3.5" height="16" rx="1.2" />
  </svg>
);

export const WhisperMark = ({ className = "size-5" }: IconProps) => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
    <rect x="3" y="10" width="2.4" height="4" rx="1.2" />
    <rect x="7" y="6.5" width="2.4" height="11" rx="1.2" />
    <rect x="11" y="3.5" width="2.4" height="17" rx="1.2" />
    <rect x="15" y="7" width="2.4" height="10" rx="1.2" />
    <rect x="19" y="9.5" width="2.4" height="5" rx="1.2" />
  </svg>
);

export const CustomAPIMark = ({ className = "size-5" }: IconProps) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className={className}>
    <circle cx="7" cy="12" r="2.6" />
    <circle cx="17" cy="7" r="2.2" />
    <circle cx="17" cy="17" r="2.2" />
    <path d="M9.4 10.9 15 8M9.4 13.1 15 16" />
  </svg>
);

export const ALL_PROVIDER_MARKS: Record<string, ComponentType<IconProps>> = {
  OpenAI: OpenAIMark,
  Anthropic: AnthropicMark,
  "Google Gemini": GeminiMark,
  OpenRouter: OpenRouterMark,
  "Azure OpenAI": AzureMark,
  "Amazon Bedrock": BedrockMark,
  "Google Vertex AI": VertexMark,
  DeepSeek: DeepSeekMark,
  Mistral: MistralMark,
  Cohere: CohereMark,
  Groq: GroqMark,
  "Together AI": TogetherMark,
  "Fireworks AI": FireworksMark,
  Perplexity: PerplexityMark,
  xAI: XAIMark,
  Cerebras: CerebrasMark,
  SambaNova: SambaNovaMark,
  "Hugging Face": HuggingFaceMark,
  Replicate: ReplicateMark,
  "NVIDIA NIM": NvidiaMark,
  "Cloudflare Workers AI": CloudflareMark,
  Ollama: OllamaMark,
  "LM Studio": LMStudioMark,
  vLLM: VLLMMark,
  "llama.cpp": LlamaCppMark,
  ElevenLabs: ElevenLabsMark,
  "Whisper local": WhisperMark,
  "API compatible personalizada": CustomAPIMark,
};
