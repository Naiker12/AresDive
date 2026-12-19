import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { MotionConfig } from "motion/react";
import { Toaster } from "sonner";
import { CommandBar } from "./command-bar";
import { AgentOverlay } from "./agent-overlay";
import appLogo from "@/assets/brand/aresdive-logo.svg";
import darkAppLogo from "@/assets/brand/aresdive-logo-dark.svg";
import idleStateIcon from "@/assets/brand/state-idle.svg";
import workingStateIcon from "@/assets/brand/state-working.svg";
import type { Message, ConfirmRequest } from "../../../packages/protocol/message";
import "./theme.css";
import "./style.css";

type Event = Message | { type: "client_error"; message: string } | { type: "stopped" } | { type: "select-window"; seconds: number };
type Observation = { process_id: number; truncated: boolean; elements: Array<{ id: number; depth: number; name: string; control_type: number; password: boolean }> };
type Preview = { width: number; height: number; process_id: number; data_url: string };
type Phase = "idle" | "connecting" | "working" | "confirming" | "done" | "error";
const activityIcons: Partial<Record<Phase, string>> = {
  idle: idleStateIcon,
  connecting: workingStateIcon,
  working: workingStateIcon,
};

function ActivityMark({ phase }: { phase: Phase }) {
  const icon = activityIcons[phase];
  return icon
    ? <span className={`agent-mark ${phase}`} style={{ maskImage: `url(${icon})` }} aria-hidden="true" />
    : <span className={`dot ${phase}`} aria-hidden="true" />;
}

