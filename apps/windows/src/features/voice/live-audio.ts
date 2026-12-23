// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

type Playback = { task: string; pcm: string };

export function useLiveAudio(task: string | null, device: string, suspended: boolean) {
  const [active, setActive] = useState(false);
  useEffect(() => {
    if (!task || suspended) return;
    let closed = false, next = 0, sending = false;
    let stream: MediaStream | undefined;
    let context: AudioContext | undefined;
    const playing = new Set<AudioBufferSourceNode>();
    const interrupt = () => {
      for (const node of playing) node.stop();
      playing.clear();
      next = 0;
    };
    function close() {
      if (closed) return;
      closed = true;
      setActive(false);
      interrupt();
      stream?.getTracks().forEach(track => track.stop());
      void context?.close().catch(() => {});
    }
    function fail() {
      if (closed) return;
      close();
      void invoke("stop_task").catch(() => {});
      void invoke("show_notice", { text: "Audio interrumpido. Revisa el micrófono en Ajustes.", kind: "error", key: "live-mic" }).catch(() => {});
    }
    const subscriptions = [
      listen("live:interrupt", interrupt),
      listen<Playback>("live:play", ({ payload }) => {
        if (closed || payload.task !== task || !context || context.state !== "running") return;
        try {
          const samples = new Int16Array(Uint8Array.from(atob(payload.pcm), c => c.charCodeAt(0)).buffer);
          if (!samples.length) return;
          const buffer = context.createBuffer(1, samples.length, 24000);
          const floats = buffer.getChannelData(0);
          for (let i = 0; i < samples.length; i++) floats[i] = samples[i] / 32768;
          const node = context.createBufferSource();
          node.buffer = buffer;
          node.connect(context.destination);
          node.onended = () => playing.delete(node);
          playing.add(node);
          next = Math.max(context.currentTime, next);
          node.start(next);
          next += buffer.duration;
        } catch { fail(); }
      }),
    ];
    async function start() {
      context = new AudioContext({ sampleRate: 16000 });
      await context.audioWorklet.addModule("/live-pcm.js");
      if (closed) return;
      const media = await navigator.mediaDevices.getUserMedia({
        audio: { deviceId: device ? { exact: device } : undefined, channelCount: 1,
          echoCancellation: true, noiseSuppression: true }, video: false,
      });
      if (closed) { media.getTracks().forEach(track => track.stop()); return; }
      stream = media;
      media.getAudioTracks()[0].onended = fail;
      const processor = new AudioWorkletNode(context, "live-pcm", { numberOfOutputs: 0 });
      processor.onprocessorerror = fail;
      processor.port.onmessage = ({ data }: MessageEvent<ArrayBuffer>) => {
        if (closed || sending || data.byteLength !== 3200) return;
        sending = true;
        void invoke("live_pcm", { task, pcm: Array.from(new Uint8Array(data)) })
          .catch(fail).finally(() => { sending = false; });
      };
      context.createMediaStreamSource(media).connect(processor);
      await context.resume();
      if (!closed) setActive(true);
    }
    void start().catch(fail);
    window.addEventListener("pagehide", close);
    return () => {
      window.removeEventListener("pagehide", close);
      close();
      subscriptions.forEach(p => void p.then(unlisten => unlisten()).catch(() => {}));
    };
  }, [task, device, suspended]);
  return active;
}
