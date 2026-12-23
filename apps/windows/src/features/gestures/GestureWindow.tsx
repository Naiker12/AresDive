// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openCamera } from "./camera";
import { createMapper } from "./mapping";
import type { GestureState } from "./machine";

const status: Record<GestureState, string> = {
  off: "Cámara apagada", idle: "Muestra la palma durante 1 s", active: "Control activo · Puño para parar", dragging: "Arrastrando",
};

export function GestureWindow() {
  const video = useRef<HTMLVideoElement>(null);
  const [message, setMessage] = useState("Preparando cámara local…");
  const [stats, setStats] = useState("");
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    const element = video.current!;
    const controller = new AbortController();
    const { signal } = controller;
    const worker = new Worker(new URL("./recognizer.worker.ts", import.meta.url), { type: "module" });
    const { camera, zone, pinch } = JSON.parse(localStorage.getItem("gesture-options") || "{}");
    const mapper = () => createMapper((zone || 70) / 100, (pinch || 25) / 100);
    let map = mapper(), busy = false, last = 0, frames = 0, start = performance.now();
    let timer = 0;
    function close() {
      window.clearTimeout(timer);
      controller.abort();
      worker.terminate();
      void invoke("gesture_frame", { actions: [{ type: "release_all" }] }).catch(() => {});
    }
    function fail() {
      if (signal.aborted) return;
      close();
      setMessage(status.off);
      setStats("Revisa el permiso de cámara y los archivos locales.");
    }
    async function next(time: number) {
      if (signal.aborted) return;
      try {
        const bitmap = await createImageBitmap(element);
        if (signal.aborted) return bitmap.close();
        worker.postMessage({ bitmap, time }, [bitmap]);
      } catch { fail(); }
    }
    worker.onerror = fail;
    worker.onmessage = async ({ data }) => {
      if (signal.aborted) return;
      try {
        if (data.error) return fail();
        if (data.ready) {
          const track = await openCamera(element, camera || "", signal);
          if (!track || signal.aborted) return;
          track.onended = fail;
        } else {
          if (performance.now() - data.time > 500) return fail();
          if (data.time - last > 500) map = mapper();
          last = data.time;
          const result = map(data.points, data.label, data.time, busy);
          busy = await invoke<boolean>("gesture_frame", { actions: result.commands });
          if (signal.aborted) return;
          setMessage(busy ? "En pausa · Puño para detener" : status[result.state]);
          const now = performance.now();
          frames++;
          if (now - start >= 1000) {
            setStats(Math.round(frames * 1000 / (now - start)) + " fps · " + Math.round(now - data.time) + " ms");
            start = now;
            frames = 0;
          }
        }
        window.clearTimeout(timer);
        timer = window.setTimeout(fail, 2500);
        element.requestVideoFrameCallback(next);
      } catch { fail(); }
    };
    return close;
  }, [retry]);
  return <main style={{ padding: 10, textAlign: "center", background: "#101820", color: "#fff", height: "100vh" }}>
    <video ref={video} muted playsInline style={{ width: "100%", height: 166, transform: "scaleX(-1)", objectFit: "contain" }} />
    <div role="status">{message}</div>
    <small>{stats}</small>
    {message === status.off && <button onClick={() => setRetry(retry + 1)}>Reintentar</button>}
  </main>;
}
