import type { Preferences } from "./preferences";
import { useEffect, useRef, useState, type RefObject } from "react";
import { invoke } from "@tauri-apps/api/core";

export type VoicePhase = "idle" | "requesting" | "recording" | "transcribing";
type Session = {
  recorder: MediaRecorder;
  stream: MediaStream;
  context: AudioContext;
  frame: number;
  timer: number;
  cancelled: boolean;
};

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
      bar.style.height = "";
      bar.style.transform = "";
    });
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
      };
      session.current = s;
      const chunks: Blob[] = [];
      let size = 0;
      let partialPending = false;
      let lastPartialAt = performance.now();
      let speechFrames = 0,
        lastSpeech = 0;
      recorder.ondataavailable = (e) => {
        if (e.data.size) {
          chunks.push(e.data);
          size += e.data.size;
        }
        if (profile.realtime && speechFrames >= 5 && size >= 1024 && !partialPending && performance.now() - lastPartialAt >= 3500 && recorder.state === "recording") {
          partialPending = true; lastPartialAt = performance.now();
          const snapshot = new Blob(chunks.slice(), {type:mimeType});
          void snapshot.arrayBuffer().then(buffer => invoke<string>("transcribe_audio", {audio:Array.from(new Uint8Array(buffer)),voiceProvider:profile.voice_provider,voiceModel:profile.voice_model,voiceEndpoint:profile.voice_endpoint})).then(text=>{
            if(id === generation.current && phaseRef.current === "recording" && text.trim()) callbacks.current.onPartial(text.trim());
          }).catch(()=>{}).finally(()=>{partialPending=false});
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
        analyser.getByteTimeDomainData(data);
        let sum = 0;
        for (const sample of data) sum += ((sample - 128) / 128) ** 2;
        const rms = Math.sqrt(sum / data.length);
        if (rms > 0.008 * 2 ** ((50 - profile.sensitivity) / 20)) {
          speechFrames++;
          lastSpeech = performance.now();
        }
        if (
          profile.vad &&
          !profile.hold &&
          speechFrames >= 5 &&
          performance.now() - lastSpeech > 1200 &&
          recorder.state === "recording"
        ) {
          recorder.stop();
          return;
        }
        analyser.getByteFrequencyData(spectrum);
        meter.current
          ?.querySelectorAll<HTMLElement>("i")
          .forEach((bar, index) => {
            const start = Math.floor(
              (index * spectrum.length) /
                (meter.current?.childElementCount || 1),
            );
            const end = Math.max(
              start + 1,
              Math.floor(
                ((index + 1) * spectrum.length) /
                  (meter.current?.childElementCount || 1),
              ),
            );
            let energy = 0;
            for (let bin = start; bin < end; bin++) energy += spectrum[bin];
            const weight =
              Number(bar.style.getPropertyValue("--bar-weight")) || 0.5;
            bar.style.height = `${Math.min(28, 3 + weight * 12 + (energy / (end - start) / 255) * weight * 18)}px`;
            bar.style.transform = "none";
          });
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
          const audio = Array.from(new Uint8Array(await blob.arrayBuffer()));
          const before = performance.now();
          const text = await invoke<string>("transcribe_audio", {
            audio,
            voiceProvider: profile.voice_provider,
            voiceModel: profile.voice_model,
            voiceEndpoint: profile.voice_endpoint,
          });
          try {
            localStorage.setItem(
              "aresdive.transcriptionMs",
              String(Math.round(performance.now() - before)),
            );
          } catch {}
          if (id !== generation.current) return;
          update("idle");
          callbacks.current.onText(text);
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
      recorder.start(250);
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

  function toggle() {
    if (phaseRef.current === "recording") session.current?.recorder.stop();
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
