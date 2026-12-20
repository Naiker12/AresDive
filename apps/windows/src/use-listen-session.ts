import { useEffect, useRef, useState, type RefObject } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Preferences } from "./preferences";
import {
  PhraseSegmenter,
  sensitivityToGate,
  type SegmentedPhrase,
} from "./phrase-segmenter";
import { PhraseQueue, SessionQuota } from "./listen-rules";
import { bandEdges, bandLevels, smooth, VOICE_BANDS } from "./voice-meter";

export type ListenSessionState =
  | "off"
  | "requesting"
  | "listening"
  | "capturing"
  | "transcribing";

export type SessionStopReason =
  | "manual"
  | "esc"
  | "lock"
  | "idle"
  | "quota_per_min"
  | "quota_duration"
  | "engine_changed"
  | "error";

type ActiveHandle = {
  stream: MediaStream;
  context: AudioContext;
  node: AudioWorkletNode;
  analyser: AnalyserNode;
  frameRaf: number;
  idleTimer: number;
  segmenter: PhraseSegmenter;
  queue: PhraseQueue<SegmentedPhrase>;
  quota: SessionQuota;
  draining: boolean;
  ducked: boolean;
  stopped: boolean;
  engineKey: string;
};

function invokeTranscribeSessionWav(
  wav: Uint8Array,
  profile: Preferences,
): Promise<string> {
  return invoke<string>("transcribe_audio", wav, {
    headers: {
      "x-aresdive-voice-provider": encodeURIComponent(profile.voice_provider),
      "x-aresdive-voice-model": encodeURIComponent(profile.voice_model),
      "x-aresdive-voice-endpoint": encodeURIComponent(profile.voice_endpoint),
      "x-aresdive-session": "1",
    },
  });
}

/**
 * Continuous hands-free listening session using AudioWorklet + circular PCM16 buffer.
 * Never transmits silence or noise: audio is only sent after local VAD confirms a phrase.
 */
