import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, m } from "motion/react";
import { Mic, Settings, Square, X, LoaderCircle } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useVoice } from "./use-voice";
import { VOICE_BANDS } from "./voice-meter";
import { playCue } from "./sound-manager";
import { playCloudTts, stopCloudTts } from "./tts-player";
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
type ConsentPrompt = { provider: string; endpoint: string; pendingText?: string };
type SetupPrompt = { tab: "voice" | "models"; title: string; message: string };
type AppContextInfo = {
  executable: string;
  category: string;
  excluded: boolean;
  auto_punctuate_recommended: boolean;
};

function parseSetupError(
  raw: string,
  defaultTab: "voice" | "models",
): SetupPrompt | null {
  for (const [prefix, title] of [
    ["NO_API_KEY:", "Falta API key"],
    ["NO_PROVIDER:", defaultTab === "voice" ? "Sin proveedor de voz" : "Sin proveedor de IA"],
    ["NO_MODEL:", defaultTab === "voice" ? "Falta modelo de voz" : "Falta modelo de IA"],
  ] as const) {
    const idx = raw.indexOf(prefix);
    if (idx !== -1) {
      return {
        tab: defaultTab,
        title,
        message: raw.slice(idx + prefix.length).trim(),
      };
    }
  }
  return null;
}