function App() {
  const [task, setTask] = useState("");
  const [phase, setPhase] = useState<Phase>("idle");
  const [steps, setSteps] = useState<string[]>([]);
  const [confirmation, setConfirmation] = useState<ConfirmRequest | null>(null);
  const [remaining, setRemaining] = useState(0);
  const [observation, setObservation] = useState<Observation | null>(null);
  const [inspecting, setInspecting] = useState(false);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [observeTask, setObserveTask] = useState(false);
  const [controlMode, setControlMode] = useState<"dry-run" | "background" | "drive">("dry-run");
  const realMode = controlMode !== "dry-run";
  const driveMode = controlMode === "drive";
  const realModeRef = useRef(false);
  realModeRef.current = realMode;
  const [hotkey, setHotkey] = useState(false);
  const [notice, setNotice] = useState("Listo para una tarea de prueba.");
  const busy = phase === "connecting" || phase === "working" || phase === "confirming";

  useEffect(() => {
    let dispose: (() => void) | undefined;
    let mounted = true;
    void listen<Event>("brain-event", ({ payload: e }) => {
      if (e.type === "command") setSteps(old => [...old, e.line]);
      else if (e.type === "confirm_request") { setConfirmation(e); setRemaining(e.timeout_s); setPhase("confirming"); }
      else if (e.type === "select-window") setNotice(`Selecciona la ventana objetivo en ${e.seconds} segundos…`);
      else if (e.type === "state" && e.state === "thinking") { setPhase("working"); setNotice(realModeRef.current ? "Preparando la tarea real…" : "Preparando la simulación…"); }
      else if (e.type === "state" && e.state === "done") { setConfirmation(null); setPhase("done"); setNotice(realModeRef.current ? "Tarea terminada. Verifica el resultado en la aplicación." : "Simulación terminada."); }
      else if (e.type === "error" || e.type === "client_error") { setConfirmation(null); setPhase("error"); setNotice(e.message); }
      else if (e.type === "stopped") { setConfirmation(null); setPhase("idle"); setNotice("Tarea detenida."); }
    }).then(unlisten => { if (mounted) dispose = unlisten; else unlisten(); });
    return () => { mounted = false; dispose?.(); };
  }, []);
  useEffect(() => {
    const check = () => { void invoke<boolean>("stop_shortcut_available").then(setHotkey).catch(() => setHotkey(false)); };
    check();
    const timer = window.setInterval(check, 1500);
    return () => window.clearInterval(timer);
  }, []);
  useEffect(() => {
    if (!confirmation) return;
    const deadline = Date.now() + confirmation.timeout_s * 1000;
    const timer = window.setInterval(() => setRemaining(Math.max(0, Math.ceil((deadline - Date.now()) / 1000))), 200);
    return () => window.clearInterval(timer);
  }, [confirmation]);

  async function start(e: React.FormEvent) {
    e.preventDefault();
    setSteps([]); setNotice(observeTask || realMode ? "Selecciona la ventana durante los próximos 8 segundos…" : "Conectando con el cerebro local…"); setPhase("connecting");
    try { await invoke("start_task", { text: task, observeWindow: observeTask || realMode, realMode, driveMode }); }
    catch (err) { setPhase("error"); setNotice(String(err)); }
  }
  async function inspect() {
    setInspecting(true);
    setObservation(null);
    setNotice("Tienes 3 segundos para seleccionar la ventana que quieres inspeccionar.");
    try {
      const result = await invoke<Observation>("inspect_foreground");
      setObservation(result);
      setNotice("Inspección local terminada. Los datos no se envían al cerebro.");
    } catch (err) { setNotice(String(err)); }
    finally { setInspecting(false); }
  }
  async function capture() {
    setInspecting(true);
    setPreview(null);
    setNotice("Selecciona en 3 segundos la ventana que deseas capturar localmente.");
    try {
      const result = await invoke<Preview>("capture_foreground");
      setPreview(result);
      setNotice("Captura local lista; no se ha enviado al cerebro.");
    } catch (err) { setNotice(String(err)); }
    finally { setInspecting(false); }
  }
  async function cancelInspection() {
    try { await invoke("cancel_inspection"); }
    catch (err) { setNotice(String(err)); }
  }
  async function stop() {
    try { await invoke("stop_task"); }
    catch (err) { setPhase("error"); setNotice(String(err)); }
  }
  async function respond(accepted: boolean) {
    if (!confirmation) return;
    try { await invoke("confirm_action", { requestId: confirmation.id, accepted }); setConfirmation(null); setPhase("working"); }
    catch (err) { setPhase("error"); setNotice(String(err)); }
  }

  return <main className="dashboard">
    <header><div className="brand-heading"><picture className="brand-logo"><source srcSet={darkAppLogo} media="(prefers-color-scheme: dark)"/><img className="brand-wordmark" src={appLogo} alt="AresDive"/></picture><p>Tu asistente para Windows</p></div><button className="open-command" type="button" onClick={() => void invoke("show_command_bar")}>Abrir comandos <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>Espacio</kbd></button><span className="badge">{realMode ? "Control real experimental" : "Simulación"}</span></header>
    <section className="intro"><div className="eyebrow">CLIENTE WINDOWS · VISTA PREVIA</div><h2>¿Qué quieres hacer?</h2><p>Describe una tarea. El control real es experimental y requiere aprobar cada acción.</p>
      <form onSubmit={start}><label htmlFor="task">Tu tarea</label><textarea id="task" maxLength={4096} value={task} onChange={e => setTask(e.target.value)} placeholder="Por ejemplo: abre el bloc de notas" disabled={busy} required />
      <label htmlFor="control-mode">Modo de control</label>
      <select id="control-mode" value={controlMode} onChange={event => { const next = event.target.value as typeof controlMode; setControlMode(next); if (next !== "dry-run") setObserveTask(true); }} disabled={busy}>
        <option value="dry-run">Simulación · no controla ventanas</option>
        <option value="background">Background · UI Automation</option>
        <option value="drive">Drive · teclado y ratón</option>
      </select>
      {realMode && <p>{driveMode ? "Drive envía teclado y ratón a la ventana seleccionada. Confirma cada acción; los clics quedan dentro de ella." : "UI Automation actúa en la ventana elegida tras cada confirmación. Si una llamada se bloquea, AresDive finaliza su proceso aislado; una acción ya completada no se revierte."}</p>}
      <label><input type="checkbox" checked={observeTask} onChange={event => setObserveTask(event.target.checked)} disabled={busy} /> Incluir nombres de controles de la ventana seleccionada</label>
      {observeTask && <p>Selecciona la ventana después de iniciar. Los nombres visibles se envían al cerebro local y podrían incluir datos privados.</p>}
      <div className="actions"><span>{realMode ? `Control real · ${driveMode ? "Drive" : "UIA"} · aprobación por acción` : "Modo de prueba · Solo local"}</span><button type="submit" disabled={busy || !task.trim()}>{realMode ? "Iniciar tarea real" : "Iniciar simulación"} <span aria-hidden>→</span></button></div></form>
    </section>
    <section className="panel" aria-label="Actividad de la tarea"><div className="panel-title"><div><ActivityMark phase={phase}/><strong>Actividad</strong></div><span className="phase">{phase === "working" ? "En curso" : phase === "confirming" ? "Esperando confirmación" : phase === "error" ? "Error" : phase === "done" ? "Terminado" : phase === "connecting" ? "Conectando" : "En espera"}</span></div>
      <p role="status" aria-live="polite">{notice}</p>{steps.length > 0 && <ol>{steps.map((step, i) => <li key={i}><code>{step}</code></li>)}</ol>}
      {confirmation && <div className="confirm" role="alertdialog" aria-label="Confirmar acción"><strong>{realMode ? "Confirma esta acción real" : "Confirma esta acción simulada"}</strong><p>{confirmation.reason}</p><code>{confirmation.action}</code><p>Destino: {confirmation.target.app ?? confirmation.target.device}{confirmation.target.window ? ` · ventana ${confirmation.target.window}` : ""} · Riesgo {confirmation.risk} · {remaining} s</p><div className="confirm-actions"><button className="secondary" onClick={() => void respond(false)}>Cancelar</button><button onClick={() => void respond(true)} disabled={remaining === 0}>{realMode ? "Aprobar acción" : "Aprobar simulación"}</button></div></div>}
      <p>{hotkey ? "Parada global disponible: pulsa Esc dos veces." : "Parada global no disponible; usa el botón Detener."}</p>
      {busy && <button className="stop" onClick={() => void stop()}>■ &nbsp; Detener tarea</button>}
    </section>
    <section className="panel observation" aria-label="Inspección local de accesibilidad">
      <div className="panel-title"><strong>Inspeccionar ventana</strong><span className="phase">Solo lectura · local</span></div>
      <p>Al continuar, selecciona una ventana en 3 segundos. Se mostrarán nombres de controles que podrían contener datos privados.</p>
      <button className="secondary" onClick={() => void inspect()} disabled={inspecting || busy}>{inspecting ? "Esperando ventana…" : "Inspeccionar ventana activa"}</button>
      {inspecting && <button className="secondary" onClick={() => void cancelInspection()}>Cancelar inspección</button>}
      <p>La captura puede incluir datos privados visibles. Se guarda solo en esta ventana y se rechaza si se detectan campos protegidos o la inspección es incompleta.</p>
      <button className="secondary" onClick={() => void capture()} disabled={inspecting || busy}>Capturar ventana localmente</button>
      {preview && <div><p>Proceso {preview.process_id} · {preview.width} × {preview.height}</p><img className="preview" src={preview.data_url} alt="Captura local de la ventana seleccionada"/><button className="secondary" onClick={() => setPreview(null)}>Borrar captura</button></div>}      {observation && <><p>Proceso {observation.process_id} · {observation.elements.length} controles{observation.truncated ? " · vista limitada" : ""}</p><ol className="tree">{observation.elements.map(element => <li key={element.id} style={{paddingLeft: `${element.depth * 12}px`}}><code>#{element.id} · {element.name || "(sin nombre)"}</code></li>)}</ol></>}
    </section>    <footer><span className="privacy-dot"/> Captura solo a petición · Sin micrófono <span>•</span> Proveedor de prueba</footer>
  </main>;
}

const isCommandBar = new URLSearchParams(window.location.search).get("surface") === "command-bar";
const isOverlay = new URLSearchParams(window.location.search).get("surface") === "overlay";
document.documentElement.dataset.surface = isCommandBar ? "command-bar" : isOverlay ? "overlay" : "dashboard";

createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <MotionConfig reducedMotion="user">
      {isCommandBar ? <CommandBar /> : isOverlay ? <AgentOverlay /> : <App />}
      {!isCommandBar && !isOverlay && <Toaster position="bottom-right" />}
    </MotionConfig>
  </React.StrictMode>,
);