export function useListenSession({
  meter,
  profile,
  speaking,
  onPhrase,
  onNotice,
  onError,
  onStopped,
}: {
  meter: RefObject<HTMLDivElement | null>;
  profile: Preferences;
  speaking: boolean;
  onPhrase: (text: string) => void;
  onNotice: (text: string, kind?: "info" | "warning" | "error") => void;
  onError: (message: string) => void;
  onStopped: (reason: SessionStopReason, message?: string) => void;
}) {
  const [state, setState] = useState<ListenSessionState>("off");
  const stateRef = useRef<ListenSessionState>("off");
  const handleRef = useRef<ActiveHandle | null>(null);
  const generation = useRef(0);
  const profileRef = useRef(profile);
  profileRef.current = profile;
  const speakingRef = useRef(speaking);
  const resumeAtRef = useRef(0);
  const warnedQuotaRef = useRef(false);

  const callbacks = useRef({ onPhrase, onNotice, onError, onStopped });
  callbacks.current = { onPhrase, onNotice, onError, onStopped };

  const setSessionState = (next: ListenSessionState) => {
    stateRef.current = next;
    setState(next);
  };

  useEffect(() => {
    const prevSpeaking = speakingRef.current;
    speakingRef.current = speaking;
    if (speaking) {
      // Drop any audio accumulated while TTS starts speaking.
      handleRef.current?.segmenter.reset();
    } else if (prevSpeaking && !speaking) {
      // Wait ~300 ms after TTS ends to avoid trailing room echo.
      resumeAtRef.current = performance.now() + 300;
    }
  }, [speaking]);

  function resetIdleTimer(h: ActiveHandle) {
    window.clearTimeout(h.idleTimer);
    const minutes = Math.max(1, profileRef.current.session_idle_minutes || 2);
    h.idleTimer = window.setTimeout(() => {
      if (handleRef.current === h && !h.stopped) {
        stop("idle", "Sesión terminada por inactividad.");
      }
    }, minutes * 60_000);
  }

  function cleanup(h: ActiveHandle) {
    h.stopped = true;
    window.clearTimeout(h.idleTimer);
    cancelAnimationFrame(h.frameRaf);
    try {
      h.node.port.postMessage({ type: "stop" });
      h.node.disconnect();
    } catch {}
    h.segmenter.reset();
    h.queue.clear((item) => item.wav.fill(0));
    h.stream.getTracks().forEach((track) => track.stop());
    void h.context.close().catch(() => undefined);
    meter.current?.querySelectorAll<HTMLElement>("i").forEach((bar) => {
      bar.style.transform = "";
    });
    void invoke("report_mic_level", { level: 0 }).catch(() => undefined);
    if (h.ducked) {
      h.ducked = false;
      void invoke("set_audio_ducking", { active: false }).catch(() => undefined);
    }
  }

  function stop(reason: SessionStopReason = "manual", message?: string) {
    generation.current++;
    const current = handleRef.current;
    if (current) {
      handleRef.current = null;
      cleanup(current);
    }
    if (stateRef.current !== "off") {
      setSessionState("off");
      callbacks.current.onStopped(reason, message);
    }
  }

  // Keep live sensitivity, silence window, and quotas in sync; restart cleanly if engine changes.
  useEffect(() => {
    const h = handleRef.current;
    if (!h || h.stopped) return;
    const key = JSON.stringify([
      profile.voice_provider,
      profile.voice_model,
      profile.voice_endpoint,
      profile.microphone,
    ]);
    if (key !== h.engineKey) {
      stop("engine_changed", "El motor o micrófono cambió; se detuvo la sesión.");
      return;
    }
    h.segmenter.updateConfig(
      sensitivityToGate(profile.sensitivity),
      profile.session_silence_ms,
    );
    h.quota.updateLimits(
      profile.session_max_phrases_per_min,
      profile.session_max_minutes,
    );
  }, [
    profile.voice_provider,
    profile.voice_model,
    profile.voice_endpoint,
    profile.microphone,
    profile.sensitivity,
    profile.session_silence_ms,
    profile.session_max_phrases_per_min,
    profile.session_max_minutes,
  ]);

  async function drainQueue(h: ActiveHandle, id: number) {
    if (h.draining || h.stopped || id !== generation.current) return;
    h.draining = true;
    try {
      while (!h.stopped && id === generation.current) {
        const next = h.queue.dequeue();
        if (!next) break;
        const quotaCheck = h.quota.record(Date.now());
        if (!quotaCheck.allowed) {
          next.wav.fill(0);
          if (quotaCheck.reason === "max_duration") {
            stop("quota_duration", "Sesión detenida: límite de duración alcanzado.");
          } else {
            callbacks.current.onNotice(
              "Límite de frases por minuto alcanzado. Espera unos segundos.",
              "warning",
            );
          }
          return;
        }
        if (quotaCheck.warning && !warnedQuotaRef.current) {
          warnedQuotaRef.current = true;
          callbacks.current.onNotice(
            quotaCheck.warning === "near_duration"
              ? "La sesión se acerca a su límite de duración."
              : "Cerca del límite de frases por minuto.",
            "warning",
          );
        }
        setSessionState("transcribing");
        try {
          const text = await invokeTranscribeSessionWav(
            next.wav,
            profileRef.current,
          );
          if (h.stopped || id !== generation.current) return;
          if (text.trim()) {
            callbacks.current.onPhrase(text.trim());
          }
        } catch (err) {
          if (h.stopped || id !== generation.current) return;
          const msg = String(err);
          stop("error", msg);
          callbacks.current.onError(msg);
          return;
        } finally {
          next.wav.fill(0);
        }
      }
    } finally {
      h.draining = false;
      if (!h.stopped && id === generation.current) {
        setSessionState(h.segmenter.isCapturing ? "capturing" : "listening");
      }
    }
  }

  async function start() {
    if (stateRef.current !== "off") return;
    const id = ++generation.current;
    warnedQuotaRef.current = false;
    setSessionState("requesting");

    let stream: MediaStream | undefined;
    let context: AudioContext | undefined;
    try {
      await invoke("stop_speech");
      await invoke("voice_ready");
      if (id !== generation.current) return;

      const p = profileRef.current;
      if (!navigator.mediaDevices?.getUserMedia || typeof AudioWorkletNode === "undefined") {
        throw new Error("El modo sesión requiere AudioWorklet en este WebView.");
      }
      stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          channelCount: 1,
          echoCancellation: true,
          noiseSuppression: p.noise,
          deviceId: p.microphone ? { exact: p.microphone } : undefined,
        },
        video: false,
      });
      if (id !== generation.current) {
        stream.getTracks().forEach((t) => t.stop());
        return;
      }

      context = new AudioContext();
      await context.resume();
      await context.audioWorklet.addModule("/voice-worklet.js");
      if (id !== generation.current) {
        stream.getTracks().forEach((t) => t.stop());
        await context.close().catch(() => undefined);
        return;
      }

      const source = context.createMediaStreamSource(stream);
      const analyser = context.createAnalyser();
      analyser.fftSize = 256;
      const node = new AudioWorkletNode(context, "aresdive-voice-processor");
      source.connect(analyser);
      source.connect(node);

      const segmenter = new PhraseSegmenter({
        enterThreshold: sensitivityToGate(p.sensitivity),
        hysteresis: 0.7,
        startFrames: 5,
        preAudioMs: 300,
        silenceMs: p.session_silence_ms,
        minDurationMs: 400,
        maxDurationMs: 20_000,
      });

      const h: ActiveHandle = {
        stream,
        context,
        node,
        analyser,
        frameRaf: 0,
        idleTimer: 0,
        segmenter,
        queue: new PhraseQueue<SegmentedPhrase>(3),
        quota: new SessionQuota(
          p.session_max_phrases_per_min,
          p.session_max_minutes,
        ),
        draining: false,
        ducked: false,
        stopped: false,
        engineKey: JSON.stringify([
          p.voice_provider,
          p.voice_model,
          p.voice_endpoint,
          p.microphone,
        ]),
      };
      handleRef.current = h;

      node.port.onmessage = (event: MessageEvent<{ type: string; pcm?: ArrayBuffer }>) => {
        if (h.stopped || id !== generation.current) return;
        if (event.data?.type !== "frame" || !event.data.pcm) return;
        const frame = new Int16Array(event.data.pcm);
        if (speakingRef.current || performance.now() < resumeAtRef.current) {
          frame.fill(0);
          return;
        }
        const wasCapturing = h.segmenter.isCapturing;
        const phrase = h.segmenter.pushFrame(frame);
        frame.fill(0);

        if (h.segmenter.isCapturing && !wasCapturing) {
          resetIdleTimer(h);
          if (!h.draining) setSessionState("capturing");
        }
        if (phrase) {
          resetIdleTimer(h);
          const { dropped } = h.queue.enqueue(phrase);
          if (dropped) {
            phrase.wav.fill(0);
            callbacks.current.onNotice(
              "Cola de frases llena (máx. 3). Espera un momento.",
              "warning",
            );
          } else {
            void drainQueue(h, id);
          }
        }
      };

      const spectrum = new Uint8Array(analyser.frequencyBinCount);
      const edges = bandEdges(analyser.frequencyBinCount, VOICE_BANDS);
      const smoothed = new Float32Array(VOICE_BANDS);
      const reducedMotion = window.matchMedia(
        "(prefers-reduced-motion: reduce)",
      ).matches;
      let lastFrameAt = performance.now();
      let lastLevelEmitAt = 0;

      const animate = () => {
        if (h.stopped || id !== generation.current) return;
        const now = performance.now();
        const dtMs = now - lastFrameAt;
        lastFrameAt = now;

        const durationCheck = h.quota.check(Date.now());
        if (!durationCheck.allowed && durationCheck.reason === "max_duration") {
          stop("quota_duration", "Sesión detenida: límite de duración alcanzado.");
          return;
        }

        analyser.getByteFrequencyData(spectrum);
        const levels = bandLevels(spectrum, edges);
        smooth(smoothed, levels, dtMs, 60, 180);

        const bars = meter.current?.querySelectorAll<HTMLElement>("i");
        if (bars && bars.length > 0 && h.segmenter.isCapturing) {
          const avg = Math.min(1, h.segmenter.currentRms / Math.max(sensitivityToGate(profileRef.current.sensitivity) * 4, 0.05));
          bars.forEach((bar, idx) => {
            const bandIdx = Math.min(
              smoothed.length - 1,
              Math.floor((idx * smoothed.length) / bars.length),
            );
            const val = reducedMotion ? avg : smoothed[bandIdx];
            const scale = Math.max(0.12, Math.min(1, 0.14 + val * 0.95));
            bar.style.transform = `scaleY(${scale.toFixed(3)})`;
          });
        }

        if (now - lastLevelEmitAt >= 33) {
          lastLevelEmitAt = now;
          const gate = sensitivityToGate(profileRef.current.sensitivity);
          const lvl = speakingRef.current
            ? 0
            : Math.min(1, h.segmenter.currentRms / Math.max(gate * 4, 0.05));
          void invoke("report_mic_level", { level: lvl }).catch(() => undefined);
        }

        h.frameRaf = requestAnimationFrame(animate);
      };

      if (p.ducking) {
        h.ducked = true;
        void invoke("set_audio_ducking", { active: true }).catch(() => undefined);
      }

      resetIdleTimer(h);
      setSessionState("listening");
      animate();
    } catch (error) {
      stream?.getTracks().forEach((t) => t.stop());
      if (context) void context.close().catch(() => undefined);
      if (id !== generation.current) return;
      setSessionState("off");
      const name = error instanceof DOMException ? error.name : "";
      const message =
        name === "NotAllowedError"
          ? "Permite el micrófono para iniciar la sesión continua."
          : name === "NotFoundError"
            ? "No se encontró un micrófono conectado."
            : name === "NotReadableError"
              ? "El micrófono está ocupado o no se puede abrir."
              : String(error);
      callbacks.current.onError(message);
    }
  }

  function toggle() {
    if (stateRef.current === "off") void start();
    else stop("manual");
  }

  useEffect(
    () => () => {
      generation.current++;
      const current = handleRef.current;
      if (current) {
        handleRef.current = null;
        cleanup(current);
      }
    },
    [],
  );

  return { state, active: state !== "off", start, stop, toggle };
}
