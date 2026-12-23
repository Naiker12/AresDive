// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Button } from "@/components/ui/button";

type TelemetrySnapshot = {
  timings_ms: Record<string, number | null> | null;
  usage: Record<string, number> | null;
  transcription_ms: number | null;
};

type SystemInfo = {
  cpu_ghz: number | null;
  cpu_name: string;
};

type Accelerators = {
  npu: number | null;
  detected: boolean | null;
  gpu: number | null;
  gpuName?: string | null;
  npuName?: string | null;
};

type Sample = Accelerators & {
  cpu: number | null;
  appCpu: number | null;
  appWorking: number;
  appPrivate: number;
  appThreads: number;
  ram: number;
  used: number;
  total: number;
};

function Graph({
  title,
  headline,
  values,
  secondaryValues,
  maxValue = 100,
  detail,
}: {
  title: string;
  headline: string;
  values: number[];
  secondaryValues?: number[];
  maxValue?: number;
  detail: string;
}) {
  const safeMax = Math.max(1, maxValue);
  const toPoints = (arr: number[]) =>
    arr
      .map((v, i) => [
        (39 - arr.length + i) * 6,
        65 - Math.min(1, Math.max(0, v / safeMax)) * 60,
      ].join(","))
      .join(" ");
  const points = toPoints(values);
  const secPoints = secondaryValues ? toPoints(secondaryValues) : "";
  return (
    <article>
      <strong>{title}</strong>
      <div className="perf-headline">{headline}</div>
      <svg viewBox="0 0 234 68" preserveAspectRatio="none" aria-hidden>
        {[5, 20, 35, 50, 65].map((y) => (
          <path key={y} d={"M0 " + y + "h234"} stroke="var(--border)" />
        ))}
        {values.length > 0 && (
          <>
            <polygon
              points={(39 - values.length) * 6 + ",68 " + points + " 228,68"}
              fill="currentColor"
              opacity=".14"
            />
            <polyline
              points={points}
              fill="none"
              stroke="currentColor"
              strokeWidth="2"
            />
          </>
        )}
        {secondaryValues && secondaryValues.length > 0 && (
          <polyline
            points={secPoints}
            fill="none"
            stroke="#a855f7"
            strokeWidth="1.7"
          />
        )}
      </svg>
      <small className="truncate" title={detail}>{detail}</small>
    </article>
  );
}

