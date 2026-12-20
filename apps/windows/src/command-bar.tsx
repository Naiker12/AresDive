import { useEffect, useRef, useState, type CSSProperties } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, m } from "motion/react";
import { Mic, Settings, Square, X, LoaderCircle } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useVoice } from "./use-voice";
import { defaults, type ExecutionMode, type Preferences } from "./preferences";
import { variants } from "@/motion/tokens";
import type {
  Message,
  ConfirmRequest,
} from "../../../packages/protocol/message";
import { AgentMark } from "@/components/agent-mark";

type Event =
  | Message
  | { type: "client_error"; message: string }
  | { type: "stopped" }
  | { type: "select-window"; seconds: number }
  | { type: "action-start"; line: string }
  | { type: "action-result"; ok: boolean; cmd_id: string };
const HISTORY_KEY = "aresdive.command-history";
type HistoryEntry = {text:string; at:number};
function readHistory(days:number): HistoryEntry[] {
  try {
    const now=Date.now();
    const raw:unknown=JSON.parse(localStorage.getItem(HISTORY_KEY)??"[]");
    if(!Array.isArray(raw))return [];
    const entries:HistoryEntry[]=raw.flatMap((v:unknown)=>{
      if(typeof v==="string")return [{text:v,at:now}];
      if(v && typeof v==="object" && "text" in v && "at" in v && typeof v.text==="string" && typeof v.at==="number" && Number.isFinite(v.at))return [{text:v.text,at:v.at}];
      return [];
    }).filter(v=>v.text && (!days || v.at>now-days*86400000)).slice(0,6);
    localStorage.setItem(HISTORY_KEY,JSON.stringify(entries));
    return entries;
  }catch{return []}
}

