// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { MotionConfig, LazyMotion, domAnimation } from "motion/react";
import { Toaster } from "sonner";
import { Mic, Settings2, ScanSearch, Camera } from "lucide-react";
import { Button } from "@/components/ui/button";
import { GestureWindow } from "../features/gestures/GestureWindow";
import { OnboardingTour } from "../features/onboarding/OnboardingTour";
import { UpdateGate } from "../features/updater/UpdateGate";
import { CommandBar } from "../command-bar";
import { Notice } from "../notice";
import { Actions } from "../actions";
import { Confirmation } from "../confirmation";
import { Settings } from "../settings";
import { defaults, type Preferences, usePreferences, useVisualEvents } from "./preferences";
import { PointerLayer } from "../pointer-layer";
import appLogo from "@/assets/brand/aresdive-logo.svg";
import darkAppLogo from "@/assets/brand/aresdive-logo-dark.svg";
import "../theme.css";
import "../style.css";
import "../windows.css";

type Observation = { process_id: number; truncated: boolean; elements: Array<{ id: number; depth: number; name: string; control_type: number; password: boolean }> };
type Preview = { width: number; height: number; process_id: number; data_url: string };

function App() {
  const [modelProfile, setModelProfile] = useState(defaults);
  const [prefsLoaded, setPrefsLoaded] = useState(false);
  const [showTour, setShowTour] = useState(false);
  useEffect(() => {
    let active = true; let dispose: (() => void) | undefined;
    void invoke<Preferences>("load_preferences").then(p => {
      if (active) {
        setModelProfile(p);
        setShowTour(!p.onboarding_completed);
        setPrefsLoaded(true);
      }
    }).catch(() => { if (active) setPrefsLoaded(true); });
    void listen<Preferences>("preferences:changed", e => {
      setModelProfile(e.payload);
      if (e.payload.onboarding_completed) setShowTour(false);
    }).then(fn => { if (active) dispose = fn; else fn(); });
    return () => { active = false; dispose?.(); };
  }, []);
  const [observation, setObservation] = useState<Observation | null>(null);
  const [inspecting, setInspecting] = useState(false);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [notice, setNotice] = useState("La captura se inicia solo cuando la solicitas.");
  useEffect(() => {
    let active = true;
    const unsubs: Array<() => void> = [];
    void listen<Preview>("region-captured", (e) => {
      if (!active) return;
      setPreview(e.payload);
      setNotice("Área capturada localmente; no se ha enviado al cerebro.");
    }).then((fn) => {
      if (active) unsubs.push(fn);
      else fn();
    });
    void listen<string>("region-capture-error", (e) => {
      if (active) setNotice(e.payload);
    }).then((fn) => {
      if (active) unsubs.push(fn);
      else fn();
    });
    return () => {
      active = false;
      unsubs.forEach((fn) => fn());
    };
  }, []);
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
  return <main className="dashboard dashboard-home">
    <header className="dashboard-heading"><div className="brand-heading"><picture className="brand-logo"><source srcSet={darkAppLogo} media="(prefers-color-scheme: dark)" /><img className="brand-wordmark" src={appLogo} alt="AresDive" /></picture><p>Asistente de voz para Windows</p></div><Button variant="outline" size="sm" onClick={() => void invoke("show_settings")}><Settings2 data-icon="inline-start" /> Ajustes</Button></header>
    <section className="voice-welcome">
      <span className="voice-welcome-mark"><Mic aria-hidden="true" /></span>
      <div><span className="eyebrow">ARESDIVE · VOZ</span><h1>Habla para empezar</h1><p>Abre la barra y pulsa el micrófono. Tu petición se transcribe para iniciar la tarea.</p></div>
      <Button className="voice-welcome-action" onClick={() => void invoke("show_command_bar")}><Mic data-icon="inline-start" /> Hablar</Button>
      {modelProfile.shortcuts && <small>Atajo <kbd>{modelProfile.talk_key.replace("Space", "Espacio").replace("Key", "")}</kbd></small>}
    </section>
    <section className="panel observation" aria-label="Herramientas de inspección local">
      <div className="panel-title"><div><ScanSearch aria-hidden="true" /><strong>Herramientas de ventana</strong></div><span className="phase">Solo lectura · local</span></div>
      <p>La inspección y la captura solo se realizan cuando las solicitas. Los datos permanecen en esta ventana.</p>
      <div className="dashboard-tools"><Button variant="outline" onClick={() => void inspect()} disabled={inspecting}>{inspecting ? "Esperando ventana…" : <><ScanSearch data-icon="inline-start" /> Inspeccionar</>}</Button>
        {inspecting && <button className="secondary" onClick={() => void cancelInspection()}>Cancelar inspección</button>}
        <Button variant="outline" onClick={() => void capture()} disabled={inspecting}><Camera data-icon="inline-start" /> Capturar ventana</Button></div>
      <p role="status" className="dashboard-notice">{notice}</p>
      {preview && <div><p>Proceso {preview.process_id} · {preview.width} × {preview.height}</p><img className="preview" src={preview.data_url} alt="Captura local de la ventana seleccionada" /><Button variant="ghost" size="sm" onClick={() => setPreview(null)}>Borrar captura</Button></div>}
      {observation && <><p>Proceso {observation.process_id} · {observation.elements.length} controles{observation.truncated ? " · vista limitada" : ""}</p><ol className="tree">{observation.elements.map(element => <li key={element.id} style={{ paddingLeft: `${element.depth * 12}px` }}><code>#{element.id} · {element.name || "(sin nombre)"}</code></li>)}</ol></>}
    </section><footer className="dashboard-footer"><span className="privacy-dot" /> El micrófono se activa al pulsar · {modelProfile.provider}{modelProfile.model ? ` · ${modelProfile.model}` : ""}</footer>
    <UpdateGate />
    {prefsLoaded && showTour && (
      <OnboardingTour
        initialPreferences={modelProfile}
        onFinish={(updated) => {
          if (updated) setModelProfile(updated);
          setShowTour(false);
        }}
      />
    )}
  </main>;
}

function PreferencesRoot() { usePreferences(); return null; }
function VisualEventsRoot() { useVisualEvents(); return null; }
const isConfirmation = new URLSearchParams(window.location.search).get("surface") === "confirmation";
const isActions = new URLSearchParams(window.location.search).get("surface") === "actions";
const isNotice = new URLSearchParams(window.location.search).get("surface") === "notice";
const isSettings = new URLSearchParams(window.location.search).get("surface") === "settings";
const isCommandBar = new URLSearchParams(window.location.search).get("surface") === "command-bar";
const isPointerLayer = new URLSearchParams(window.location.search).get("surface") === "pointer-layer";
const isOnboarding = new URLSearchParams(window.location.search).get("surface") === "onboarding";
document.documentElement.dataset.surface = isOnboarding ? "onboarding" : isConfirmation ? "confirmation" : isActions ? "actions" : isNotice ? "notice" : isPointerLayer ? "pointer-layer" : isCommandBar ? "command-bar" : isSettings ? "settings" : "dashboard";

createRoot(document.getElementById("root")!).render(
  new URLSearchParams(location.search).get("surface") === "gesture" ? <GestureWindow /> : <React.StrictMode>
    <MotionConfig reducedMotion="user">
      <LazyMotion features={domAnimation}>
        {!isOnboarding && !isPointerLayer && !isNotice && !isActions && !isConfirmation && <PreferencesRoot />}
        {(isPointerLayer || isNotice || isActions || isConfirmation) && <VisualEventsRoot />}
        {isOnboarding ? <OnboardingTour onFinish={() => window.location.assign("index.html")} /> : isConfirmation ? <Confirmation /> : isActions ? <Actions /> : isNotice ? <Notice /> : isPointerLayer ? <PointerLayer /> : isSettings ? <Settings /> : isCommandBar ? <CommandBar /> : <App />}
        {!isOnboarding && !isConfirmation && !isActions && !isNotice && !isCommandBar && !isPointerLayer && <Toaster position="bottom-right" />}
      </LazyMotion>
    </MotionConfig>
  </React.StrictMode>,
);



