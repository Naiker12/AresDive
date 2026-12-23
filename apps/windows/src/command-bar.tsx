import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AnimatePresence, m } from "motion/react";
import { Mic, Square, X, LoaderCircle, Send, Settings } from "lucide-react";
import { Button } from "@/components/ui/button";
import { isBarSettingsClick } from "./pointer-options";
import { useLiveAudio } from "./features/voice/live-audio";
import { useVoice } from "./use-voice";
import { useListenSession } from "./use-listen-session";
import { routeSessionPhrase } from "./listen-rules";
import { VOICE_BANDS } from "./voice-meter";
import { playCue } from "./sound-manager";
import { playCloudTts, stopCloudTts } from "./tts-player";
import { defaults, type ExecutionMode, type Preferences } from "./preferences";
import { variants } from "@/motion/tokens";
import type {
  ConfirmRequest,
} from "../../../packages/protocol/message";
import { AgentMark } from "@/components/agent-mark";
import { uiLabels, validUiState, type UiState } from "./ui-state";
import { noticeFor, voiceSummary } from "./human-notice";
import { decisionMatches } from "./actions-guards";
import { updateTarget, updateResult, type TaskStep } from "./task-steps";

import {
  deriveProviderStatus, parseSetupError, parseConsentError, formatOutcomeMessage,
  type Event, type ConsentPrompt, type SetupPrompt, type AppContextInfo,
} from "./features/command-bar/status";
import { LuminousOrb } from "./features/command-bar/LuminousOrb";
import { navigateHistoryDown, navigateHistoryUp, pushHistory } from "./features/command-bar/history";

