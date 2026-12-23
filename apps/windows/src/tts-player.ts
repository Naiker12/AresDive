// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { invoke } from "@tauri-apps/api/core";

let activeAudio: HTMLAudioElement | null = null;
let activeUrl: string | null = null;
let playGen = 0;

/** Stop any in-memory cloud TTS playback immediately and release its blob URL. */
export function stopCloudTts(): void {
  playGen++;
  if (activeAudio) {
    activeAudio.pause();
    activeAudio.src = "";
    activeAudio = null;
  }
  if (activeUrl) {
    URL.revokeObjectURL(activeUrl);
    activeUrl = null;
  }
}

/** Synthesize speech via the authenticated local brain and play strictly in memory. */
export async function playCloudTts(text: string, volumePct: number): Promise<void> {
  stopCloudTts();
  const gen = playGen;
  const raw = await invoke<ArrayBuffer | Uint8Array>("synthesize_speech", { text });
  if (gen !== playGen) return;
  const bytes = raw instanceof Uint8Array ? raw : new Uint8Array(raw);
  const blob = new Blob([bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer], {
    type: "audio/mpeg",
  });
  const url = URL.createObjectURL(blob);
  const audio = new Audio(url);
  audio.volume = Math.max(0, Math.min(1, volumePct / 100));
  activeAudio = audio;
  activeUrl = url;
  await new Promise<void>((resolve, reject) => {
    const cleanup = () => {
      if (activeAudio === audio) {
        activeAudio = null;
      }
      if (activeUrl === url) {
        URL.revokeObjectURL(url);
        activeUrl = null;
      }
    };
    audio.onended = () => {
      cleanup();
      resolve();
    };
    audio.onerror = () => {
      cleanup();
      reject(new Error("No se pudo reproducir el audio TTS."));
    };
    void audio.play().catch((err) => {
      cleanup();
      reject(err);
    });
  });
}