export function Performance({
  lowPowerMode = false,
  providerName = "",
  hwAcceleration = false,
}: {
  lowPowerMode?: boolean;
  providerName?: string;
  hwAcceleration?: boolean;
}) {
  const [samples, setSamples] = useState<Sample[]>([]);
  const [paused, setPaused] = useState(false);
  const [error, setError] = useState(false);
  const [sysInfo, setSysInfo] = useState<SystemInfo>({ cpu_ghz: null, cpu_name: "" });
  const [telemetry, setTelemetry] = useState<TelemetrySnapshot>({
    timings_ms: null,
    usage: null,
    transcription_ms: null,
  });

  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    let unlistenTelemetry: (() => void) | undefined;
    void invoke<SystemInfo>("system_info")
      .then((info) => {
        if (active) setSysInfo(info);
      })
      .catch(() => undefined);
    void invoke<TelemetrySnapshot>("telemetry_snapshot")
      .then((snap) => {
        if (active) setTelemetry(snap);
      })
      .catch(() => undefined);
    void listen<TelemetrySnapshot>("telemetry:updated", ({ payload }) => {
      if (active) setTelemetry(payload);
    }).then((fn) => {
      if (active) unlistenTelemetry = fn;
      else fn();
    });
    return () => {
      active = false;
      unlistenTelemetry?.();
    };
  }, []);

  useEffect(() => {
    if (paused || !isTauri()) return;
    let active = true;
    let unlisten: (() => void) | undefined;
    void listen<Sample>("perf-sample", ({ payload }) => {
      if (!active || document.hidden) return;
      setError(false);
      setSamples((old) => [...old.slice(-38), payload]);
    })
      .then((fn) => {
        if (active) {
          unlisten = fn;
          return invoke("set_perf_streaming", { enabled: true, lowPower: lowPowerMode });
        }
        fn();
      })
      .catch(() => {
        if (active) setError(true);
      });
    return () => {
      active = false;
      unlisten?.();
      void invoke("set_perf_streaming", { enabled: false }).catch(() => undefined);
    };
  }, [paused, lowPowerMode]);

  const last = samples.at(-1);
  const gb = (n: number) => (n / 2 ** 30).toFixed(1);
  const times = telemetry.timings_ms ?? {};
  const usage = telemetry.usage ?? {};
  let inferenceHistory: number[] = [];
  let latencyHistory: number[] = [];
  try {
    const raw = JSON.parse(localStorage.getItem("aresdive.inferenceHistory") || "[]");
    if (Array.isArray(raw)) {
      inferenceHistory = raw.filter((v): v is number => typeof v === "number" && Number.isFinite(v) && v >= 0);
    }
  } catch { }
  try {
    const rawLat = JSON.parse(localStorage.getItem("aresdive.apiLatencyHistory") || "[]");
    if (Array.isArray(rawLat)) {
      latencyHistory = rawLat.filter((v): v is number => typeof v === "number" && Number.isFinite(v) && v >= 0);
    }
  } catch {}

  const maxTok = Math.max(10, ...inferenceHistory);
  const sparkPoints = inferenceHistory
    .map((v, i) => [
      inferenceHistory.length > 1 ? (i * 234) / (inferenceHistory.length - 1) : 117,
      62 - (v / maxTok) * 54,
    ].join(","))
    .join(" ");

  const ms = (v: unknown) => (typeof v === "number" ? Math.round(v) + " ms" : "—");
  const tok = (v: unknown) =>
    typeof v === "number" && Number.isFinite(v) ? v.toLocaleString("es") : "—";

  const cpuValues = samples.flatMap((s) => (s.cpu === null ? [] : [s.cpu]));
  const gpuValues = samples.flatMap((s) => (s.gpu === null ? [] : [s.gpu]));
  const npuValues = samples.flatMap((s) => (s.npu === null ? [] : [s.npu]));
  const lastLat =
    typeof times.inference_to_first_command === "number"
      ? Math.round(times.inference_to_first_command)
      : latencyHistory.at(-1) ?? null;

  return (
    <>
      <div className="pair charts">
        <Graph
          title="CPU (Procesador)"
          headline={
            cpuValues.length
              ? `${Math.round(cpuValues.at(-1)!)}%${sysInfo.cpu_ghz ? ` · ${sysInfo.cpu_ghz.toFixed(1)} GHz` : ""}`
              : "—"
          }
          values={cpuValues}
          detail={
            last?.appCpu != null
              ? `AresDive: ${last.appCpu.toFixed(1)}% · ${last.appThreads || 0} hilos`
              : `${navigator.hardwareConcurrency} procesadores lógicos`
          }
        />
        <Graph
          title="Memoria (RAM)"
          headline={
            last
              ? `${gb(last.used)} / ${gb(last.total)} GB (${Math.round(last.ram)}%)`
              : "—"
          }
          values={samples.map((s) => s.ram)}
          detail={
            last
              ? `AresDive: ${Math.round(last.appWorking / 2 ** 20)} MiB (${Math.round(last.appPrivate / 2 ** 20)} MiB priv.)`
              : "Esperando datos"
          }
        />
        <Graph
          title="GPU / NPU"
          headline={
            !last
              ? "—"
              : `GPU ${last.gpu == null ? "—" : Math.round(last.gpu) + "%"}${last.detected ? ` · NPU ${last.npu == null ? "—" : Math.round(last.npu) + "%"}` : ""}`
          }
          values={gpuValues}
          secondaryValues={npuValues}
          detail={
            last?.gpuName
              ? `${last.gpuName}${hwAcceleration ? " · HW activo" : ""}`
              : !last
                ? "Esperando datos"
                : "Sin contador GPU disponible"
          }
        />
        <Graph
          title="Red y Latencia API"
          headline={lastLat !== null ? `${lastLat} ms` : "—"}
          values={latencyHistory}
          maxValue={Math.max(500, ...latencyHistory)}
          detail={
            providerName
              ? `Proveedor: ${providerName}`
              : "Sin proveedor configurado"
          }
        />
      </div>
      <div className="option-row">
        <small>
          {error || !isTauri()
            ? "Medición no disponible"
            : paused
              ? "Medición en pausa"
              : lowPowerMode
                ? "Una muestra cada 2,5 s (modo de bajo consumo)"
                : "Una muestra por segundo mientras esta ventana está activa"}
        </small>
        <Button variant="outline" onClick={() => setPaused(!paused)}>
          {paused ? "Reanudar" : "Pausar"}
        </Button>
      </div>
      <article className="perf-spark">
        <div className="option-row">
          <div>
            <strong>Velocidad de Inferencia y Tokens</strong>
            <small className="block">Velocidad de generación (tokens/s)</small>
          </div>
          <div className="perf-tok-badge">
            {inferenceHistory.length > 0
              ? `${inferenceHistory.at(-1)!.toFixed(1)} tok/s`
              : "Sin mediciones"}
          </div>
        </div>
        <svg viewBox="0 0 234 68" preserveAspectRatio="none" aria-hidden>
          {[16, 36, 56].map((y) => (
            <path key={y} d={"M0 " + y + "h234"} stroke="var(--border)" />
          ))}
          {inferenceHistory.length > 1 && (
            <>
              <polygon
                points={`0,68 ${sparkPoints} 234,68`}
                fill="currentColor"
                opacity=".14"
              />
              <polyline
                points={sparkPoints}
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
              />
            </>
          )}
        </svg>
        <div className="perf-submetrics">
          <span>Inferencia inicial: {ms(times.inference_to_first_command)}</span>
          <span>Respuesta app: {ms(times.app_response)}</span>
          <span>Transcripción: {ms(telemetry.transcription_ms)}</span>
          <span>Última tarea: {ms(times.total)}</span>
        </div>
      </article>
      <div className="option-row">
        <span>Tokens (última tarea)</span>
        <span>
          {typeof usage.total_tokens === "number"
            ? `${tok(usage.total_tokens)} (${tok(usage.prompt_tokens)} entrada · ${tok(usage.completion_tokens)} salida)`
            : "—"}
        </span>
      </div>
      <div className="option-row">
        <span>Tokens acumulados hoy</span>
        <span>{tok(usage.daily_tokens)}</span>
      </div>
    </>
  );
}