function chime(hz: number) {
  const context = new AudioContext();
  const tone = context.createOscillator(),
    gain = context.createGain();
  tone.frequency.value = hz;
  gain.gain.value = 0.055;
  gain.gain.exponentialRampToValueAtTime(0.001, context.currentTime + 0.14);
  tone.connect(gain).connect(context.destination);
  tone.onended = () => void context.close();
  tone.start();
  tone.stop(context.currentTime + 0.15);
}
export function CommandBar() {
  const [open, setOpen] = useState(!isTauri());
  const [transcript, setTranscript] = useState("");
  const [partial,setPartial]=useState("");
  const [expanded, setExpanded] = useState(false);
  const [speaking, setSpeaking] = useState(false);
  const [profile, setProfile] = useState(defaults);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const [activity,setActivity]=useState("");
  const [steps, setSteps] = useState<string[]>([]);
  const [confirmation, setConfirmation] = useState<ConfirmRequest | null>(null);
  const [remaining, setRemaining] = useState(0);
  const [mode, setMode] = useState<ExecutionMode>(defaults.execution_mode);
  const meter = useRef<HTMLDivElement>(null);
  const micButton = useRef<HTMLButtonElement>(null);
  const toggleRef = useRef<() => void>(() => undefined);
  const closeRef = useRef<() => void>(() => undefined);
  const confirmRef = useRef<() => void>(() => undefined);
  const modeRef=useRef<()=>void>(()=>undefined);
  const cancelButton = useRef<HTMLButtonElement>(null);
  const deadline = useRef(0);
  const current = useRef(profile);
  current.current = profile;
  const replies = useRef<string[]>([]);
  const holdRef = useRef((_: boolean) => {});
  const voice = useVoice({
    meter,
    profile,
    onPartial: setPartial,
    onText: (text) => {
      setPartial("");
      setTranscript(text);
      void submit(text);
    },
    onError: (message) => {
      if (profile.alerts) chime(230);
      setActivity("Error de voz");
      setNotice(message);
      setExpanded(true);
    },
  });
  holdRef.current = (pressed) => {
    if (!pressed || (!busy && !confirmation)) voice.hold(pressed);
  };
  toggleRef.current = () => {
    if (!busy && !confirmation) voice.toggle();
  };
  modeRef.current=()=>{
    if(busy || confirmation || voice.phase!=="idle"){setNotice("Espera a terminar la tarea para cambiar de modo.");setExpanded(true);return;}
    const next=mode==="dry-run"?"background":mode==="background"?"drive":"dry-run";
    setMode(next);setActivity("Modo cambiado");setNotice("Modo temporal · "+(next==="dry-run"?"Ensayo":next==="background"?"Segundo plano":"Teclado y ratón"));setExpanded(true);
  };
  confirmRef.current = () => { if(confirmation && remaining>0) void respond(true); };
  closeRef.current = () => {
    voice.cancel();
    setPartial("");
    replies.current = [];
    void invoke("stop_speech");
    setOpen(false);
  };

  useEffect(() => {
    let mounted = true;
    const disposers: (() => void)[] = [];
    if (!isTauri()) return;
    void invoke<Preferences>("load_preferences")
      .then((p) => {
        if (mounted) {
          setProfile(p);
          setMode(p.execution_mode);
          if(p.history_enabled) readHistory(p.history_days);
        }
      })
      .catch(() => undefined);
    const subscribe = async () => {
      const subscriptions = await Promise.all([
        listen("command-bar:show", () => {
          setOpen(true);
          requestAnimationFrame(() => micButton.current?.focus());
        }),
        listen("command-bar:hide", () => closeRef.current()),
        listen<boolean>("voice:hold", (e) => holdRef.current(e.payload)),
        listen("voice:toggle", () => toggleRef.current()),
        listen("task:confirm", () => confirmRef.current()),
        listen("task:cycle-mode",()=>modeRef.current()),
        listen<Preferences>("preferences:changed", (e) => {
          if (!e.payload.history_enabled) {
            try {
              localStorage.removeItem(HISTORY_KEY);
            } catch {}
          }
          if (
            current.current.hold &&
            (!e.payload.hold ||
              !e.payload.shortcuts ||
              e.payload.talk_key !== current.current.talk_key)
          )
            closeRef.current();
          if(e.payload.history_enabled) readHistory(e.payload.history_days);
          setProfile(e.payload);
          setMode(e.payload.execution_mode);
        }),
        listen<Event>("brain-event", ({ payload: e }) => {
          if (e.type === "command") {
            if (!/^(say|done)\s/.test(e.line.trim()))
              setSteps((old) => [...old, e.line]);
            const match = /^(say|done)\s+(.+)$/.exec(e.line.trim());
            if (match && (match[1] === "say" || !replies.current.length)) {
              try {
                const text: unknown = JSON.parse(match[2]);
                if (typeof text === "string" && text.trim())
                  replies.current.push(text.trim());
              } catch {}
            }
          } else if (e.type === "action-start") {
            const kind=e.line.trim().split(/\s+/)[0];
            const labels:Record<string,string>={move:"Moviendo cursor",click:"Haciendo clic",double:"Haciendo doble clic",type:"Escribiendo",press:"Pulsando tecla",scroll:"Desplazando",wait:"Esperando",open:"Abriendo",say:"Preparando respuesta",done:"Finalizando"};
            setActivity(labels[kind]||"Ejecutando acción");
          } else if (e.type === "action-result") {
            setActivity(e.ok ? "Pensando…" : "Error en la acción");
          } else if (e.type === "confirm_request") {
            setActivity("Esperando confirmación");
            setExpanded(true);
            setConfirmation(e);
            deadline.current = Date.now() + e.timeout_s * 1000;
            setRemaining(e.timeout_s);
          } else if (e.type === "select-window") {
            setActivity("Selecciona una ventana");
            setNotice(`Selecciona la ventana objetivo en ${e.seconds} segundos…`);
          }
          else if (e.type === "state" && e.state === "thinking") {
            setActivity("Pensando…");
            setBusy(true);
            setNotice("Preparando tu tarea…");
          } else if (e.type === "state" && e.state === "done") {
            setBusy(false);
            setConfirmation(null);
            const text = replies.current.join(" ");
            setActivity("Tarea terminada");
            setNotice(text || "Tarea terminada.");
            setExpanded(true);
            try {
              if (e.timings_ms)
                localStorage.setItem(
                  "aresdive.timings",
                  JSON.stringify(e.timings_ms),
                );
            } catch {}
            const p = current.current;
            if (text && p.spoken && document.visibilityState === "visible") {
              setSpeaking(true);
              void invoke("speak", {
                text,
                voice: p.tts_voice,
                output: p.tts_output,
                rate: p.rate,
                volume: p.volume,
              })
                .catch((e) => setNotice(String(e)))
                .finally(() => setSpeaking(false));
            }
          } else if (e.type === "error" || e.type === "client_error") {
            setExpanded(true);
            setBusy(false);
            setConfirmation(null);
            if (current.current.alerts) chime(230);
            setActivity("Error");
            setNotice(e.message);
          } else if (
            e.type === "stopped" ||
            (e.type === "state" && e.state === "idle")
          ) {
            setBusy(false);
            setConfirmation(null);
            void invoke("stop_speech");
            setActivity("Tarea detenida");
            setExpanded(true);
            setNotice("Tarea detenida.");
          }
        }),
      ]);
      if (mounted) {
        disposers.push(...subscriptions);
        await invoke("command_bar_ready");
      } else subscriptions.forEach((fn) => fn());
    };
    void subscribe().catch(() => setNotice("No se pudo inicializar la barra."));
    return () => {
      mounted = false;
      disposers.forEach((fn) => fn());
    };
  }, []);
  useEffect(() => {
    if (isTauri())
      void invoke("resize_command_bar", { expanded, listening: voice.phase === "recording" || voice.phase === "transcribing" }).catch(() => undefined);
  }, [expanded, profile.bar_width, voice.phase]);
  const recording = useRef(false);
  useEffect(() => {
    const next = voice.phase === "recording";
    if (profile.sounds && recording.current !== next) chime(next ? 720 : 460);
    recording.current = next;
  }, [voice.phase, profile.sounds]);
  useEffect(() => {
    if (
      !profile.hide_blur ||
      busy ||
      confirmation ||
      speaking ||
      voice.phase !== "idle"
    )
      return;
    const blur = () => closeRef.current();
    window.addEventListener("blur", blur);
    return () => window.removeEventListener("blur", blur);
  }, [profile.hide_blur, busy, confirmation, speaking, voice.phase]);
  useEffect(() => {
    if (!confirmation) return;
    cancelButton.current?.focus();
    const timer = window.setInterval(
      () =>
        setRemaining(
          Math.max(0, Math.ceil((deadline.current - Date.now()) / 1000)),
        ),
      200,
    );
    return () => clearInterval(timer);
  }, [confirmation]);

  async function submit(text: string) {
    if (!text.trim() || busy) return;
    replies.current = [];
    setExpanded(false);
    setActivity("Conectando…");
    setSteps([]);
    setNotice("Conectando con el modelo…");
    setBusy(true);
    try {
      await invoke("start_task", {
        text: text.trim(),
        observeWindow: mode !== "dry-run",
        realMode: mode !== "dry-run",
        driveMode: mode === "drive",
      });
      if (!current.current.history_enabled) return;
      const next = [
        {text:text.trim(),at:Date.now()},
        ...readHistory(current.current.history_days).filter((v) => v.text !== text.trim()),
      ].slice(0, 6);
      try {
        localStorage.setItem(HISTORY_KEY, JSON.stringify(next));
      } catch {
        /* optional */
      }
    } catch (e) {
      setNotice(String(e));
      setActivity("Error");
      setExpanded(true);
      setBusy(false);
    }
  }
  async function respond(accepted: boolean) {
    if (!confirmation) return;
    try {
      await invoke("confirm_action", { requestId: confirmation.id, accepted });
      setConfirmation(null);
      setNotice(accepted ? "Continuando…" : "Acción cancelada.");
    } catch (e) {
      setNotice(String(e));
    }
  }
  return (
    <div className="command-host launcher-host">
      <AnimatePresence
        onExitComplete={() => {
          if (isTauri()) void invoke("hide_command_bar");
        }}
      >
        {open && (
          <m.section
            className="command-card launcher"
            variants={variants.floatIn}
            initial="hidden"
            animate="visible"
            exit="exit"
            aria-label="Barra de AresDive"
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                if (confirmation) void respond(false);
                else closeRef.current();
              }
            }}
          >
            <div className="launcher-row" data-phase={voice.phase} data-busy={busy}>
              <span
                className="launcher-mark"
                aria-hidden="true"
                data-tauri-drag-region
              >
                <AgentMark
                  state={
                    voice.phase === "recording"
                      ? "listening"
                      : busy
                        ? "working"
                        : "idle"
                  }
                />
              </span>
              <div className="voice-copy" data-tauri-drag-region>
                <strong role="status" title={voice.phase === "recording" ? partial : undefined}>
                  {voice.phase === "recording"
                    ? (partial || "Escuchando…")
                    : voice.phase === "transcribing"
                      ? "Entendiendo…"
                      : voice.phase === "requesting"
                        ? "Abriendo micrófono…"
                        : confirmation ? "Esperando confirmación" : speaking ? "Hablando…" : busy ? (activity || "Pensando…") : expanded ? (activity || "Detalles") : ""}
                </strong>
              </div>
              <div
                ref={meter}
                className="voice-wave"
                data-active={voice.phase === "recording"}
                aria-hidden="true"
                hidden={voice.phase !== "recording"}
              >
                {[
                  0.04, 0.05, 0.06, 0.08, 0.1, 0.15, 0.28, 0.39, 0.48, 0.32,
                  0.17, 0.1, 0.18, 0.32, 0.55, 0.76, 1, 0.65, 0.4, 0.22, 0.13,
                  0.09, 0.16, 0.25, 0.34, 0.28, 0.21, 0.12, 0.09, 0.06, 0.05,
                  0.04, 0.03,
                ].map((weight, i) => (
                  <i
                    key={i}
                    style={{ "--bar-weight": weight } as CSSProperties}
                  />
                ))}
              </div>
              {(busy || speaking || expanded) && <Button type="button" variant="ghost" size="icon" aria-label={expanded ? "Cerrar detalles" : "Ver actividad"} title="Actividad" onClick={()=>{if(!confirmation)setExpanded(!expanded)}}><span aria-hidden>•••</span></Button>}
              <Button
                ref={micButton}
                type="button"
                variant={voice.phase === "recording" ? "default" : "outline"}
                size="icon"
                className="voice-mic"
                aria-pressed={voice.phase === "recording"}
                aria-label={
                  voice.phase === "recording"
                    ? "Terminar y enviar grabación"
                    : "Hablar con AresDive"
                }
                disabled={
                  busy ||
                  !!confirmation ||
                  ["requesting", "transcribing"].includes(voice.phase)
                }
                onClick={() => toggleRef.current()}
              >
                {voice.phase === "transcribing" ||
                voice.phase === "requesting" ? (
                  <LoaderCircle />
                ) : voice.phase === "recording" ? (
                  <Square />
                ) : (
                  <Mic />
                )}
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label="Configuración"
                title="Configuración"
                onClick={() => {
                  voice.cancel();
                  void invoke("toggle_settings").catch((e)=>{setActivity("Error");setNotice(String(e));setExpanded(true)});
                }}
              >
                <Settings />
              </Button>
            </div>
            {expanded && (
              <div className="launcher-details">
                <div className="launcher-context">
                  <span>
                    {profile.provider}
                    {profile.model ? ` · ${profile.model}` : ""}
                  </span>
                  <span>
                    Modo ·{" "}
                    {mode === "dry-run"
                      ? "Ensayo"
                      : mode === "background"
                        ? "UI Automation"
                        : "Drive"}
                  </span>
                </div>
                <p className="launcher-status" role="status">
                  {notice || "Habla para iniciar una tarea."}
                </p>
                {transcript && (
                  <blockquote className="voice-transcript">
                    <span>Tu petición</span>
                    <p>{transcript}</p>
                  </blockquote>
                )}
                {mode !== "dry-run" && (
                  <p className="launcher-hint">
                    Selecciona la ventana al iniciar. Cada acción requiere tu
                    aprobación. Esc dos veces detiene la tarea.
                  </p>
                )}
                {steps.length > 0 && (
                  <ol className="launcher-steps">
                    {steps.map((s, i) => (
                      <li key={i}>
                        <code>{s}</code>
                      </li>
                    ))}
                  </ol>
                )}
                {confirmation && (
                  <section
                    className="launcher-confirm"
                    aria-label="Confirmación requerida"
                  >
                    <strong>Revisa esta acción · {confirmation.risk}</strong>
                    <p>{confirmation.reason}</p>
                    <code>{confirmation.action}</code>
                    <p>
                      Destino:{" "}
                      {confirmation.target.app ?? confirmation.target.device} ·{" "}
                      {remaining} s para responder
                    </p>
                    <div className="flex gap-2">
                      <Button
                        ref={cancelButton}
                        variant="outline"
                        onClick={() => void respond(false)}
                      >
                        Cancelar
                      </Button>
                      <Button
                        onClick={() => void respond(true)}
                        disabled={remaining === 0}
                      >
                        Aprobar acción
                      </Button>
                    </div>
                  </section>
                )}
                {speaking && (
                  <Button
                    variant="outline"
                    onClick={() => void invoke("stop_speech")}
                  >
                    Detener voz
                  </Button>
                )}
                {busy ? (
                  <Button
                    variant="outline"
                    onClick={() => {
                      setNotice("Deteniendo…");
                      void invoke("stop_task").catch((e) =>
                        setNotice(String(e)),
                      );
                    }}
                  >
                    <Square data-icon="inline-start" />
                    Detener tarea
                  </Button>
                ) : null}
                <div className="launcher-bottom">
                  <span>
                    {voice.phase === "recording"
                      ? "Micrófono activo"
                      : "Micrófono apagado"}
                  </span>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => closeRef.current()}
                  >
                    <X data-icon="inline-start" />
                    Ocultar
                  </Button>
                </div>
              </div>
            )}
          </m.section>
        )}
      </AnimatePresence>
    </div>
  );
}
