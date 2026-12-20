import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";

type Accelerators = {
  npu: number | null;
  detected: boolean | null;
  gpu: number | null;
};
type Sample = Accelerators & {
  cpu: number | null;
  appCpu: number | null;
  appWorking: number;
  appPrivate: number;
  ram: number;
  used: number;
  total: number;
};
function Graph({
  title,
  values,
  detail,
}: {
  title: string;
  values: number[];
  detail: string;
}) {
  const points = values
    .map((v, i) => [(39 - values.length + i) * 6, 65 - v * 0.6].join(","))
    .join(" ");
  return (
    <article>
      <strong>{title}</strong>
      <div>{values.length ? Math.round(values.at(-1)!) + " %" : "—"}</div>
      <svg viewBox="0 0 234 68" preserveAspectRatio="none" aria-hidden>
        {[5, 20, 35, 50, 65].map((y) => (
          <path key={y} d={"M0 " + y + "h234"} stroke="var(--border)" />
        ))}
        {values.length > 0 && (
          <>
            <polygon
              points={(39 - values.length) * 6 + ",68 " + points + " 228,68"}
              fill="currentColor"
              opacity=".13"
            />
            <polyline
              points={points}
              fill="none"
              stroke="currentColor"
              strokeWidth="2"
            />
          </>
        )}
      </svg>
      <small>{detail}</small>
    </article>
  );
}
export function Performance() {
  const [samples, setSamples] = useState<Sample[]>([]);
  const [paused, setPaused] = useState(false);
  const [error, setError] = useState(false);
  useEffect(() => {
    if (paused || !isTauri()) return;
    let prev: number[] | undefined,
      active = true,
      pending = false;
    async function read() {
      if (document.hidden || !document.hasFocus()) {
        prev = undefined;
        return;
      }
      if (pending) return;
      pending = true;
      try {
        const [[idle, time, used, total], metrics, process] = await Promise.all([
          invoke<number[]>("system_sample"),
          invoke<Accelerators>("accelerator_sample").catch(() => ({
            gpu: null,
            npu: null,
            detected: null,
          })),
          invoke<number[]>("process_sample"),
        ]);
        if (!active) return;
        const cpu =
          prev && time > prev[1]
            ? Math.max(0, 100 * (1 - (idle - prev[0]) / (time - prev[1])))
            : null;
        const appCpu=prev && time>prev[1] && process[0]>=prev[2]?Math.max(0,100*(process[0]-prev[2])/(time-prev[1])):null;
        prev = [idle, time,process[0]];
        setError(false);
        setSamples((old) => [
          ...old.slice(-38),
          { ...metrics, cpu, appCpu, appWorking:process[1], appPrivate:process[2], ram: (100 * used) / total, used, total },
        ]);
      } catch {
        if (active) setError(true);
      } finally {
        pending = false;
      }
    }
    void read();
    const timer = setInterval(read, 1000);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, [paused]);
  const last = samples.at(-1);
  const gb = (n: number) => (n / 2 ** 30).toFixed(1);
  let times: Record<string, number | null> = {};
  try {
    times = JSON.parse(localStorage.getItem("aresdive.timings") || "{}") || {};
  } catch {}
  const ms = (v: unknown) =>
    typeof v === "number" ? Math.round(v) + " ms" : "—";
  return (
    <>
      <div className="pair charts">
        <Graph
          title="Procesador (CPU)"
          values={samples.flatMap((s) => (s.cpu === null ? [] : [s.cpu]))}
          detail={navigator.hardwareConcurrency + " procesadores lógicos"}
        />
        <Graph
          title="Memoria (RAM)"
          values={samples.map((s) => s.ram)}
          detail={
            last
              ? gb(last.used) + " de " + gb(last.total) + " GiB"
              : "Esperando datos"
          }
        />
        <Graph
          title="GPU"
          values={
            last?.gpu == null
              ? []
              : samples.flatMap((s) => (s.gpu === null ? [] : [s.gpu]))
          }
          detail={
            !last
              ? "Esperando datos"
              : last.gpu === null
                ? "Contador no disponible"
                : "Motor más ocupado"
          }
        />
        <Graph
          title="NPU"
          values={
            last?.npu == null
              ? []
              : samples.flatMap((s) => (s.npu == null ? [] : [s.npu]))
          }
          detail={
            !last
              ? "Esperando datos"
              : last.npu !== null
                ? "Motor más ocupado"
                : last.detected === false
                  ? "No detectada"
                  : "Sin contador disponible"
          }
        />
      </div>
      <div className="option-row">
        <small>
          {error || !isTauri()
            ? "Medición no disponible"
            : paused
              ? "Medición en pausa"
              : "Una muestra por segundo mientras esta ventana está activa"}
        </small>
        <Button variant="outline" onClick={() => setPaused(!paused)}>
          {paused ? "Reanudar" : "Pausar"}
        </Button>
      </div>
      <div className="option-row"><span>CPU del proceso AresDive</span><span>{last?.appCpu==null?"—":last.appCpu.toFixed(1)+" %"}</span></div>
      <div className="option-row"><span>Memoria física del proceso</span><span>{last?Math.round(last.appWorking/2**20)+" MiB":"—"}</span></div>
      <div className="option-row"><span>Memoria privada del proceso</span><span>{last?Math.round(last.appPrivate/2**20)+" MiB":"—"}</span></div>
      <div className="option-row"><small>Estas cifras corresponden al proceso principal. Los motores externos se miden por separado.</small></div>
      <div className="option-row">
        <strong>Última tarea completada</strong>
        <span>{ms(times.total)}</span>
      </div>
      <div className="option-row">
        <span>Inferencia hasta el primer comando</span>
        <span>{ms(times.inference_to_first_command)}</span>
      </div>
      <div className="option-row">
        <span>Respuesta de la aplicación</span>
        <span>{ms(times.app_response)}</span>
      </div>
      <div className="option-row">
        <span>Última transcripción</span>
        <span>
          {ms(Number(localStorage.getItem("aresdive.transcriptionMs")) || null)}
        </span>
      </div>
    </>
  );
}
