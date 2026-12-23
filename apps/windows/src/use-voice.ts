// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import type { Preferences } from "./app/preferences";
import { useEffect, useRef, useState, type RefObject } from "react";
import { invoke } from "@tauri-apps/api/core";
import { bandEdges, bandLevels, smooth, VOICE_BANDS } from "./voice-meter";

export type VoicePhase = "idle" | "requesting" | "recording" | "transcribing";
type Session = {
  recorder: MediaRecorder;
  stream: MediaStream;
  context: AudioContext;
  frame: number;
  timer: number;
  cancelled: boolean;
  ducked: boolean;
};

/** Send raw audio bytes over Tauri IPC without JSON number-array serialization. */
function invokeTranscribeRaw(
  bytes: ArrayBuffer,
  profile: Preferences,
): Promise<string> {
  return invoke<string>("transcribe_audio", new Uint8Array(bytes), {
    headers: {
      "x-aresdive-voice-provider": encodeURIComponent(profile.voice_provider),
      "x-aresdive-voice-model": encodeURIComponent(profile.voice_model),
      "x-aresdive-voice-endpoint": encodeURIComponent(profile.voice_endpoint),
    },
  });
}

export function useVoice({
  meter,
  profile,
  onText,
  onPartial,
  onError,
}: {
  profile: Preferences;
  meter: RefObject<HTMLDivElement | null>;
  onText: (text: string) => void;
  onPartial: (text: string) => void;
  onError: (message: string) => void;
}) {
  const [phase, setPhase] = useState<VoicePhase>("idle");
  const phaseRef = useRef<VoicePhase>("idle");
  const session = useRef<Session | null>(null);
  const generation = useRef(0);
  const callbacks = useRef({ onText, onPartial, onError });
  callbacks.current = { onText, onPartial, onError };
  const update = (next: VoicePhase) => {
    phaseRef.current = next;
    setPhase(next);
  };

  function cleanup(s: Session) {
    clearTimeout(s.timer);
    cancelAnimationFrame(s.frame);
    s.stream.getTracks().forEach((track) => track.stop());
    void s.context.close().catch(() => undefined);
    meter.current?.querySelectorAll<HTMLElement>("i").forEach((bar) => {
      bar.style.transform = "";
    });
    if (s.ducked) {
      s.ducked = false;
      void invoke("set_audio_ducking", { active: false }).catch(() => undefined);
    }
  }

  function cancel() {
    generation.current++;
    const current = session.current;
    if (current) {
      current.cancelled = true;
      if (current.recorder.state !== "inactive") current.recorder.stop();
      cleanup(current);
      session.current = null;
    }
    update("idle");
  }

  async function start() {
    if (phaseRef.current !== "idle") return;
    const id = ++generation.current;
    callbacks.current.onPartial("");
    update("requesting");
    let stream: MediaStream | undefined;
    let context: AudioContext | undefined;
    try {
      await invoke("stop_speech");
      await invoke("voice_ready");
      if (id !== generation.current) return;
      if (
        !navigator.mediaDevices?.getUserMedia ||
        typeof MediaRecorder === "undefined"
      )
        throw new Error(
          "La captura de audio no está disponible en este WebView.",
        );
      stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          channelCount: 1,
          echoCancellation: true,
          noiseSuppression: profile.noise,
          deviceId: profile.microphone
            ? { exact: profile.microphone }
            : undefined,
        },
        video: false,
      });
      if (id !== generation.current) {
        stream.getTracks().forEach((track) => track.stop());
        return;
      }
      const mimeType = [
        "audio/webm;codecs=opus",
        "audio/webm",
        "audio/ogg;codecs=opus",
        "audio/mp4",
      ].find((type) => MediaRecorder.isTypeSupported(type));
      if (!mimeType)
        throw new Error("No hay un formato de grabación compatible.");
      context = new AudioContext();
      await context.resume();
      if (id !== generation.current) {
        stream.getTracks().forEach((track) => track.stop());
        await context.close();
        return;
      }
      const source = context.createMediaStreamSource(stream);
      const analyser = context.createAnalyser();
      analyser.fftSize = 256;
      source.connect(analyser);
      const data = new Uint8Array(analyser.fftSize);
      const spectrum = new Uint8Array(analyser.frequencyBinCount);
      const edges = bandEdges(analyser.frequencyBinCount, VOICE_BANDS);
      const smoothed = new Float32Array(VOICE_BANDS);
      const reducedMotion = window.matchMedia(
        "(prefers-reduced-motion: reduce)",
      ).matches;
      const recorder = new MediaRecorder(stream, {
        mimeType,
        audioBitsPerSecond: 64000,
      });
      const s: Session = {
        recorder,
        stream,
        context,
        frame: 0,
        timer: 0,
        cancelled: false,
        ducked: false,
      };
      session.current = s;
      const chunks: Blob[] = [];
      let size = 0;
      let partialPending = false;
      let lastPartialAt = performance.now();
      let lastFrameAt = performance.now();
      let speechFrames = 0;
      let lastSpeech = 0;
      recorder.ondataavailable = (e) => {
        if (e.data.size) {
          chunks.push(e.data);
          size += e.data.size;
        }
        if (
          profile.realtime &&
          speechFrames >= 5 &&
          size >= 1024 &&
          !partialPending &&
          performance.now() - lastPartialAt >= 3500 &&
          recorder.state === "recording"
        ) {
          partialPending = true;
          lastPartialAt = performance.now();
          const snapshot = new Blob(chunks.slice(), { type: mimeType });
          void snapshot
            .arrayBuffer()
            .then((buffer) => invokeTranscribeRaw(buffer, profile))
            .then((text) => {
              if (
                id === generation.current &&
                phaseRef.current === "recording" &&
                text.trim()
              )
                callbacks.current.onPartial(text.trim());
            })
            .catch(() => {})
            .finally(() => {
              partialPending = false;
            });
        }
        if (size > 2 * 1024 * 1024) {
          s.cancelled = true;
          recorder.stop();
          callbacks.current.onError(
            "La grabación es demasiado grande. Intenta una petición más corta.",
          );
        }
      };
      const frame = () => {
        const now = performance.now();
        const dtMs = now - lastFrameAt;
        lastFrameAt = now;

        analyser.getByteTimeDomainData(data);
        let sum = 0;
        for (const sample of data) sum += ((sample - 128) / 128) ** 2;
        const rms = Math.sqrt(sum / data.length);
        const gate = 0.008 * 2 ** ((50 - profile.sensitivity) / 20);
        const speechDetected = rms > gate;
        if (speechDetected) {
          speechFrames++;
          lastSpeech = now;
        }
        if (
          profile.vad &&
          !profile.hold &&
          speechFrames >= 5 &&
          now - lastSpeech > 1200 &&
          recorder.state === "recording"
        ) {
          recorder.stop();
          return;
        }
        analyser.getByteFrequencyData(spectrum);
        const levels = bandLevels(spectrum, edges);
        smooth(smoothed, levels, dtMs, 60, 180);

        const bars = meter.current?.querySelectorAll<HTMLElement>("i");
        if (bars && bars.length > 0) {
          const avgLevel = Math.min(1, rms / Math.max(gate * 4, 0.05));
          bars.forEach((bar, index) => {
            const bandIdx = Math.min(
              smoothed.length - 1,
              Math.floor((index * smoothed.length) / bars.length),
            );
            const val = reducedMotion ? avgLevel : smoothed[bandIdx];
            const scale = Math.max(0.12, Math.min(1, 0.14 + val * 0.95));
            bar.style.transform = `scaleY(${scale.toFixed(3)})`;
          });
        }

        s.frame = requestAnimationFrame(frame);
      };
      recorder.onstop = async () => {
        cleanup(s);
        if (session.current === s) session.current = null;
        if (s.cancelled || id !== generation.current) {
          if (id === generation.current) update("idle");
          return;
        }
        if (speechFrames < 5) {
          update("idle");
          callbacks.current.onError(
            "No detecté voz. Acércate al micrófono y vuelve a intentarlo.",
          );
          return;
        }
        update("transcribing");
        try {
          const blob = new Blob(chunks, { type: mimeType });
          const buffer = await blob.arrayBuffer();
          const text = await invokeTranscribeRaw(buffer, profile);
          if (id !== generation.current) return;
          update("idle");
          if (text.trim()) callbacks.current.onText(text.trim());
          else callbacks.current.onError("No detecté voz.");
        } catch (error) {
          if (id === generation.current) {
            update("idle");
            callbacks.current.onError(String(error));
          }
        }
      };
      recorder.onerror = () => {
        s.cancelled = true;
        cleanup(s);
        if (id === generation.current) {
          update("idle");
          callbacks.current.onError("No se pudo grabar el micrófono.");
        }
      };
      stream.getAudioTracks()[0]?.addEventListener("ended", () => {
        if (id !== generation.current || recorder.state === "inactive") return;
        cancel();
        callbacks.current.onError("Micrófono desconectado.");
      }, { once: true });
      recorder.start(250);
      if (profile.ducking) {
        s.ducked = true;
        void invoke("set_audio_ducking", { active: true }).catch(() => undefined);
      }
      update("recording");
      frame();
      s.timer = window.setTimeout(() => {
        if (recorder.state === "recording") recorder.stop();
      }, 20000);
    } catch (error) {
      stream?.getTracks().forEach((track) => track.stop());
      if (context) void context.close().catch(() => undefined);
      if (id !== generation.current) return;
      update("idle");
      const name = error instanceof DOMException ? error.name : "";
      const message =
        name === "NotAllowedError"
          ? "Permite el micrófono para hablar con AresDive."
          : name === "NotFoundError"
            ? "No se encontró un micrófono conectado."
            : name === "NotReadableError"
              ? "El micrófono está ocupado o no se puede abrir."
              : String(error);
      callbacks.current.onError(message);
    }
  }

  useEffect(() => {
    if (phase !== "requesting" && phase !== "transcribing") return;
    const id = generation.current;
    const timer = window.setTimeout(() => {
      if (id !== generation.current || phaseRef.current !== phase) return;
      cancel();
      callbacks.current.onError("La voz tardó demasiado.");
    }, phase === "requesting" ? 12000 : 30000);
    return () => window.clearTimeout(timer);
  }, [phase]);

  function toggle() {
    if (phaseRef.current === "recording") {
      const recorder = session.current?.recorder;
      if (recorder?.state === "recording") recorder.stop();
    }
    else if (phaseRef.current === "idle") void start();
  }

  useEffect(
    () => () => {
      generation.current++;
      const current = session.current;
      if (current) {
        current.cancelled = true;
        if (current.recorder.state !== "inactive") current.recorder.stop();
        cleanup(current);
      }
    },
    [],
  );
  function hold(pressed: boolean) {
    if (pressed) {
      if (phaseRef.current === "idle") void start();
    } else if (phaseRef.current === "requesting") cancel();
    else if (phaseRef.current === "recording") toggle();
  }
  return { phase, toggle, cancel, hold };
}