function parseConsentError(raw: string): { provider: string; endpoint: string } | null {
  const marker = "CONSENT_REQUIRED:";
  const idx = raw.indexOf(marker);
  if (idx === -1) return null;
  const rest = raw.slice(idx + marker.length);
  const [provider, endpoint = ""] = rest.split("|");
  return provider ? { provider, endpoint } : null;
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
  const [steps, setSteps] = useState<Array<{ id?: string; line: string; label?: string }>>([]);
  const [elapsedMs, setElapsedMs] = useState(0);
  const [confirmation, setConfirmation] = useState<ConfirmRequest | null>(null);
  const [consentPrompt, setConsentPrompt] = useState<ConsentPrompt | null>(null);
  const [setupPrompt, setSetupPrompt] = useState<SetupPrompt | null>(null);
  const [appCtx, setAppCtx] = useState<AppContextInfo | null>(null);
  const [clipboardText, setClipboardText] = useState<string | null>(null);
  const [paused, setPaused] = useState(false);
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
      const setup = parseSetupError(message, "voice");
      if (setup) {
        setSetupPrompt(setup);
        setActivity(setup.title);
        setNotice(setup.message);
        setExpanded(true);
        playCue("error", profile);
        return;
      }
      const consent = parseConsentError(message);
      if (consent) {
        setConsentPrompt(consent);
        setActivity("Consentimiento requerido");
        setNotice(`Autoriza el envío de datos a ${consent.provider} antes de continuar.`);
        setExpanded(true);
        return;
      }
      setSetupPrompt(null);
      playCue("error", profile);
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
    const next: ExecutionMode =
      mode === "dictate"
        ? "dry-run"
        : mode === "dry-run"
          ? "background"
          : mode === "background"
            ? "drive"
            : "dictate";
    setMode(next);
    setActivity("Modo cambiado");
    const label =
      next === "dictate"
        ? "Dictado (sin IA)"
        : next === "dry-run"
          ? "Ensayo"
          : next === "background"
            ? "Segundo plano"
            : "Teclado y ratón";
    setNotice("Modo temporal · " + label);
    setExpanded(true);
  };
  confirmRef.current = () => { if(confirmation && remaining>0) void respond(true); };
  closeRef.current = () => {
    voice.cancel();
    setPartial("");
    replies.current = [];
    stopCloudTts();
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
        }
      })
      .catch(() => undefined);
    const subscribe = async () => {
      const subscriptions = await Promise.all([
        listen("command-bar:show", () => {
          setOpen(true);
          void invoke<AppContextInfo>("active_app_context")
            .then(setAppCtx)
            .catch(() => setAppCtx(null));
          requestAnimationFrame(() => micButton.current?.focus());
        }),
        listen("command-bar:hide", () => closeRef.current()),
        listen<boolean>("voice:hold", (e) => holdRef.current(e.payload)),
        listen("voice:toggle", () => toggleRef.current()),
        listen("task:confirm", () => confirmRef.current()),
        listen("task:cycle-mode",()=>modeRef.current()),
        listen("shortcut:sound", () =>
          playCue("step", {
            sounds: true,
            alerts: current.current.alerts,
            volume: current.current.volume,
          }),
        ),
        listen<boolean>("task:paused", (e) => {
          setPaused(e.payload);
          if (e.payload) {
            setActivity("En pausa");
            setNotice("Tarea en pausa. Pulsa el atajo o el botón para reanudar.");
            setExpanded(true);
          } else {
            setActivity("Pensando…");
          }
        }),
        listen<string | null>("task:clipboard", (e) => {
          if (e.payload && e.payload.trim()) {
            setClipboardText(e.payload.trim());
            setActivity("Texto del portapapeles");
            setNotice("Revisa el texto antes de enviarlo al modelo.");
          } else {
            setClipboardText(null);
            setActivity("Portapapeles vacío");
            setNotice("No hay texto en el portapapeles para analizar.");
          }
          setExpanded(true);
        }),
        listen<Preferences>("preferences:changed", (e) => {
          if (
            current.current.hold &&
            (!e.payload.hold ||
              !e.payload.shortcuts ||
              e.payload.talk_key !== current.current.talk_key)
          )
            closeRef.current();
          setProfile(e.payload);
          setMode(e.payload.execution_mode);
        }),
        listen<{ cmd_id: string; label?: string | null }>("agent-target", ({ payload }) => {
          if (payload.label) {
            setSteps((old) =>
              old.map((s) => (s.id === payload.cmd_id ? { ...s, label: payload.label! } : s)),
            );
          }
        }),
        listen<Event>("brain-event", ({ payload: e }) => {
          if (e.type === "command") {
            if (!/^(say|done)\s/.test(e.line.trim()))
              setSteps((old) => [...old, { id: e.id, line: e.line }]);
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
            playCue("confirm", current.current);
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
            playCue("done", current.current);
            setBusy(false);
            setConfirmation(null);
            const text = replies.current.join(" ");
            setActivity("Tarea terminada");
            setNotice(text || "Tarea terminada.");
            setExpanded(true);
            try {
              const comp =
                typeof e.usage?.completion_tokens === "number"
                  ? e.usage.completion_tokens
                  : 0;
              const msVal =
                typeof e.timings_ms?.total === "number" && e.timings_ms.total > 0
                  ? e.timings_ms.total
                  : 0;
              if (comp > 0 && msVal > 0) {
                const tokPerSec = Math.round((comp / (msVal / 1000)) * 10) / 10;
                const raw = localStorage.getItem("aresdive.inferenceHistory");
                const list: number[] = raw ? JSON.parse(raw) : [];
                const next = [...(Array.isArray(list) ? list : []).slice(-19), tokPerSec];
                localStorage.setItem("aresdive.inferenceHistory", JSON.stringify(next));
              }
              const firstCmdMs =
                typeof e.timings_ms?.inference_to_first_command === "number" &&
                e.timings_ms.inference_to_first_command > 0
                  ? Math.round(e.timings_ms.inference_to_first_command)
                  : 0;
              if (firstCmdMs > 0) {
                const rawLat = localStorage.getItem("aresdive.apiLatencyHistory");
                const latList: number[] = rawLat ? JSON.parse(rawLat) : [];
                const nextLat = [...(Array.isArray(latList) ? latList : []).slice(-19), firstCmdMs];
                localStorage.setItem("aresdive.apiLatencyHistory", JSON.stringify(nextLat));
              }
            } catch {}
            const p = current.current;
            if (text && p.spoken && document.visibilityState === "visible") {
              setSpeaking(true);
              const job = p.tts_provider
                ? playCloudTts(text, p.volume)
                : invoke("speak", {
                    text,
                    voice: p.tts_voice,
                    output: p.tts_output,
                    rate: p.rate,
                    volume: p.volume,
                  });
              void job
                .catch((e) => setNotice(String(e)))
                .finally(() => setSpeaking(false));
            }
          } else if (e.type === "error" || e.type === "client_error") {
            setExpanded(true);
            setBusy(false);
            setConfirmation(null);
            playCue("error", current.current);
            setActivity("Error");
            setNotice(e.message);
          } else if (
            e.type === "stopped" ||
            (e.type === "state" && e.state === "idle")
          ) {
            playCue("stop", current.current);
            setBusy(false);
            setConfirmation(null);
            stopCloudTts();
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
  useEffect(() => {
    if (!isTauri()) return;
    const mapped =
      voice.phase === "recording"
        ? "listening"
        : voice.phase === "transcribing"
          ? "transcribing"
          : voice.phase === "idle" && !busy && !confirmation
            ? "idle"
            : null;
    if (mapped) {
      void invoke("report_phase", { phase: mapped, detail: null }).catch(() => undefined);
    }
  }, [voice.phase, busy, confirmation]);
  const recording = useRef(false);
  useEffect(() => {
    const next = voice.phase === "recording";
    if (recording.current !== next) {
      playCue(next ? "listen-start" : "listen-end", profile);
    }
    recording.current = next;
  }, [voice.phase, profile.sounds, profile.volume]);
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
    if (!busy || confirmation) {
      setElapsedMs(0);
      return;
    }
    const startedAt = Date.now();
    const timer = window.setInterval(() => setElapsedMs(Date.now() - startedAt), 200);
    return () => clearInterval(timer);
  }, [busy, confirmation]);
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
    const trimmed = text.trim();
    if (!trimmed || busy) return;
    try {
      const outcome = await invoke<{
        handled: boolean;
        mode: "local_command" | "dictated" | "ignored";
        destination: "typed" | "clipboard" | null;
        text: string | null;
        message: string;
      }>("handle_dictation", {
        text: trimmed,
        onlyLocalCommand: mode !== "dictate",
      });
      if (outcome.handled) {
        playCue("done", current.current);
        setSetupPrompt(null);
        setConsentPrompt(null);
        if (outcome.text) setTranscript(outcome.text);
        setActivity(
          outcome.mode === "local_command"
            ? "Comando local"
            : outcome.destination === "typed"
              ? "Dictado escrito"
              : "Copiado al portapapeles",
        );
        setNotice(outcome.message);
        setExpanded(true);
        return;
      }
    } catch (e) {
      if (mode === "dictate") {
        playCue("error", current.current);
        setActivity("Dictado");
        setNotice(String(e));
        setExpanded(true);
        return;
      }
    }
    replies.current = [];
    setExpanded(false);
    setActivity("Conectando…");
    setSteps([]);
    setNotice("Conectando con el modelo…");
    setBusy(true);
    try {
      await invoke("start_task", {
        text: trimmed,
        observeWindow: mode !== "dry-run",
        realMode: mode !== "dry-run",
        driveMode: mode === "drive",
      });
    } catch (e) {
      const msg = String(e);
      const setup = parseSetupError(msg, "models");
      const consent = parseConsentError(msg);
      if (setup) {
        setSetupPrompt(setup);
        setActivity(setup.title);
        setNotice(setup.message);
      } else if (consent) {
        setConsentPrompt({ ...consent, pendingText: trimmed });
        setActivity("Consentimiento requerido");
        setNotice(`Autoriza el envío de datos a ${consent.provider} antes de continuar.`);
      } else {
        setSetupPrompt(null);
        setNotice(msg);
        setActivity("Error");
      }
      setExpanded(true);
      setBusy(false);
    }
  }
  async function respond(accepted: boolean, rememberForTask = false) {
    if (!confirmation) return;
    try {
      await invoke("confirm_action", {
        requestId: confirmation.id,
        accepted,
        rememberForTask,
      });
      setConfirmation(null);
      setNotice(
        accepted
          ? rememberForTask
            ? "Continuando (aprobando acciones en esta tarea)…"
            : "Continuando…"
          : "Acción cancelada.",
      );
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
                        : confirmation ? "Esperando confirmación" : speaking ? "Hablando…" : busy ? `${activity || "Interpretando…"}${elapsedMs >= 400 ? ` ${(elapsedMs / 1000).toFixed(1)} s` : ""}` : expanded ? (activity || "Detalles") : ""}
                </strong>
              </div>
              <div
                ref={meter}
                className="voice-wave"
                data-active={voice.phase === "recording"}
                aria-hidden="true"
                hidden={voice.phase !== "recording"}
              >
                {Array.from({ length: VOICE_BANDS }).map((_, i) => (
                  <i key={i} />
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
                    {mode === "dictate"
                      ? `Sin LLM${appCtx?.executable ? ` · ${appCtx.executable}` : " · Local / Voz"}`
                      : profile.provider
                        ? `${profile.provider}${profile.model ? ` · ${profile.model}` : ""}`
                        : "Sin proveedor configurado"}
                  </span>
                  <button
                    type="button"
                    onClick={() => modeRef.current()}
                    title="Cambiar modo (Ctrl+Alt+M)"
                    style={{
                      background: "transparent",
                      border: "none",
                      color: "inherit",
                      font: "inherit",
                      cursor: "pointer",
                      padding: 0,
                    }}
                  >
                    Modo ·{" "}
                    {mode === "dictate"
                      ? "Dictado"
                      : mode === "dry-run"
                        ? "Ensayo"
                        : mode === "background"
                          ? "UI Automation"
                          : "Drive"}
                  </button>
                </div>
                {setupPrompt ? (
                  <section
                    className="launcher-confirm"
                    role="alert"
                    aria-label={setupPrompt.title}
                  >
                    <strong>{setupPrompt.title}</strong>
                    <p>{setupPrompt.message}</p>
                    <div className="flex gap-2">
                      <Button
                        variant="outline"
                        onClick={() => setSetupPrompt(null)}
                      >
                        Cerrar
                      </Button>
                      <Button
                        onClick={() => {
                          const targetTab = setupPrompt.tab;
                          setSetupPrompt(null);
                          void invoke("show_settings", { tab: targetTab }).catch(
                            (e) => setNotice(String(e)),
                          );
                        }}
                      >
                        {setupPrompt.tab === "voice"
                          ? "Configurar voz y API key"
                          : "Configurar modelo y API key"}
                      </Button>
                    </div>
                  </section>
                ) : (
                  <p className="launcher-status" role="status">
                    {notice || "Habla para iniciar una tarea."}
                  </p>
                )}
                {transcript && (
                  <blockquote className="voice-transcript">
                    <span>Tu petición</span>
                    <p>{transcript}</p>
                  </blockquote>
                )}
                {mode !== "dry-run" && mode !== "dictate" && (
                  <p className="launcher-hint">
                    Selecciona la ventana al iniciar. Cada acción requiere tu
                    aprobación. Esc dos veces detiene la tarea.
                  </p>
                )}
                {steps.length > 0 && (
                  <ol className="launcher-steps flex flex-wrap gap-1.5 list-none p-0">
                    {steps.map((s, i) => (
                      <li key={s.id ?? i} className="inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs">
                        <code>{s.line}</code>
                        {s.label && <span className="opacity-70">· {s.label}</span>}
                      </li>
                    ))}
                  </ol>
                )}
                {clipboardText && !busy && !confirmation && (
                  <section
                    className="launcher-confirm"
                    aria-label="Analizar portapapeles"
                  >
                    <strong>Texto del portapapeles</strong>
                    <p style={{ maxHeight: 80, overflow: "auto", whiteSpace: "pre-wrap" }}>
                      {clipboardText.slice(0, 320)}
                      {clipboardText.length > 320 ? "…" : ""}
                    </p>
                    <div className="flex gap-2">
                      <Button
                        variant="outline"
                        onClick={() => setClipboardText(null)}
                      >
                        Descartar
                      </Button>
                      <Button
                        onClick={() => {
                          const text = clipboardText;
                          setClipboardText(null);
                          setTranscript(text);
                          void submit(`Analiza este texto:\n\n${text}`);
                        }}
                      >
                        Analizar texto
                      </Button>
                    </div>
                  </section>
                )}
                {consentPrompt && (
                  <section
                    className="launcher-confirm"
                    aria-label="Consentimiento de datos remotos"
                  >
                    <strong>Envío externo · {consentPrompt.provider}</strong>
                    <p>
                      Este proveedor no es local. Se enviará tu petición transcrita
                      {mode !== "dry-run" ? " y nombres saneados de controles" : ""}
                      {consentPrompt.endpoint ? ` a ${consentPrompt.endpoint}` : ""}.
                      Puedes revocar este permiso en Configuración → Privacidad.
                    </p>
                    <div className="flex gap-2">
                      <Button
                        variant="outline"
                        onClick={() => {
                          setConsentPrompt(null);
                          setNotice("Envío cancelado.");
                        }}
                      >
                        Cancelar
                      </Button>
                      <Button
                        onClick={() => {
                          const pending = consentPrompt;
                          void invoke("grant_provider_consent", {
                            provider: pending.provider,
                            endpoint: pending.endpoint,
                          })
                            .then(() => {
                              setConsentPrompt(null);
                              if (pending.pendingText) {
                                void submit(pending.pendingText);
                              } else {
                                setNotice("Consentimiento guardado. Vuelve a hablar para continuar.");
                              }
                            })
                            .catch((err) => setNotice(String(err)));
                        }}
                      >
                        Permitir este proveedor
                      </Button>
                    </div>
                  </section>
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
                        onClick={() => void respond(true, false)}
                        disabled={remaining === 0}
                      >
                        Aprobar acción
                      </Button>
                      <Button
                        variant="secondary"
                        onClick={() => void respond(true, true)}
                        disabled={remaining === 0}
                        title="Aprobar acciones en esta misma ventana hasta terminar la tarea"
                      >
                        Aprobar esta tarea
                      </Button>
                    </div>
                  </section>
                )}
                {speaking && (
                  <Button
                    variant="outline"
                    onClick={() => {
                      stopCloudTts();
                      void invoke("stop_speech");
                    }}
                  >
                    Detener voz
                  </Button>
                )}
                {busy ? (
                  <div className="flex gap-2">
                    <Button
                      variant="outline"
                      onClick={() => void invoke("toggle_pause")}
                    >
                      {paused ? "Reanudar" : "Pausar"}
                    </Button>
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
                  </div>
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