export function CommandBar() {
  // Tauri hides the native window until ready. Render before its first show event.
  const [open, setOpen] = useState(true);
  const [bubble, setBubble] = useState(false);
  const [transcript, setTranscript] = useState("");
  const [partial,setPartial]=useState("");
  const [expanded, setExpanded] = useState(false);
  const [speaking, setSpeaking] = useState(false);
  const [profile, setProfile] = useState(defaults);
  const [busy, setBusy] = useState(false);
  const [localPending, setLocalPending] = useState(false);
  const submitting = useRef(false);
  const [uiState, setUiState] = useState<UiState>("idle");
  const [notice, setNotice] = useState("");
  const [activity,setActivity]=useState("");
  const [steps, setSteps] = useState<TaskStep[]>([]);
  const [elapsedMs, setElapsedMs] = useState(0);
  const [confirmation, setConfirmation] = useState<ConfirmRequest | null>(null);
  const [consentPrompt, updateConsentPrompt] = useState<ConsentPrompt | null>(null);
  const consentSerial = useRef(0);
  const setConsentPrompt = (value: ConsentPrompt | null) => { if (value) consentSerial.current++; updateConsentPrompt(value); };
  const clipboardSerial = useRef(0);
  const requestHandler = useRef<(request: { id: string; token: string | null }) => void>(() => undefined);
  const requestDrainActive = useRef(false);
  const approvalPending = useRef<string | null>(null);
  const consentPending = useRef(false);
  const consentConsumed = useRef<string | null>(null);
  const clipboardConsumed = useRef<string | null>(null);
  const snapshotRevision = useRef(Date.now() * 1000);
  const [setupPrompt, setSetupPrompt] = useState<SetupPrompt | null>(null);
  const [appCtx, setAppCtx] = useState<AppContextInfo | null>(null);
  const [clipboardText, setClipboardText] = useState<string | null>(null);
  const [paused, setPaused] = useState(false);
  const [remaining, setRemaining] = useState(0);
  const [lastLatencyMs, setLastLatencyMs] = useState<number | null>(null);
  const [lastProviderError, setLastProviderError] = useState<string | null>(null);
  const [liveActive, setLiveActive] = useState(false);
  const [liveTask, setLiveTask] = useState<string | null>(null);
  const liveMic = useLiveAudio(busy && liveActive ? liveTask : null, profile.microphone, paused || !!confirmation);
  const liveText = useRef("");
  const [mode, setMode] = useState<ExecutionMode>(defaults.execution_mode);
  const [typedText, setTypedText] = useState("");
  const cmdHistory = useRef<string[]>([]);
  const historyIdx = useRef<number | null>(null);
  const historyDraft = useRef("");
  const gearRef = useRef<HTMLButtonElement>(null);
  const gearCursor = useRef<HTMLSpanElement>(null);
  const gearMotion = useRef<Animation | null>(null);
  useEffect(() => () => gearMotion.current?.cancel(), []);
  const textInputRef = useRef<HTMLInputElement>(null);
  const meter = useRef<HTMLDivElement>(null);
  const micButton = useRef<HTMLButtonElement>(null);
  const toggleRef = useRef<() => void>(() => undefined);
  const sessionEventRef = useRef<(cmd: string) => void>(() => undefined);
  const closeRef = useRef<() => void>(() => undefined);
  const confirmRef = useRef<() => void>(() => undefined);
  const deadline = useRef(0);
  const current = useRef(profile);
  current.current = profile;
  const busyRef = useRef(busy);
  busyRef.current = busy;
  const confirmStateRef = useRef(confirmation);
  confirmStateRef.current = confirmation;
  const consentStateRef = useRef(consentPrompt);
  consentStateRef.current = consentPrompt;
  const speakingStateRef = useRef(speaking);
  speakingStateRef.current = speaking;
  const replies = useRef<string[]>([]);
  const holdRef = useRef((_: boolean) => {});
  const [guideVisible, setGuideVisible] = useState(false);
  const [voiceIssue, setVoiceIssue] = useState("");
  const [inlineError, setInlineError] = useState("");
  const onVoiceError = (message: string) => {
    setPartial("");
    setExpanded(false);
    const setup = parseSetupError(message, "voice");
    if (setup) {
      setSetupPrompt(null);
      setActivity(setup.title);
      setVoiceIssue(setup.title);
      setNotice(setup.message);
      void invoke("show_notice", { text: setup.title, action: "open-settings:voice", kind: "warning", key: "voice-error" }).catch(() => setInlineError(setup.title));
      playCue("error", current.current);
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
    playCue("error", current.current);
    setActivity("Error de voz");
    const short = voiceSummary(message);
    setVoiceIssue(short);
    setNotice(short);
    void invoke("show_notice", { text: short, action: "retry-voice", kind: "error", key: "voice-error" })
      .catch(() => setInlineError(short));
  };
  const voice = useVoice({
    meter,
    profile,
    onPartial: setPartial,
    onText: (text) => {
      setPartial("");
      setTranscript(text);
      void submit(text);
    },
    onError: onVoiceError,
  });
  const listenSession = useListenSession({
    meter,
    profile,
    speaking,
    onPhrase: (text) => {
      const decision = routeSessionPhrase(text, {
        busy: busyRef.current,
        confirmationPending: !!confirmStateRef.current,
        consentPending: !!consentStateRef.current,
        speaking: speakingStateRef.current,
      });
      if (decision.action === "submit") {
        setTranscript(decision.text);
        void submit(decision.text);
      } else if (decision.action === "control") {
        if (decision.command === "pause" && busyRef.current) {
          void invoke("toggle_pause");
        } else if (decision.command === "cancel" && confirmStateRef.current) {
          void respond(false);
        } else if (decision.command === "stop" || decision.command === "cancel") {
          if (confirmStateRef.current) void respond(false);
          else if (consentStateRef.current) { setConsentPrompt(null); setExpanded(false); setNotice("Envío cancelado."); }
          else if (busyRef.current) void invoke("stop_task").catch(() => undefined);
          else listenSession.stop("manual", "Sesión detenida.");
        }
      } else if (decision.reason === "confirm_only_manual") {
        void invoke("show_notice", { text: "Aprobación solo manual (clic o Ctrl+Enter)", kind: "warning", key: "session-rule" }).catch(() => undefined);
      } else if (decision.reason === "busy") {
        void invoke("show_notice", { text: "Ignorado: hay una tarea en curso", kind: "info", key: "session-rule" }).catch(() => undefined);
      }
    },
    onNotice: (text, kind = "info") => {
      void invoke("show_notice", { text, kind, key: "session-info" }).catch(() => undefined);
    },
    onError: onVoiceError,
    onStopped: (reason, message) => {
      playCue("stop", current.current);
      if (reason === "error") return;
      const text =
        message ||
        (reason === "lock"
          ? "Sesión cerrada al bloquear el equipo."
          : reason === "esc"
            ? "Sesión detenida con Esc Esc."
            : "Sesión de escucha terminada.");
      setActivity("Sesión detenida");
      setNotice(text);
      void invoke("show_notice", {
        text,
        action: "resume-session",
        kind: reason === "idle" || reason === "quota_duration" ? "warning" : "info",
        key: "session-state",
      }).catch(() => undefined);
    },
  });
  const isSessionMode = profile.listen_mode === "session";
  const isListeningWave = voice.phase === "recording" || listenSession.state === "capturing";
  const isTranscribing = voice.phase === "transcribing" || listenSession.state === "transcribing";
  const isRequesting = voice.phase === "requesting" || listenSession.state === "requesting";
  const anyVoiceActive = voice.phase !== "idle" || listenSession.active;
  sessionEventRef.current = (cmd) => {
    if (cmd === "stop") {
      listenSession.stop("esc");
    } else if (cmd === "lock") {
      listenSession.stop("lock");
    } else if (cmd === "start") {
      if (!listenSession.active) {
        const p = current.current;
        const local = !p.voice_provider || p.voice_provider === "Whisper local";
        void listenSession.start();
        void invoke("show_notice", {
          text: local
            ? "Sesión iniciada · Esc Esc para detener"
            : `Sesión iniciada · Frases a ${p.voice_provider}`,
          action: "stop-session",
          kind: "info",
          key: "session-state",
        }).catch(() => undefined);
      }
    } else if (cmd === "toggle") {
      if (listenSession.active) listenSession.stop("manual");
      else sessionEventRef.current("start");
    }
  };
  holdRef.current = (pressed) => {
    if (!isSessionMode && (!pressed || (!busy && !confirmation && !consentPrompt && !submitting.current))) voice.hold(pressed);
  };
  toggleRef.current = () => {
    setInlineError("");
    setVoiceIssue("");
    if (!isSessionMode && (isTranscribing || isRequesting)) {
      voice.cancel();
      setPartial("");
      return;
    }
    if (isSessionMode) {
      sessionEventRef.current("toggle");
    } else if (!busy && !confirmation && !consentPrompt && !submitting.current) {
      void invoke("dismiss_notice", { key: "voice-error" }).catch(() => undefined);
      voice.toggle();
    }
  };
  const gestureDecision = useRef<(accept: boolean) => void>(() => {});
  gestureDecision.current = (accept) => {
    if (confirmation && (!accept || confirmation.risk === "R1")) void respond(accept);
  };
  confirmRef.current = () => { if(confirmation && remaining>0) void respond(true); };
  closeRef.current = () => {
    if (busy && liveActive) {
      setLiveTask(null);
      void invoke("stop_task").catch(() => {});
    }
    gearMotion.current?.cancel();
    voice.cancel();
    setPartial("");
    setInlineError("");
    setVoiceIssue("");
    if (!confirmation && !consentPrompt) setExpanded(false);
    for (const key of ["voice-error", "live-voice", "task"]) {
      void invoke("dismiss_notice", { key }).catch(() => undefined);
    }
    if (!busy && !listenSession.active) {
      stopCloudTts();
      void invoke("stop_speech");
    }
    if (current.current.on_hide === "bubble" || listenSession.active) setBubble(true);
    else { setBubble(false); setOpen(false); }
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
        listen<string>("live:ready", ({ payload }) => setLiveTask(payload)),
        listen("command-bar:show", () => {
          setBubble(false);
          setOpen(true);
          void invoke<AppContextInfo>("active_app_context")
            .then(setAppCtx)
            .catch(() => setAppCtx(null));
          requestAnimationFrame(() => textInputRef.current?.focus());
        }),
        listen<boolean>("guide-visible", ({ payload }) => setGuideVisible(payload)),
        listen("command-bar:hide", () => closeRef.current()),
        listen<{ state: string }>("ui:event", ({ payload }) => { if (validUiState(payload.state)) setUiState(payload.state); }),

        listen("actions:request", () => {
          if (requestDrainActive.current) return;
          requestDrainActive.current = true;
          void (async () => {
            try {
              for (;;) {
                const requests = await invoke<Array<{ id: string; token: string | null }>>("actions_take_requests");
                if (!requests.length) break;
                requests.forEach(request => requestHandler.current(request));
              }
            } finally { requestDrainActive.current = false; }
          })();
        }),
        listen<boolean>("voice:hold", (e) => holdRef.current(e.payload)),
        listen("voice:toggle", () => toggleRef.current()),
        listen("provider:switch-back", () => {
          setLastProviderError(null);
          setNotice("Volviendo al proveedor principal.");
          void invoke("show_notice", {
            text: `Proveedor principal: ${current.current.provider || "sin configurar"}`,
            kind: "info",
            key: "provider-switch",
          }).catch(() => undefined);
        }),
        listen<string>("voice:session", (e) => sessionEventRef.current(e.payload)),
        listen<boolean>("gesture:decision", e => gestureDecision.current(e.payload)),
        listen("task:confirm", () => confirmRef.current()),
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
            void invoke("show_notice", { text: "Tarea en pausa", kind: "warning", key: "task-paused" }).catch(() => undefined);
          } else {
            setActivity("Pensando…");
            void invoke("dismiss_notice", { key: "task-paused" }).catch(() => undefined);
          }
        }),
        listen<string | null>("task:clipboard", (e) => {
          if (e.payload && e.payload.trim()) {
            clipboardSerial.current++;
            setClipboardText(e.payload.trim());
            setActivity("Texto del portapapeles");
            setNotice("Revisa el texto antes de enviarlo al modelo.");
            setExpanded(true);
          } else {
            setClipboardText(null);
            setActivity("Portapapeles vacío");
            setNotice("No hay texto en el portapapeles para analizar.");
            void invoke("show_notice", { text: "Portapapeles vacío", kind: "info", key: "clipboard" }).catch(() => undefined);
          }
        }),
        listen<Preferences>("preferences:changed", (e) => {
          const prev = current.current;
          if (
            prev.provider !== e.payload.provider ||
            prev.model !== e.payload.model ||
            prev.endpoint !== e.payload.endpoint
          ) {
            setLastLatencyMs(null);
            setLastProviderError(null);
          }
          if (
            prev.hold &&
            (!e.payload.hold ||
              !e.payload.shortcuts ||
              e.payload.talk_key !== prev.talk_key)
          )
            closeRef.current();
          setProfile(e.payload);
          setMode(e.payload.execution_mode);
        }),
        listen<{ cmd_id: string; phase: "proposed" | "approved" | "acting" | "done" | "rejected"; label?: string | null }>("agent-target", ({ payload }) => {
          setSteps(old => updateTarget(old, payload.cmd_id, payload.phase, payload.label));
        }),
        listen<Event>("brain-event", ({ payload: e }) => {
          if (e.type === "capture_warning") {
            setNotice(e.message);
            void invoke("show_notice", {text:e.message,kind:"warning",key:"capture"}).catch(() => {});
          } else if (e.type === "live_transcript") {
            if (e.role === "user") setTranscript(e.text);
            if (e.role === "assistant") {
              liveText.current = (liveText.current + e.text).slice(-500);
              setNotice(liveText.current);
              void invoke("show_notice", { text: liveText.current, kind: "live", key: "task" }).catch(() => {});
            }
          } else if (e.type === "live_action_blocked") {
            setActivity("Acción bloqueada");
          } else if (e.type === "command") {
            if (!/^(say|done)\s/.test(e.line.trim()))
              setSteps((old) => [...old, { id: e.id, line: e.line, status: "pending" }]);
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
            const labels:Record<string,string>={open_app:"Abriendo aplicación",open_url:"Abriendo enlace",drag:"Arrastrando",move:"Moviendo cursor",click:"Haciendo clic",double:"Haciendo doble clic",type:"Escribiendo",press:"Pulsando tecla",scroll:"Desplazando",wait:"Esperando",open:"Abriendo",say:"Preparando respuesta",done:"Finalizando"};
            setActivity(labels[kind]||"Ejecutando acción");
          } else if (e.type === "action-result") {
            setSteps(old => updateResult(old, e.cmd_id, e.ok));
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
            setExpanded(false);
            setConfirmation(null);
            const text = replies.current.join(" ");
            const verdictText = formatOutcomeMessage(e.outcome);
            setActivity("Tarea terminada");
            setNotice(text || verdictText || "Tarea terminada.");
            setLastProviderError(null);
            void invoke("show_notice", {
              text: e.outcome && !["executed", "answered"].includes(e.outcome.verdict) ? verdictText || text || "Sin veredicto" : text || verdictText || "Tarea terminada",
              kind: e.outcome?.verdict === "executed" ? "success" : !e.outcome || ["simulated", "answered"].includes(e.outcome.verdict) ? "info" : "warning",
              key: "task",
            }).catch(() => undefined);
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
                setLastLatencyMs(firstCmdMs);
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
            setBusy(false);
            setConfirmation(null);
            const human = noticeFor(e.type === "error" ? e.code : "client_error", e.message);
            const outcome = e.type === "error" ? formatOutcomeMessage(e.outcome) : null;
            const detail = [human.full, human.nextStep, outcome].filter(Boolean).join(" ");
            setLastProviderError(e.message);
            playCue("error", current.current);
            setActivity("Error");
            setNotice(detail);
            setExpanded(false);
            void invoke("show_notice", {
              text: human.short,
              action: human.action ?? null,
              kind: "error",
              key: "task",
            }).catch(() => setInlineError("No se pudo mostrar el aviso"));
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
            setNotice("Tarea detenida.");
            setExpanded(false);
            void invoke("show_notice", { text: "Tarea detenida", kind: "info", key: "task" }).catch(() => undefined);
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
      void invoke("resize_command_bar", { bubble, listening: isListeningWave || isTranscribing || busy || localPending || typedText.trim().length > 0 }).catch(() => undefined);
  }, [profile.bar_width, profile.bar_position, isListeningWave, isTranscribing, bubble, busy, localPending, typedText.trim().length > 0]);
  useEffect(() => {
    if (voice.phase !== "requesting" && listenSession.state !== "requesting") return;
    void invoke("dismiss_notice", { key: "voice-error" }).catch(() => undefined);
    void invoke("dismiss_notice", { key: "task" }).catch(() => undefined);
  }, [voice.phase, listenSession.state]);
  useEffect(() => {
    if (!busy && !localPending && !bubble && !confirmation && !consentPrompt &&
        voice.phase === "idle" && !listenSession.active && document.hasFocus() &&
        document.activeElement === document.body) {
      textInputRef.current?.focus({ preventScroll: true });
    }
  }, [busy, localPending, bubble, confirmation, consentPrompt, voice.phase, listenSession.active, speaking]);
  const providerStatus = deriveProviderStatus(profile, lastLatencyMs, lastProviderError);
  useEffect(() => {
    if (!isTauri()) return;
    if (voice.phase === "recording" && partial.trim()) {
      void invoke("show_notice", { text: partial.trim(), kind: "live", key: "live-voice" }).catch(() => undefined);
    } else if (voice.phase !== "recording") {
      void invoke("dismiss_notice", { key: "live-voice" }).catch(() => undefined);
    }
  }, [voice.phase, partial]);
  const isSlow = elapsedMs >= 5000;
  useEffect(() => {
    if (!isTauri()) return;
    // The bar already announces the current step. Only add context when the wait is long.
    if (busy && !confirmation && !consentPrompt && !expanded && !paused && isSlow &&
        (activity === "Conectando…" || activity === "Pensando…" || !activity)) {
      void invoke("show_notice", { text: "El modelo está tardando…", kind: "live", key: "task" }).catch(() => undefined);
    } else if (busy || consentPrompt || confirmation) {
      void invoke("dismiss_notice", { key: "task" }).catch(() => undefined);
    }
  }, [busy, confirmation, consentPrompt, expanded, activity, isSlow, paused]);
  useEffect(() => {
    if (!isTauri()) return;
    const snapshot = { activity, notice, transcript, steps, confirmation, remaining, consent: consentPrompt,
      consentToken: String(consentSerial.current), setup: setupPrompt, clipboard: clipboardText,
      clipboardToken: String(clipboardSerial.current), busy, paused, speaking, mode,
      provider: profile.provider, model: profile.model, executable: appCtx?.executable ?? "", elapsedMs,
      providerStatus };
    void invoke("actions_update", { revision: ++snapshotRevision.current, snapshot }).catch(() => undefined);
  }, [activity, notice, transcript, steps, confirmation, remaining, consentPrompt, setupPrompt, clipboardText, busy, paused, speaking, mode, profile.provider, profile.model, appCtx, elapsedMs, lastLatencyMs, lastProviderError]);
  const previousConfirmation = useRef<string | null>(null);
  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    const id = confirmation?.id ?? null;
    const previousId = previousConfirmation.current;
    previousConfirmation.current = id;
    void (async () => {
      let anchored = false;
      try { anchored = await invoke<boolean>("confirmation_visibility", { requestId: id, previousId }); }
      catch { /* The existing activity window remains the fallback. */ }
      if (active) await invoke("actions_visibility", { visible: expanded && !anchored, focus: expanded && (!!consentPrompt || (!!id && !anchored)) });
    })().catch(() => undefined);
    return () => { active = false; };
  }, [expanded, confirmation?.id, consentPrompt]);
  const voiceWasActive = useRef(false);
  useEffect(() => {
    if (!isTauri()) return;
    const endedVoice = voiceWasActive.current && !anyVoiceActive;
    voiceWasActive.current = anyVoiceActive;
    const mapped =
      isListeningWave
        ? "listening"
        : isTranscribing
          ? "transcribing"
          : listenSession.active && !busy && !confirmation
            ? "session"
            : endedVoice && !busy && !confirmation
              ? "idle"
              : null;
    if (mapped) {
      void invoke("report_phase", { phase: mapped, detail: null }).catch(() => undefined);
    }
  }, [isListeningWave, isTranscribing, listenSession.active, anyVoiceActive, busy, confirmation]);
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
      bubble ||
      busy ||
      confirmation ||
      consentPrompt ||
      expanded ||
      speaking ||
      typedText.length > 0 ||
      anyVoiceActive
    )
      return;
    const blur = () => closeRef.current();
    window.addEventListener("blur", blur);
    return () => window.removeEventListener("blur", blur);
  }, [profile.hide_blur, bubble, busy, confirmation, consentPrompt, expanded, speaking, typedText.length > 0, anyVoiceActive]);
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
    if (!trimmed) return;
    if (paused && /^(?:ok\s+|por favor\s+)?(?:contin[uú]a|continuar|reanuda|reanudar|sigue|continue|resume)$/i.test(trimmed)) {
      void invoke("toggle_pause").catch(() => undefined);
      return;
    }
    if (busyRef.current || submitting.current || confirmStateRef.current) return;
    submitting.current = true;
    setInlineError("");
    setVoiceIssue("");
    setLocalPending(true);
    setExpanded(false);
    setActivity("Procesando…");
    void invoke("dismiss_notice", { key: "voice-error" }).catch(() => undefined);
    if ((mode === "actuar" || mode === "live") && isBarSettingsClick(trimmed)) {
      const gear = gearRef.current;
      const cursor = gearCursor.current;
      try {
        if (!gear || gear.disabled || !cursor) throw new Error("Configuración no disponible");
        setActivity("Configuración");
        void invoke("dismiss_notice", { key: "task" }).catch(() => undefined);
        if (current.current.visual_effects && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
          const animation = cursor.animate([
            { transform: "translateX(-135px)", opacity: 0 },
            { transform: "translateX(-128px)", opacity: 1, offset: 0.12 },
            { transform: "translateX(0)", opacity: 1, offset: 0.82 },
            { transform: "scale(.85)", opacity: 1 },
          ], { duration: 740, easing: "ease-in-out" });
          gearMotion.current = animation;
          await animation.finished;
        }
        if (!gear.isConnected || gear.disabled || !document.hasFocus()) return;
        gear.click();
      } catch (error) {
        if (!(error instanceof DOMException && error.name === "AbortError")) {
          setInlineError("No se pudo activar Configuración");
        }
      } finally {
        gearMotion.current = null;
        submitting.current = false;
        setLocalPending(false);
      }
      return;
    }
    const progress = window.setTimeout(() => {
      void invoke("show_notice", { text: "Comprobando resultado…", kind: "live", key: "task" }).catch(() => undefined);
    }, 300);
    try {
      const outcome = await invoke<{
        handled: boolean;
        mode: "local_command" | "dictated" | "ignored" | "simulated";
        destination: "typed" | "clipboard" | null;
        text: string | null;
        message: string;
      }>("handle_dictation", {
        text: trimmed,
        executionMode: mode,
      });
      if (outcome.handled) {
        playCue("done", current.current);
        setSetupPrompt(null);
        setConsentPrompt(null);
        if (outcome.text) setTranscript(outcome.text);
        setActivity(
          outcome.mode === "simulated" ? "Vista previa" : outcome.mode === "local_command"
            ? "Comando local"
            : outcome.destination === "typed"
              ? "Dictado escrito"
              : "Copiado al portapapeles",
        );
        setNotice(outcome.message);
        const informational = outcome.mode === "simulated" || /^(Abriendo|Cambi[oó]|Comando local)/.test(outcome.message);
        void invoke("show_notice", { text: outcome.message, kind: informational ? "info" : "success", key: "task" }).catch(() => undefined);
        return;
      }
    } catch (e) {
      // A failed local command must never be executed a second time by the model.
      playCue("error", current.current);
      setActivity("Error");
      setNotice(String(e));
      void invoke("show_notice", { text: String(e), kind: "error", key: "task" }).catch(() => setInlineError("No se pudo mostrar el aviso"));
      return;
    } finally {
      window.clearTimeout(progress);
      submitting.current = false;
      setLocalPending(false);
    }
    const live = mode === "live";
    if (live && !current.current.send_screenshots) {
      setActivity("Capturas desactivadas");
      setInlineError("Activa el envío de capturas en Privacidad para usar En vivo.");
      return;
    }
    if (live && !window.confirm("¿Compartir la ventana seleccionada con " + current.current.provider +
      " durante esta sesión? Se enviará tu petición y hasta una captura por segundo de la ventana y de las aplicaciones que pidas abrir. Puede aumentar el coste. Pulsa Detener para terminar.")) {
      setActivity("En vivo cancelado");
      return;
    }
    const liveVoice = live && window.confirm("¿Activar el micrófono continuo y las respuestas de voz en esta sesión? Se enviará audio a " + current.current.provider + ". Cancela para continuar solo con texto y pantalla.");
    if (live && listenSession.active) listenSession.stop("manual");
    setLiveTask(null);
    liveText.current = "";
    setLiveActive(live);
    replies.current = [];
    setActivity("Conectando…");
    setSteps([]);
    setNotice("Conectando con el modelo…");
    setBusy(true);
    try {
      await invoke("start_task", {
        text: trimmed,
        observeWindow: mode !== "dictate",
        realMode: mode !== "dictate",
        driveMode: mode === "actuar" || live,
        liveConsent: live,
        liveVoice,
      });
    } catch (e) {
      const msg = String(e);
      const setup = parseSetupError(msg, "models");
      const consent = parseConsentError(msg);
      if (setup) {
        setSetupPrompt(null);
        setActivity(setup.title);
        setNotice(setup.message);
        void invoke("show_notice", { text: setup.title, action: "open-settings:models", kind: "warning", key: "task" }).catch(() => setInlineError(setup.title));
      } else if (consent) {
        setConsentPrompt({ ...consent, pendingText: trimmed });
        setActivity("Consentimiento requerido");
        setNotice(`Autoriza el envío de datos a ${consent.provider} antes de continuar.`);
        setExpanded(true);
      } else {
        setSetupPrompt(null);
        setNotice(msg);
        setActivity("Error");
        setExpanded(false);
        void invoke("show_notice", { text: msg, action: "open-settings:models", kind: "error", key: "task" }).catch(() => setInlineError("No se pudo mostrar el aviso"));
      }
      setBusy(false);
    }
  }
  async function respond(accepted: boolean, rememberForTask = false) {
    if (!confirmation || (accepted && Date.now() >= deadline.current) || approvalPending.current === confirmation.id) return;
    approvalPending.current = confirmation.id;
    try {
      await invoke("confirm_action", {
        requestId: confirmation.id,
        accepted,
        rememberForTask,
      });
      setConfirmation(null);
      setExpanded(false);
      setNotice(
        accepted
          ? rememberForTask
            ? "Continuando (aprobando acciones en esta tarea)…"
            : "Continuando…"
          : "Acción cancelada.",
      );
    } catch (e) {
      setNotice(String(e));
    } finally {
      approvalPending.current = null;
    }
  }
  requestHandler.current = ({ id, token }) => {
    const decision = decisionMatches(id, token, { confirmationId: confirmation?.id ?? null,
      consentToken: consentPrompt ? String(consentSerial.current) : null, deadline: deadline.current, now: Date.now() });
    switch (id) {
      case "close": if (!confirmation && !consentPrompt) setExpanded(false); break;
      case "cancel-confirm": if (decision) void respond(false); break;
      case "approve-confirm": if (decision) void respond(true); break;
      case "approve-task": if (decision) void respond(true, true); break;
      case "cancel-consent":
        if (decision && consentPrompt && !consentPending.current && consentConsumed.current !== token) { consentConsumed.current = token; setConsentPrompt(null); setExpanded(false); setNotice("Envío cancelado."); }
        break;
      case "approve-consent":
        if (decision && consentPrompt && !consentPending.current && consentConsumed.current !== token) {
          const pending = consentPrompt; consentPending.current = true; consentConsumed.current = token;
          void invoke("grant_provider_consent", { provider: pending.provider, endpoint: pending.endpoint })
            .then(() => { setConsentPrompt(null); setExpanded(false); if (pending.pendingText) void submit(pending.pendingText); else setNotice("Consentimiento guardado. Vuelve a hablar para continuar."); })
            .catch(err => { consentConsumed.current = null; setNotice(String(err)); }).finally(() => { consentPending.current = false; });
        }
        break;
      case "discard-clipboard": if (clipboardText && token === String(clipboardSerial.current) && clipboardConsumed.current !== token) { clipboardConsumed.current = token; setClipboardText(null); setExpanded(false); } break;
      case "submit-clipboard": if (clipboardText && token === String(clipboardSerial.current) && clipboardConsumed.current !== token && !busy && !confirmation) { clipboardConsumed.current = token; const text = clipboardText; setClipboardText(null); setTranscript(text); void submit(`Analiza este texto:

${text}`); } break;
      case "pause": if (busy) void invoke("toggle_pause"); break;
      case "stop": if (busy) void invoke("stop_task").catch(e => setNotice(String(e))); break;
      case "stop-speech": stopCloudTts(); void invoke("stop_speech"); break;
      case "dismiss-setup": setSetupPrompt(null); break;
      case "open-setup": if (setupPrompt) { const tab = setupPrompt.tab; setSetupPrompt(null); void invoke("show_settings", { tab }).catch(e => setNotice(String(e))); } break;
      case "open-models": void invoke("show_settings", { tab: "models" }).catch(e => setNotice(String(e))); break;
      case "test-provider":
        setNotice("Probando conexión con " + (current.current.provider || "el proveedor") + "…");
        void invoke<{ ok: boolean; latency_ms?: number; message?: string }>("test_provider_connection", { profile: current.current, key: null })
          .then((res) => {
            if (res.ok) {
              setLastProviderError(null);
              if (typeof res.latency_ms === "number") setLastLatencyMs(res.latency_ms);
              setNotice(`Conexión OK (${res.latency_ms ?? 0} ms).`);
              void invoke("show_notice", { text: `Conectado (${res.latency_ms ?? 0} ms)`, kind: "success", key: "provider-test" }).catch(() => undefined);
            } else {
              setLastProviderError(res.message ?? "Sin conexión");
              setNotice(res.message ?? "Sin conexión.");
            }
          })
          .catch((err) => {
            const msg = String(err);
            setLastProviderError(msg);
            setNotice(msg);
          });
        break;
    }
  };
  const openSettings = () => {
    gearMotion.current?.cancel();
    if (confirmation || consentPrompt || anyVoiceActive || isRequesting) return;
    setVoiceIssue("");
    void invoke("dismiss_notice", { key: "voice-error" }).catch(() => undefined);
    void invoke("toggle_settings").catch(() => setInlineError("No se pudieron abrir los ajustes"));
  };
  return (
    <div className="command-host launcher-host">
      <AnimatePresence
        onExitComplete={() => {
          if (isTauri()) void invoke("hide_command_bar");
        }}
      >
        {open && (
          <m.section
            className={`command-card launcher${bubble ? " launcher-bubble" : ""}`}
            variants={variants.floatIn}
            initial="hidden"
            animate="visible"
            exit="exit"
            aria-label={guideVisible ? "Barra de AresDive · Puntero en destino" : "Barra de AresDive"}
            aria-description={notice || undefined}
            onContextMenu={event => {
              if ((event.target as Element).closest("input")) return;
              event.preventDefault();
              openSettings();
            }}
            onKeyDown={(e) => {
              if (e.key === "," && e.ctrlKey) {
                e.preventDefault();
                openSettings();
              }
              if (e.key === "Escape") {
                e.preventDefault();
                if (gearMotion.current) gearMotion.current.cancel();
                else if (confirmation) void respond(false);
                else if (voice.phase !== "idle") { voice.cancel(); setPartial(""); }
                else if (busy) void invoke("stop_task").catch(() => setInlineError("No se pudo detener"));
                else closeRef.current();
              }
            }}
          >
            {bubble && !(busy && liveActive) ? (
              <div
                className="bubble-content"
                data-state={uiState}
                data-session={listenSession.active ? listenSession.state : "off"}
                data-provider-state={providerStatus.state}
              >
                <button
                  className="bubble-open"
                  type="button"
                  aria-label="Mostrar barra de AresDive"
                  title={`Mostrar barra · ${uiLabels[uiState]} · ${providerStatus.label}`}
                  onClick={() => setBubble(false)}
                >
                  <AgentMark state={uiState}/>
                  <span className="bubble-status" aria-hidden="true" />
                </button>
                <button
                  className="bubble-close"
                  type="button"
                  aria-label={listenSession.active ? "Detener sesión" : "Cerrar AresDive"}
                  title={listenSession.active ? "Detener sesión de escucha" : "Salir de AresDive"}
                  onClick={() => {
                    if (listenSession.active) listenSession.stop("manual");
                    else void invoke("quit_app");
                  }}
                >
                  {listenSession.active ? <Square size={10}/> : <X size={12}/>}
                </button>
              </div>
            ) : <div
              className="launcher-row"
              data-ui-state={uiState}
              data-phase={listenSession.active ? listenSession.state : voice.phase}
              data-busy={busy || localPending}
              data-session={listenSession.active ? "on" : "off"}
              onMouseDown={(event) => {
                const target = event.target;
                if (
                  event.button === 0 &&
                  isTauri() &&
                  !(target instanceof Element && target.closest("button, input, textarea, select, [role='button']"))
                ) {
                  void getCurrentWindow().startDragging().catch(() => {
                    void invoke("show_notice", {
                      text: "No se pudo mover la barra",
                      kind: "warning",
                      key: "bar-position",
                    }).catch(() => undefined);
                  });
                }
              }}
            >
              <LuminousOrb
                mood={
                  confirmation
                    ? "confirming"
                    : paused
                      ? "paused"
                      : voice.phase === "recording" || listenSession.state === "capturing" || listenSession.state === "listening"
                      ? "listening"
                      : isTranscribing || isRequesting || localPending
                        ? "thinking"
                        : busy
                          ? "working"
                          : inlineError
                            ? "error"
                            : "idle"
                }
              />
              <span className="bar-grip" aria-hidden="true" />
              <div className="voice-copy">
                {voice.phase === "recording" || isTranscribing || isRequesting || listenSession.active || confirmation || speaking || busy || localPending ? (
                  <strong role="status" aria-live="polite" title={voice.phase === "recording" ? partial : undefined}>
                    {busy && liveActive && (liveMic ? "● En vivo · Micrófono · " : "● En vivo · ")}
                    {voice.phase === "recording"
                      ? "Escuchando…"
                      : isTranscribing
                        ? "Transcribiendo…"
                        : isRequesting
                          ? "Abriendo micrófono…"
                          : listenSession.state === "capturing"
                            ? "Capturando frase…"
                            : listenSession.state === "listening"
                              ? "Escuchando…"
                              : confirmation ? "Esperando confirmación" : speaking ? "Hablando…" : (activity || uiLabels[uiState])}
                  </strong>
                ) : (
                  <form
                    className="launcher-text-form"
                    onSubmit={(e) => {
                      e.preventDefault();
                      const value = typedText.trim();
                      if (!value || busy) return;
                      setTypedText("");
                      cmdHistory.current = pushHistory(cmdHistory.current, value);
                      historyIdx.current = null;
                      historyDraft.current = "";
                      setTranscript(value);
                      void submit(value);
                    }}
                  >
                    <input
                      ref={textInputRef}
                      type="text"
                      className="launcher-text-input"
                      aria-label="Escribir orden para AresDive"
                      placeholder={inlineError || "Controla tu ordenador"}
                      spellCheck={false}
                      autoComplete="off"
                      maxLength={4096}
                      value={typedText}
                      onChange={(e) => { setInlineError(""); setTypedText(e.target.value); }}
                      onKeyDown={(e) => {
                        if (e.key === "ArrowUp") {
                          e.preventDefault();
                          const next = navigateHistoryUp(cmdHistory.current, historyIdx.current, typedText, historyDraft.current);
                          historyIdx.current = next.index;
                          historyDraft.current = next.draft;
                          setTypedText(next.value);
                        } else if (e.key === "ArrowDown") {
                          e.preventDefault();
                          const next = navigateHistoryDown(cmdHistory.current, historyIdx.current, typedText, historyDraft.current);
                          historyIdx.current = next.index;
                          historyDraft.current = next.draft;
                          setTypedText(next.value);
                        } else if (e.key === "Escape" && typedText) {
                          e.stopPropagation();
                          historyIdx.current = null;
                          historyDraft.current = "";
                          setTypedText("");
                        }
                      }}
                    />
                    {typedText.trim().length > 0 && (
                      <Button
                        type="submit"
                        variant="ghost"
                        size="icon"
                        className="launcher-text-send"
                        aria-label="Enviar orden"
                        disabled={busy}
                      >
                        <Send size={13} />
                      </Button>
                    )}
                  </form>
                )}
              </div>
              <div
                ref={meter}
                className="voice-wave"
                data-active={isListeningWave}
                aria-hidden="true"
                hidden={!isListeningWave}
              >
                {Array.from({ length: VOICE_BANDS }).map((_, i) => (
                  <i key={i} />
                ))}
              </div>
              {busy && <Button type="button" variant="ghost" size="icon" aria-label="Detener tarea" title="Detener tarea" onClick={() => void invoke("stop_task").catch(e => setNotice(String(e)))}><Square /></Button>}
              <Button
                ref={micButton}
                type="button"
                variant={isListeningWave || listenSession.active ? "default" : "outline"}
                size="icon"
                className="voice-mic"
                data-session={listenSession.active ? "active" : "off"}
                aria-pressed={isListeningWave || listenSession.active}
                aria-label={
                  isSessionMode
                    ? listenSession.active
                      ? "Detener sesión de escucha"
                      : "Iniciar sesión de escucha continua"
                    : isTranscribing || isRequesting ? "Cancelar voz"
                    : voice.phase === "recording"
                      ? "Terminar y enviar grabación"
                      : voiceIssue ? "Hablar con AresDive · " + voiceIssue : "Hablar con AresDive"
                }
                disabled={
                  isSessionMode
                    ? isRequesting
                    : localPending || busy || !!confirmation || !!consentPrompt
                }
                onClick={() => toggleRef.current()}
              >
                {isTranscribing || isRequesting || localPending || (busy && !confirmation && !isListeningWave && !listenSession.active) ? (
                  <LoaderCircle className="ad-spin" />
                ) : voice.phase === "recording" || listenSession.active ? (
                  <Square />
                ) : (
                  <Mic />
                )}
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                ref={gearRef}
                className="launcher-settings"
                aria-label="Configuración"
                aria-keyshortcuts="Control+,"
                disabled={!!confirmation || !!consentPrompt || anyVoiceActive || isRequesting}
                onClick={openSettings}
              >
                <Settings />
                <span ref={gearCursor} className="gear-cursor" aria-hidden="true">
                  <svg viewBox="0 0 24 24" width="20" height="20">
                    <path d="M3 3L21 12L13 14L10 22Z" fill="var(--ad-cursor-color, var(--primary))" stroke="white" strokeWidth="1.8" strokeLinejoin="round" />
                  </svg>
                </span>
              </Button>
              <Button type="button" variant="ghost" size="icon" className="launcher-close" aria-label="Ocultar barra" onClick={() => closeRef.current()}><X /></Button>
            </div>}

          </m.section>
        )}
      </AnimatePresence>
    </div>
  );
}
