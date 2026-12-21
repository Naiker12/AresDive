import { useModelCatalog } from "./model-picker";
import { LocalAgentsSection } from "@/components/local-agents-section";
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import "./i18n";
import { listen } from "@tauri-apps/api/event";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  Settings2,
  Cpu,
  ShieldCheck,
  Mic,
  Keyboard,
  X,
  Minimize2,
  Maximize2,
  SlidersHorizontal,
  Monitor,
  AudioLines,
  History,
  Lock,
  ChevronRight,
  Activity,
  Info,
  Play,
  Square,
  Check,
  Volume2,
  type LucideIcon,
} from "lucide-react";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "@/components/ui/tabs";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { Slider } from "@/components/ui/slider";
import { ToggleGroup } from "radix-ui";
import { Performance } from "./performance";
import { version } from "../package.json";
import { FieldGroup, FieldDescription } from "@/components/ui/field";
import { Separator } from "@/components/ui/separator";
import { appearanceOf, defaults, type Preferences } from "./preferences";
import { toast } from "sonner";
import {
  ProviderCredentials,
  profileKeyId,
  type PendingKeyAction,
} from "./provider-credentials";
import { VoiceSettings } from "./voice-settings";
import { ProviderPicker, ttsProviders } from "./provider-picker";
import { playCloudTts, stopCloudTts } from "./tts-player";
import icon from "@/assets/brand/aresdive-app-icon.svg";

function Section({
  title,
  icon: Icon,
  children,
}: {
  title: string;
  icon: LucideIcon;
  children: ReactNode;
}) {
  return (
    <section className="group-pane">
      <h2>
        <Icon aria-hidden />
        {title}
      </h2>
      <FieldGroup>{children}</FieldGroup>
    </section>
  );
}
function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="option-row">
      <span>{label}</span>
      {children}
    </div>
  );
}
function InputMeter({
  profile,
  report,
}: {
  profile: Preferences;
  report: (s: string) => void;
}) {
  const [testing, test] = useState(false);
  const [level, setLevel] = useState(0);
  useEffect(() => {
    if (!testing) return;
    let active = true,
      stream: MediaStream | undefined,
      ctx: AudioContext | undefined,
      frame = 0;
    const stop = () => test(false);
    const timeout = setTimeout(stop, 8000);
    window.addEventListener("blur", stop);
    async function open() {
      const input = await navigator.mediaDevices.getUserMedia({
        audio: {
          deviceId: profile.microphone
            ? { exact: profile.microphone }
            : undefined,
          noiseSuppression: profile.noise,
        },
      });
      if (!active) {
        input.getTracks().forEach((t) => t.stop());
        return;
      }
      stream = input;
      navigator.mediaDevices.dispatchEvent(new Event("devicechange"));
      ctx = new AudioContext();
      await ctx.resume();
      if (!active) return;
      const node = ctx.createAnalyser();
      node.fftSize = 512;
      ctx.createMediaStreamSource(input).connect(node);
      const data = new Float32Array(node.fftSize);
      function tick() {
        node.getFloatTimeDomainData(data);
        const rms = Math.sqrt(
          data.reduce((sum, x) => sum + x * x, 0) / data.length,
        );
        setLevel(Math.min(1, Math.max(0, 1 + Math.log10(rms) / 3)));
        frame = requestAnimationFrame(tick);
      }
      tick();
    }
    void open().catch(() => {
      if (active) {
        report(
          "No se pudo abrir el micrófono. Revisa los permisos y el dispositivo.",
        );
        stop();
      }
    });
    return () => {
      active = false;
      clearTimeout(timeout);
      window.removeEventListener("blur", stop);
      cancelAnimationFrame(frame);
      stream?.getTracks().forEach((t) => t.stop());
      void ctx?.close();
    };
  }, [testing, profile.microphone, profile.noise]);
  const pct = Math.round((testing ? level : 0) * 100);
  return (
    <Row label="Nivel de entrada:">
      <div className="voice-meter-row">
        <div
          className="voice-meter-track"
          role="meter"
          aria-label="Nivel de entrada"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={pct}
        >
          <div className="voice-meter-fill" style={{ width: `${pct}%` }} />
          {testing && <i className="voice-meter-thumb" style={{ left: `${pct}%` }} />}
        </div>
        <small className="meter-state">{testing ? "(Activo)" : "(En espera)"}</small>
        <Button variant="outline" size="sm" onClick={() => test(!testing)}>
          {testing ? "Detener" : "Probar"}
        </Button>
      </div>
    </Row>
  );
}
function ShortcutEditor({
  value,
  update,
  saved,
}: {
  saved: Preferences;
  value: string;
  update: (v: string) => void;
}) {
  const [capture, setCapture] = useState(false);
  useEffect(() => {
    if (!capture || !isTauri()) return;
    const sub = listen<number>("shortcut:existing", (e) => {
      update([saved.talk_key, saved.bar_key, saved.settings_key, saved.confirm_key, saved.mode_key, saved.clipboard_key, saved.pause_key, saved.capture_area_key][e.payload]);
      setCapture(false);
    });
    void invoke("edit_shortcut", { active: true });
    return () => {
      void invoke("edit_shortcut", { active: false });
      void sub.then((off) => off());
    };
  }, [capture, saved]);
  return (
    <div className="actions">
      <Keys keys={value} />
      <Button
        variant="outline"
        onBlur={() => setCapture(false)}
        onClick={() => setCapture(true)}
        onKeyDown={(e) => {
          if (!capture || e.key === "Tab") return;
          e.preventDefault();
          e.stopPropagation();
          if (e.key === "Escape") {
            setCapture(false);
            return;
          }
          if (
            !(e.ctrlKey || e.altKey) ||
            !/^(Key[A-Z]|Digit[0-9]|Space|Enter|F([1-9]|1[0-2]))$/.test(e.code)
          )
            return;
          update(
            [
              e.ctrlKey && "Ctrl",
              e.altKey && "Alt",
              e.shiftKey && "Shift",
              e.code,
            ]
              .filter(Boolean)
              .join("+"),
          );
          setCapture(false);
        }}
      >
        {capture ? "Pulsa las teclas…" : "Cambiar"}
      </Button>
    </div>
  );
}
function Keys({ keys }: { keys: string }) {
  return (
    <span className="key-set">
      {keys
        .replace("Space", "Espacio")
        .replace("Key", "")
        .replace("Digit", "")
        .split(/[ +]/)
        .map((k, i) => (
          <span key={i}>
            {i > 0 && (k === "Esc" ? " · " : " + ")}
            <kbd>{k}</kbd>
          </span>
        ))}
    </span>
  );
}
const modes = {
  dictate: [
    "Dictado",
    "Transcribe y escribe donde estaba el cursor (o copia) y ejecuta comandos locales rápidos, sin LLM ni coste.",
  ],
  "dry-run": ["Ensayo", "Prepara un plan sin controlar ventanas."],
  background: [
    "Segundo plano",
    "Usa UI Automation en la ventana elegida. Cada acción requiere aprobación.",
  ],
  drive: [
    "Teclado y ratón",
    "Drive controla la ventana en primer plano con tu aprobación en cada acción.",
  ],
};

export function Settings() {
  const { t, i18n } = useTranslation();
  const [pointer, setPointer] = useState(0);
  const [compactSettings, setCompactSettings] = useState(false);
  useEffect(() => {
    if (!isTauri()) return;
    const subscription = listen<number>("settings:pointer", (e) =>
      setPointer(e.payload),
    );
    return () => {
      void subscription.then((off) => off());
    };
  }, []);
  const [tab, setTab] = useState("models");
  useEffect(() => {
    let active = true;
    let dispose: (() => void) | undefined;
    if (isTauri())
      void listen<string>("settings:tab", (e) => setTab(e.payload)).then(
        (fn) => {
          if (active) dispose = fn;
          else fn();
        },
      );
    return () => {
      active = false;
      dispose?.();
    };
  }, []);
  const [saved, setSaved] = useState(defaults);
  const [draft, updateDraft] = useState(defaults);
  const [pendingKeys, setPendingKeys] = useState<Record<string, PendingKeyAction>>({});
  const [closeConfirm, setCloseConfirm] = useState(false);
  const queueKey = (id: string, action: PendingKeyAction | null) => {
    setMessage("");
    setPendingKeys((prev) => {
      const next = { ...prev };
      if (!action) delete next[id];
      else next[id] = action;
      return next;
    });
  };
  const models = useModelCatalog(draft);
  function setDraft(next: Parameters<typeof updateDraft>[0]) {
    setMessage("");
    updateDraft(next);
  }
  const [ready, setReady] = useState(!isTauri());
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [updateInfo, setUpdateInfo] = useState("");
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const runUpdateCheck = async () => {
    setCheckingUpdates(true);
    setUpdateInfo("");
    try {
      const res = await invoke<{ message: string }>("check_updates");
      setUpdateInfo(res.message);
    } catch (e) {
      setUpdateInfo(String(e));
    } finally {
      setCheckingUpdates(false);
    }
  };
  const openLink = (kind: "docs" | "feedback") => {
    void invoke("open_app_link", { kind }).catch((e) => setMessage(String(e)));
  };
  type PrivacySummary = {
    active_provider: string;
    active_endpoint: string;
    is_local: boolean;
    voice_provider: string;
    voice_is_local: boolean;
    categories: string[];
    consents: Array<{ provider: string; endpoint: string }>;
    counters: {
      tasks_sent: number;
      audio_clips_sent: number;
      controls_sent: number;
      last_provider: string;
      last_is_local: boolean;
    };
  };
  const [privacy, setPrivacy] = useState<PrivacySummary | null>(null);
  const refreshPrivacy = () => {
    if (!isTauri()) return;
    void invoke<PrivacySummary>("privacy_summary")
      .then(setPrivacy)
      .catch(() => setPrivacy(null));
  };
  useEffect(() => {
    if (tab === "privacy") refreshPrivacy();
  }, [tab, saved]);
  useEffect(() => {
    if (isTauri())
      void invoke<Preferences>("load_preferences")
        .then((p) => {
          setSaved(p);
          setDraft(p);
          setReady(true);
          if (p.shortcuts)
            void invoke<boolean>("shortcut_status").then((ok) => {
              if (!ok)
                setMessage(
                  "Atajos no disponibles. Revisa las combinaciones en Atajos.",
                );
            });
        })
        .catch((e) => setMessage(String(e)));
  }, []);
  const previewRevision = useRef(Date.now() * 1000);
  useEffect(() => {
    if (!ready || !isTauri()) return;
    void invoke("preview_appearance", { revision: ++previewRevision.current, appearance: appearanceOf(draft) }).catch(e => setMessage(String(e)));
  }, [ready, draft.theme, draft.transparency, draft.opacity, draft.accent_color, draft.cursor_color, draft.cursor_style, draft.cursor_size, draft.cursor_trail, draft.cursor_ripple, draft.cursor_label, draft.density]);
  useEffect(() => {
    let active = true; let dispose: (() => void) | undefined;
    if (isTauri()) void listen<Preferences>("settings:opened", ({ payload }) => { setSaved(payload); updateDraft(payload); setMessage(""); }).then(fn => { if (active) dispose = fn; else fn(); });
    return () => { active = false; dispose?.(); };
  }, []);
  const change = <K extends keyof Preferences>(key: K, value: Preferences[K]) =>
    setDraft((p) => ({ ...p, [key]: value }));

  const [voices, setVoices] = useState<[string, string][]>([]);
  const [outputs,setOutputs]=useState<[string,string][]>([]);
  const [speaking, setSpeaking] = useState(false);
  const [devices, setDevices] = useState<MediaDeviceInfo[]>([]);
  const [newExcluded, setNewExcluded] = useState("");
  const addExcludedApp = () => {
    const clean = newExcluded.trim();
    if (!clean) return;
    if (draft.excluded_apps.some((a) => a.toLowerCase() === clean.toLowerCase())) {
      setNewExcluded("");
      return;
    }
    change("excluded_apps", [...draft.excluded_apps, clean]);
    setNewExcluded("");
  };
  useEffect(() => {
    if (tab !== "voice" || !isTauri()) return;
    let active = true;
    const refresh = () =>
      void navigator.mediaDevices
        ?.enumerateDevices()
        .then((list) => {
          if (active)
            setDevices(
              list.filter(
                (d) =>
                  d.kind === "audioinput" &&
                  d.deviceId &&
                  d.deviceId !== "default",
              ),
            );
        })
        .catch(() => {
          if (active) setMessage("No se pudieron consultar los micrófonos");
        });
    refresh();
    navigator.mediaDevices?.addEventListener("devicechange", refresh);
    void invoke<[string,string][]>("audio_outputs").then(v=>{if(active)setOutputs(v)}).catch(e=>{if(active)setMessage(String(e))});
    void invoke<[string, string][]>("installed_voices")
      .then((v) => {
        if (active) setVoices(v);
      })
      .catch((e) => {
        if (active) setMessage(String(e));
      });
    return () => {
      active = false;
      navigator.mediaDevices?.removeEventListener("devicechange", refresh);
    };
  }, [tab]);
  async function preview() {
    if (speaking) {
      stopCloudTts();
      await invoke("stop_speech");
      return;
    }
    setSpeaking(true);
    try {
      const sample = "La salida de voz de AresDive está activa.";
      if (draft.tts_provider) {
        await playCloudTts(sample, draft.volume);
      } else {
        await invoke("speak", {
          text: sample,
          voice: draft.tts_voice,
          output: draft.tts_output,
          rate: draft.rate,
          volume: draft.volume,
        });
      }
    } catch (e) {
      setMessage(String(e));
    } finally {
      setSpeaking(false);
    }
  }
  const [installing, setInstalling] = useState("");
  const [installStatus, setInstallStatus] = useState("");
  const [ollamaProg, setOllamaProg] = useState<{
    stage: string;
    percent: number | null;
    bytes_done: number | null;
    bytes_total: number | null;
  } | null>(null);
  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    const off = listen<{
      id: string;
      stage: string;
      percent: number | null;
      bytes_done: number | null;
      bytes_total: number | null;
      state: string;
      message: string | null;
    }>("install:progress", ({ payload }) => {
      if (!active || !payload.id.startsWith("ollama:")) return;
      if (payload.state === "running") {
        setOllamaProg({
          stage: payload.stage,
          percent: payload.percent,
          bytes_done: payload.bytes_done,
          bytes_total: payload.bytes_total,
        });
      } else {
        setOllamaProg(null);
        setInstalling("");
        if (payload.state === "done") {
          setInstallStatus(payload.message ?? "Instalación completa.");
          toast.success(payload.message ?? "Modelo de Ollama instalado.");
        } else if (payload.state === "error") {
          setInstallStatus(payload.message ?? "Error al instalar.");
          toast.error(payload.message ?? "Error al instalar en Ollama.");
        } else if (payload.state === "cancelled") {
          setInstallStatus("Instalación cancelada.");
        }
      }
    });
    return () => {
      active = false;
      void off.then((fn) => fn());
    };
  }, []);
  async function installLocal() {
    if (
      installing ||
      draft.provider !== "Ollama" ||
      draft.endpoint.trim() ||
      !draft.model.trim()
    )
      return;
    const model = draft.model.trim();
    setInstalling(model);
    setInstallStatus("");
    try {
      await invoke("install_ollama", { model });
      setInstallStatus("Ollama instaló " + model + ".");
      models.refresh((v) => v + 1);
    } catch (error) {
      setInstallStatus(String(error));
    } finally {
      setInstalling("");
      setOllamaProg(null);
    }
  }
  const hasPendingKeys = Object.keys(pendingKeys).length > 0;
  const dirty = hasPendingKeys || JSON.stringify(draft) !== JSON.stringify(saved);
  async function save(): Promise<boolean> {
    setBusy(true);
    setMessage("");
    try {
      const queuedEntries = Object.values(pendingKeys);
      for (const action of queuedEntries) {
        if (action.kind === "save") {
          await invoke("save_provider_key", {
            profile: action.profile,
            key: action.key,
          });
        } else {
          await invoke("delete_provider_key", { profile: action.profile });
        }
      }
      const unavailable = await invoke<string[]>("save_preferences", { preferences: draft });
      setPendingKeys({});
      setSaved(draft);
      setCloseConfirm(false);
      const baseMsg =
        queuedEntries.length > 0
          ? "Cambios y claves guardados"
          : "Cambios guardados";
      if (Array.isArray(unavailable) && unavailable.length > 0) {
        const warnMsg = `${baseMsg}. Atajo ocupado en Windows: ${unavailable.join(", ")}.`;
        setMessage(warnMsg);
        toast.warning(warnMsg);
      } else {
        setMessage(baseMsg);
        toast.success(baseMsg);
      }
      models.refresh((v) => v + 1);
      return true;
    } catch (e) {
      const errMsg = String(e);
      setMessage(errMsg);
      toast.error(errMsg);
      return false;
    } finally {
      setBusy(false);
    }
  }
  function requestClose() {
    if (dirty) {
      setCloseConfirm(true);
      return;
    }
    void invoke("hide_settings");
  }
  return (
    <main className="settings-host" data-pointer-side={pointer < 0 ? "bottom" : "top"}>
      {pointer !== 0 && <i className={`pointer${pointer < 0 ? " pointer-bottom" : ""}`} style={{ left: Math.abs(pointer) }} />}
      <div className="settings-window">
        <header className="settings-heading" data-tauri-drag-region>
          <img src={icon} alt="" />
          <strong>
            AresDive <span>· {t("title_settings")}</span>
          </strong>
          <Button variant="ghost" size="icon" aria-label={compactSettings ? "Ampliar configuración" : "Reducir configuración"}
            title={compactSettings ? "Ampliar configuración" : "Reducir configuración"}
            onClick={() => { const next = !compactSettings; void invoke("resize_settings", { compact: next }).then(() => setCompactSettings(next)); }}>
            {compactSettings ? <Maximize2 /> : <Minimize2 />}
          </Button>
          <Button
            variant="ghost"
            size="icon"
            aria-label={t("close_settings")}
            onClick={requestClose}
          >
            <X />
          </Button>
        </header>
        {closeConfirm && (
          <div
            role="alert"
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 8,
              padding: "8px 14px",
              fontSize: 12,
              background: "color-mix(in srgb, var(--ad-warning, #f59e0b) 14%, transparent)",
              borderBottom: "1px solid var(--border)",
            }}
          >
            <span>Tienes cambios sin guardar.</span>
            <div className="flex gap-2">
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => setCloseConfirm(false)}
              >
                Seguir editando
              </Button>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => {
                  setDraft(saved);
                  setPendingKeys({});
                  setCloseConfirm(false);
                  void invoke("hide_settings");
                }}
              >
                Descartar
              </Button>
              <Button
                type="button"
                size="sm"
                disabled={busy}
                onClick={() => {
                  void save().then((ok) => {
                    if (ok) void invoke("hide_settings");
                  });
                }}
              >
                Guardar
              </Button>
            </div>
          </div>
        )}
        <Tabs value={tab} onValueChange={setTab}>
          <TabsList variant="line" className="settings-tabs">
            {[
              ["models", t("tab_models")],
              ["voice", t("tab_voice")],
              ["shortcuts", t("tab_shortcuts")],
              ["privacy", t("tab_privacy")],
              ["general", t("tab_general")],
              ["performance", t("tab_performance")],
            ].map(([value, label]) => (
              <TabsTrigger key={value} value={value}>
                {label}
              </TabsTrigger>
            ))}
          </TabsList>
          <div className="settings-body" key={tab}>
            <TabsContent value="models">
              <Section title="Modos de ejecución" icon={Settings2}>
                <ToggleGroup.Root
                  className="segments"
                  type="single"
                  aria-label="Modo de ejecución"
                  value={draft.execution_mode}
                  onValueChange={(v) => {
                    if (v)
                      change(
                        "execution_mode",
                        v as Preferences["execution_mode"],
                      );
                  }}
                >
                  {Object.entries(modes).map(([id, [name]]) => (
                    <ToggleGroup.Item key={id} value={id}>
                      {name}
                    </ToggleGroup.Item>
                  ))}
                </ToggleGroup.Root>
                <FieldDescription>
                  {modes[draft.execution_mode]?.[1]}
                </FieldDescription>
              </Section>
              <Section title="Modelos de IA" icon={Cpu}>
                <div className="pair">
                  <ProviderPicker
                    models={models}
                    value={draft}
                    onChange={(profile) =>
                      setDraft((p) => ({ ...p, ...profile }))
                    }
                  />
                </div>
                {draft.provider === "Ollama" && !draft.endpoint.trim() && (
                  <div style={{ display: "grid", gap: 6 }}>
                    <div className="option-row">
                      <small role="status">
                        {installing
                          ? `${ollamaProg?.stage || "Instalando " + installing + "…"}${ollamaProg?.percent != null ? ` · ${ollamaProg.percent} %` : ""}`
                          : installStatus ||
                            "Requiere Ollama en este equipo. Esta acción es inmediata."}
                      </small>
                      {installing ? (
                        <Button
                          variant="outline"
                          onClick={() =>
                            void invoke("cancel_install", {
                              id: `ollama:${installing}`,
                            })
                          }
                        >
                          Cancelar
                        </Button>
                      ) : (
                        <Button
                          variant="outline"
                          disabled={!draft.model.trim()}
                          onClick={() => void installLocal()}
                        >
                          Instalar modelo
                        </Button>
                      )}
                    </div>
                    {installing && ollamaProg && (
                      <progress
                        aria-label={`Progreso de Ollama ${installing}`}
                        max={100}
                        value={ollamaProg.percent ?? undefined}
                        style={{ width: "100%", height: 6 }}
                      />
                    )}
                  </div>
                )}
                <ProviderCredentials
                  catalog={models}
                  key={JSON.stringify([draft.provider, draft.endpoint])}
                  profile={draft}
                  pendingAction={pendingKeys[profileKeyId(draft)]}
                  onQueueKey={queueKey}
                />
                <LocalAgentsSection
                  onUseServer={(name, endpoint) => {
                    change("provider", name);
                    change("endpoint", endpoint);
                  }}
                />
              </Section>
              <Section title="Motor de voz" icon={AudioLines}>
                <Row label="Reconocimiento">
                  <Button variant="outline" onClick={() => setTab("voice")}>
                    <span className="truncate">
                      {!draft.voice_provider
                        ? "Sin configurar"
                        : draft.voice_model
                          ? `${draft.voice_provider} · ${draft.voice_model}`
                          : `${draft.voice_provider} · Falta elegir modelo`}
                    </span>
                    <ChevronRight />
                  </Button>
                </Row>
              </Section>
              <Section title="Atajos de teclado" icon={Keyboard}>
                <div className="pair">
                  <Row label="Grabar voz">
                    <Keys
                      keys={draft.shortcuts ? draft.talk_key : "Desactivado"}
                    />
                  </Row>
                  <Row label="Mostrar barra">
                    <Keys
                      keys={draft.shortcuts ? draft.bar_key : "Desactivado"}
                    />
                  </Row>
                </div>
              </Section>
              <Section title="Privacidad y comportamiento" icon={ShieldCheck}>
                <Row label="Captura a petición y confirmación por acción">
                  <Button variant="ghost" onClick={() => setTab("privacy")}>
                    Ver privacidad
                    <ChevronRight />
                  </Button>
                </Row>
              </Section>
            </TabsContent>
            <TabsContent value="voice">
              <Section title={t("sec_mic_input")} icon={Mic}>
                <Row label="Dispositivo de entrada">
                  <select
                    className="voice-control-full"
                    aria-label="Micrófono"
                    value={draft.microphone}
                    onChange={(e) => change("microphone", e.target.value)}
                  >
                    <option value="">Predeterminado de Windows</option>
                    {devices.map((d, i) => (
                      <option key={d.deviceId} value={d.deviceId}>
                        {d.label || "Micrófono " + (i + 1)}
                      </option>
                    ))}
                    {draft.microphone &&
                      !devices.some((d) => d.deviceId === draft.microphone) && (
                        <option value={draft.microphone}>
                          Micrófono no disponible
                        </option>
                      )}
                  </select>
                </Row>
                <InputMeter profile={draft} report={setMessage} />
                <Row label="Sensibilidad del micrófono">
                  <div className="voice-slider-row">
                    <Slider
                      aria-label="Sensibilidad del micrófono"
                      min={0}
                      max={100}
                      value={[draft.sensitivity]}
                      onValueChange={(v) => change("sensitivity", v[0])}
                    />
                    <span className="voice-slider-val">{draft.sensitivity}%</span>
                  </div>
                </Row>
                <Row label="Detección de voz (VAD)">
                  <Switch
                    disabled={draft.hold}
                    aria-label="Detección de voz (VAD)"
                    checked={draft.vad && !draft.hold}
                    onCheckedChange={(v) => change("vad", v)}
                  />
                </Row>
                <Row label="Cancelación de ruido por IA">
                  <Switch
                    aria-label="Cancelación de ruido"
                    checked={draft.noise}
                    onCheckedChange={(v) => change("noise", v)}
                  />
                </Row>
                <Row label="Micrófono solo al hablar (Push-to-Talk)">
                  <Switch
                    disabled={draft.listen_mode === "session"}
                    aria-label="Micrófono solo al hablar (Push-to-Talk)"
                    checked={draft.hold && draft.listen_mode !== "session"}
                    onCheckedChange={(v) => change("hold", v)}
                  />
                </Row>
                <Row label="Modo de escucha">
                  <ToggleGroup.Root
                    className="segments"
                    type="single"
                    aria-label="Modo de escucha"
                    value={draft.listen_mode}
                    onValueChange={(v) => {
                      if (v !== "push" && v !== "session") return;
                      setDraft((prev) => ({
                        ...prev,
                        listen_mode: v,
                        hold: v === "session" ? false : prev.hold,
                        realtime:
                          v === "session" && prev.voice_provider !== "Whisper local"
                            ? false
                            : prev.realtime,
                      }));
                    }}
                  >
                    <ToggleGroup.Item value="push">Pulsar para hablar</ToggleGroup.Item>
                    <ToggleGroup.Item value="session">Sesión continua</ToggleGroup.Item>
                  </ToggleGroup.Root>
                </Row>
                {draft.listen_mode === "session" && (
                  <>
                    <Row label={`Silencio para cerrar frase · ${draft.session_silence_ms} ms`}>
                      <div className="voice-slider-row">
                        <Slider
                          aria-label="Silencio para cerrar frase"
                          min={700}
                          max={2000}
                          step={50}
                          value={[draft.session_silence_ms]}
                          onValueChange={(v) => change("session_silence_ms", v[0])}
                        />
                        <span className="voice-slider-val">{draft.session_silence_ms} ms</span>
                      </div>
                    </Row>
                    <Row label={`Cierre por inactividad · ${draft.session_idle_minutes} min`}>
                      <div className="voice-slider-row">
                        <Slider
                          aria-label="Cierre por inactividad"
                          min={1}
                          max={15}
                          step={1}
                          value={[draft.session_idle_minutes]}
                          onValueChange={(v) => change("session_idle_minutes", v[0])}
                        />
                        <span className="voice-slider-val">{draft.session_idle_minutes} min</span>
                      </div>
                    </Row>
                    <Row label={`Límite por minuto · ${draft.session_max_phrases_per_min} frases`}>
                      <div className="voice-slider-row">
                        <Slider
                          aria-label="Límite de frases por minuto"
                          min={5}
                          max={60}
                          step={5}
                          value={[draft.session_max_phrases_per_min]}
                          onValueChange={(v) => change("session_max_phrases_per_min", v[0])}
                        />
                        <span className="voice-slider-val">{draft.session_max_phrases_per_min}</span>
                      </div>
                    </Row>
                    <Row label={`Duración máxima · ${draft.session_max_minutes} min`}>
                      <div className="voice-slider-row">
                        <Slider
                          aria-label="Duración máxima de sesión"
                          min={5}
                          max={120}
                          step={5}
                          value={[draft.session_max_minutes]}
                          onValueChange={(v) => change("session_max_minutes", v[0])}
                        />
                        <span className="voice-slider-val">{draft.session_max_minutes} min</span>
                      </div>
                    </Row>
                    <FieldDescription>
                      {draft.voice_provider === "Whisper local"
                        ? "Modo manos libres local: el silencio nunca sale del equipo. Las aprobaciones siempre son manuales (clic o Ctrl+Enter)."
                        : `Modo manos libres en la nube: solo se envían frases detectadas a ${draft.voice_provider || "tu proveedor de voz"}. Se recomienda Whisper local para sesiones largas.`}
                    </FieldDescription>
                  </>
                )}
              </Section>
              <Section title={t("sec_stt")} icon={AudioLines}>
                <Row label="Motor de transcripción">
                  <ToggleGroup.Root
                    className="segments voice-engine-segments"
                    type="single"
                    aria-label="Tipo de motor de transcripción"
                    value={draft.voice_provider === "Whisper local" ? "local" : "cloud"}
                    onValueChange={(v) => {
                      if (!v) return;
                      if (v === "local") {
                        setDraft((p) => ({
                          ...p,
                          voice_provider: "Whisper local",
                          voice_model: ["tiny", "base", "small", "medium"].includes(p.voice_model) ? p.voice_model : "base",
                          voice_endpoint: "",
                        }));
                      } else if (draft.voice_provider === "Whisper local") {
                        setDraft((p) => ({
                          ...p,
                          voice_provider: "",
                          voice_model: "",
                          voice_endpoint: "",
                        }));
                      }
                    }}
                  >
                    <ToggleGroup.Item value="local">Local (Whisper)</ToggleGroup.Item>
                    <ToggleGroup.Item value="cloud">Nube (API)</ToggleGroup.Item>
                  </ToggleGroup.Root>
                </Row>
                <Row label="Modelo / Idioma">
                  <div className="voice-dual-select">
                    {draft.voice_provider === "Whisper local" ? (
                      <select
                        aria-label="Modelo de Whisper"
                        value={["tiny", "base", "small", "medium"].includes(draft.voice_model) ? draft.voice_model : "base"}
                        onChange={(e) => change("voice_model", e.target.value)}
                      >
                        {["tiny", "base", "small", "medium"].map((m) => (
                          <option key={m} value={m}>Whisper {m} (Local)</option>
                        ))}
                      </select>
                    ) : (
                      <span
                        className="voice-model-pill truncate"
                        style={
                          draft.voice_provider && !draft.voice_model
                            ? { color: "var(--ad-warning, #f59e0b)" }
                            : undefined
                        }
                      >
                        {!draft.voice_provider
                          ? "Sin motor de nube"
                          : draft.voice_model
                            ? `${draft.voice_provider} · ${draft.voice_model}`
                            : `${draft.voice_provider} · Falta elegir modelo`}
                      </span>
                    )}
                    <select aria-label="Idioma de reconocimiento" value={draft.language} onChange={e=>change("language",e.target.value)}>
                      <option value="auto">Autodetectar</option>
                      <option value="es">Español</option>
                      <option value="en">Inglés</option>
                    </select>
                  </div>
                </Row>
                <Row label="Puntuación automática">
                  <Switch
                    aria-label="Puntuación automática"
                    checked={draft.auto_punctuation}
                    onCheckedChange={(v) => change("auto_punctuation", v)}
                  />
                </Row>
                <Row label="Transcripción en tiempo real">
                  <Switch
                    disabled={
                      draft.listen_mode === "session" &&
                      draft.voice_provider !== "Whisper local"
                    }
                    aria-label="Transcripción en tiempo real"
                    checked={
                      draft.realtime &&
                      !(
                        draft.listen_mode === "session" &&
                        draft.voice_provider !== "Whisper local"
                      )
                    }
                    onCheckedChange={(v) => change("realtime", v)}
                  />
                </Row>
                <details open={draft.voice_provider !== "Whisper local" && !draft.voice_model}>
                  <summary>
                    Configurar motor, API y claves
                    {draft.voice_provider ? ` · ${draft.voice_provider}` : ""}
                  </summary>
                  <div className="details-body">
                    <VoiceSettings
                      value={draft}
                      onChange={setDraft}
                      pendingAction={
                        pendingKeys[
                          profileKeyId({
                            provider: draft.voice_provider,
                            endpoint: draft.voice_endpoint,
                          })
                        ]
                      }
                      onQueueKey={queueKey}
                    />
                  </div>
                </details>
              </Section>
              <Section title={t("sec_tts")} icon={Volume2}>
                <Row label="Respuestas de voz habilitadas">
                  <Switch
                    aria-label="Respuestas de voz habilitadas"
                    checked={draft.spoken}
                    onCheckedChange={(v) => change("spoken", v)}
                  />
                </Row>
                <Row label="Motor de salida (TTS)">
                  <select
                    className="voice-control-full"
                    aria-label="Motor de salida TTS"
                    value={draft.tts_provider}
                    onChange={(e) => {
                      const next = e.target.value;
                      setDraft((prev) => ({
                        ...prev,
                        tts_provider: next,
                        tts_model: "",
                        tts_endpoint: "",
                        tts_voice: next === prev.tts_provider ? prev.tts_voice : "",
                      }));
                    }}
                  >
                    <option value="">Windows local (SAPI)</option>
                    {ttsProviders.map((p) => (
                      <option key={p} value={p}>
                        {p}
                      </option>
                    ))}
                  </select>
                </Row>
                {draft.tts_provider ? (
                  <>
                    <Row label="Modelo TTS">
                      <input
                        className="voice-control-full"
                        aria-label="Modelo TTS"
                        placeholder={
                          draft.tts_provider === "ElevenLabs"
                            ? "ej. eleven_flash_v2_5"
                            : "ej. gpt-4o-mini-tts / tts-1"
                        }
                        value={draft.tts_model}
                        onChange={(e) => change("tts_model", e.target.value)}
                      />
                    </Row>
                    <Row label="Voz / ID de voz">
                      <div className="actions voice-tts-row">
                        <input
                          aria-label="ID de voz TTS"
                          placeholder={
                            draft.tts_provider === "ElevenLabs"
                              ? "ID de voz de ElevenLabs"
                              : "ej. alloy"
                          }
                          value={draft.tts_voice}
                          onChange={(e) => change("tts_voice", e.target.value)}
                        />
                        <Button variant="outline" onClick={() => void preview()}>
                          {speaking ? <Square size={12} /> : <Play size={12} />}
                          {speaking ? "Detener" : "Probar voz"}
                        </Button>
                      </div>
                    </Row>
                    <FieldDescription>
                      Usa la misma clave API guardada para {draft.tts_provider}. El audio se reproduce en memoria sin guardarse en disco.
                    </FieldDescription>
                  </>
                ) : (
                  <>
                    <Row label="Dispositivo de salida">
                      <select className="voice-control-full" aria-label="Dispositivo de salida" value={draft.tts_output} onChange={e=>change("tts_output",e.target.value)}>
                        <option value="">Predeterminado de Windows</option>
                        {outputs.map(([id,name])=><option key={id} value={id}>{name}</option>)}
                        {draft.tts_output&&!outputs.some(([id])=>id===draft.tts_output)&&<option value={draft.tts_output}>Dispositivo no disponible</option>}
                      </select>
                    </Row>
                    <Row label="Voz del asistente">
                      <div className="actions voice-tts-row">
                        <select
                          aria-label="Voz del asistente"
                          value={draft.tts_voice}
                          onChange={(e) => change("tts_voice", e.target.value)}
                        >
                          <option value="">Predeterminada</option>
                          {voices.map(([id, name]) => (
                            <option key={id} value={id}>
                              {name}
                            </option>
                          ))}
                          {draft.tts_voice &&
                            !voices.some(([id]) => id === draft.tts_voice) && (
                              <option value={draft.tts_voice}>
                                Voz no disponible
                              </option>
                            )}
                        </select>
                        <Button variant="outline" onClick={() => void preview()}>
                          {speaking ? <Square size={12} /> : <Play size={12} />}
                          {speaking ? "Detener" : "Probar voz"}
                        </Button>
                      </div>
                    </Row>
                  </>
                )}
                <Row label="Velocidad de habla">
                  <div className="voice-slider-row">
                    <Slider
                      aria-label="Velocidad de habla"
                      min={-10}
                      max={10}
                      value={[draft.rate]}
                      onValueChange={(v) => change("rate", v[0])}
                    />
                    <span className="voice-slider-val">
                      {(1 + draft.rate * 0.05).toFixed(1)}x{draft.rate === 0 ? " (Normal)" : ""}
                    </span>
                  </div>
                </Row>
                <Row label="Volumen">
                  <div className="voice-slider-row">
                    <Slider
                      aria-label="Volumen"
                      min={0}
                      max={100}
                      value={[draft.volume]}
                      onValueChange={(v) => change("volume", v[0])}
                    />
                    <span className="voice-slider-val">{draft.volume}%</span>
                  </div>
                </Row>
              </Section>
              <Section title={t("sec_audio_sounds")} icon={AudioLines}>
                <Row label="Atenuar audio del sistema al escuchar (Ducking)">
                  <Switch
                    aria-label="Atenuar audio del sistema al escuchar"
                    checked={draft.ducking}
                    onCheckedChange={(v) => change("ducking", v)}
                  />
                </Row>
                <Row label="Sonido de activación al iniciar / detener">
                  <Switch
                    aria-label="Activar y detener el micrófono"
                    checked={draft.sounds}
                    onCheckedChange={(v) => change("sounds", v)}
                  />
                </Row>
                <Row label="Sonido de error / advertencia">
                  <Switch
                    aria-label="Avisar de errores"
                    checked={draft.alerts}
                    onCheckedChange={(v) => change("alerts", v)}
                  />
                </Row>
              </Section>
            </TabsContent>
            <TabsContent value="shortcuts">
              <p className="settings-intro">Personaliza las combinaciones para controlar AresDive.</p>
              <Section title="Atajos globales" icon={Keyboard}>
                <Row label="Habilitar atajos globales">
                  <Switch
                    aria-label="Atajos globales"
                    checked={draft.shortcuts}
                    onCheckedChange={(v) => change("shortcuts", v)}
                  />
                </Row>
                <Row label="Grabar voz">
                  <ShortcutEditor
                    saved={saved}
                    value={draft.talk_key}
                    update={(v) => change("talk_key", v)}
                  />
                </Row>
                <Row label="Mostrar u ocultar la barra">
                  <ShortcutEditor
                    saved={saved}
                    value={draft.bar_key}
                    update={(v) => change("bar_key", v)}
                  />
                </Row>
                <Row label="Abrir configuración">
                  <ShortcutEditor
                    saved={saved}
                    value={draft.settings_key}
                    update={(v) => change("settings_key", v)}
                  />
                </Row>
                <Row label="Pausar / Reanudar ejecución"><ShortcutEditor saved={saved} value={draft.pause_key} update={v=>change("pause_key",v)}/></Row>
                <Row label="Alternar modo temporal"><ShortcutEditor saved={saved} value={draft.mode_key} update={v=>change("mode_key",v)}/></Row>
                <Row label="Confirmar acción propuesta"><ShortcutEditor saved={saved} value={draft.confirm_key} update={v=>change("confirm_key",v)}/></Row>
                <Row label="Capturar área específica de pantalla"><ShortcutEditor saved={saved} value={draft.capture_area_key} update={v=>change("capture_area_key",v)}/></Row>
                <Row label="Analizar texto del portapapeles"><ShortcutEditor saved={saved} value={draft.clipboard_key} update={v=>change("clipboard_key",v)}/></Row>
                <Row label="Mantener pulsado para hablar">
                  <Switch
                    disabled={draft.listen_mode === "session"}
                    aria-label="Mantener pulsado"
                    checked={draft.hold && draft.listen_mode !== "session"}
                    onCheckedChange={(v) => change("hold", v)}
                  />
                </Row>
                <Row label="Sonido de confirmación al presionar atajo">
                  <Switch
                    aria-label="Sonido al presionar atajo"
                    checked={draft.shortcut_sound}
                    onCheckedChange={(v) => change("shortcut_sound", v)}
                  />
                </Row>
                <Row label="Bloquear atajos en pantalla completa">
                  <Switch
                    aria-label="Bloquear atajos en pantalla completa"
                    checked={draft.block_fullscreen_shortcuts}
                    onCheckedChange={(v) => change("block_fullscreen_shortcuts", v)}
                  />
                </Row>
                <FieldDescription>
                  Combina Ctrl o Alt con una letra, número, Espacio, Enter o
                  F1–F12. Puedes añadir Shift. Esc cancela el cambio.
                </FieldDescription>
                <Row label="Combinaciones de teclado">
                  <Button
                    variant="outline"
                    onClick={() =>
                      setDraft({
                        ...draft,
                        talk_key: defaults.talk_key,
                        bar_key: defaults.bar_key,
                        settings_key: defaults.settings_key,
                        confirm_key: defaults.confirm_key,
                        mode_key: defaults.mode_key,
                        clipboard_key: defaults.clipboard_key,
                        pause_key: defaults.pause_key,
                        capture_area_key: defaults.capture_area_key,
                        shortcut_sound: defaults.shortcut_sound,
                        block_fullscreen_shortcuts: defaults.block_fullscreen_shortcuts,
                        hold: false,
                        shortcuts: true,
                      })
                    }
                  >
                    Restaurar atajos
                  </Button>
                </Row>
                <Row label="Detener la tarea de inmediato">
                  <Keys keys="Esc Esc" />
                </Row>
              </Section>
              <Section title="Barra de voz" icon={Mic}>
                <Row label="Ocultar la barra o rechazar una acción">
                  <Keys keys="Esc" />
                </Row>
                <Row label="Mover el foco entre controles">
                  <Keys keys="Tab" />
                </Row>
                <Row label="Activar el botón seleccionado">
                  <Keys keys="Enter" />
                </Row>
              </Section>
              <Section title="Configuración" icon={Settings2}>
                <Row label="Cambiar de pestaña con el foco en la navegación">
                  <Keys keys="← →" />
                </Row>
                <Row label="Recorrer los proveedores disponibles">
                  <Keys keys="↑ ↓" />
                </Row>
                <FieldDescription>
                  La parada de emergencia con doble Esc permanece activa.
                </FieldDescription>
              </Section>
            </TabsContent>
            <TabsContent value="privacy">
              <p className="settings-intro">Consulta las opciones de captura, audio y datos locales.</p>
              <Section title="Qué sale de tu equipo" icon={ShieldCheck}>
                <Row label="Proveedor activo">
                  <span>
                    {privacy
                      ? privacy.active_provider
                        ? `${privacy.active_provider} (${privacy.is_local ? "local" : "remoto"})`
                        : "No seleccionado"
                      : "No disponible"}
                  </span>
                </Row>
                <Row label="Categorías configuradas">
                  <span>
                    {privacy && privacy.categories.length > 0
                      ? privacy.categories.join(" · ")
                      : "Ninguna"}
                  </span>
                </Row>
                <Row label="Envíos en esta sesión">
                  <span>
                    {privacy
                      ? `${privacy.counters.tasks_sent} tareas · ${privacy.counters.controls_sent} controles · ${privacy.counters.audio_clips_sent} audios`
                      : "—"}
                  </span>
                </Row>
                {privacy && privacy.consents.length > 0 ? (
                  privacy.consents.map((entry) => (
                    <Row
                      key={`${entry.provider}|${entry.endpoint}`}
                      label={`${entry.provider}${entry.endpoint ? ` · ${entry.endpoint}` : ""}`}
                    >
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => {
                          void invoke("revoke_provider_consent", {
                            provider: entry.provider,
                            endpoint: entry.endpoint,
                          })
                            .then(() => {
                              refreshPrivacy();
                              setMessage("Consentimiento revocado");
                            })
                            .catch((e) => setMessage(String(e)));
                        }}
                      >
                        Revocar
                      </Button>
                    </Row>
                  ))
                ) : (
                  <FieldDescription>
                    No hay consentimientos externos guardados. Se pedirá permiso antes del primer envío a un proveedor remoto.
                  </FieldDescription>
                )}
              </Section>
              <Section title="Captura de pantalla" icon={Monitor}>
                <Row label="Aplicaciones excluidas"><span>{draft.excluded_apps.length} activas</span></Row>
                <div className="excluded-manager">
                  <div className="actions">
                    <input
                      id="excluded-apps"
                      aria-label="Añadir ejecutable excluido"
                      placeholder="nombre.exe"
                      value={newExcluded}
                      onChange={(e) => setNewExcluded(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          e.preventDefault();
                          addExcludedApp();
                        }
                      }}
                    />
                    <Button variant="outline" onClick={addExcludedApp}>
                      Añadir
                    </Button>
                  </div>
                  {draft.excluded_apps.length > 0 && (
                    <div className="excluded-chips">
                      {draft.excluded_apps.map((appName) => (
                        <span key={appName} className="excluded-chip">
                          {appName}
                          <button
                            type="button"
                            aria-label={`Quitar ${appName}`}
                            onClick={() =>
                              change(
                                "excluded_apps",
                                draft.excluded_apps.filter((item) => item !== appName),
                              )
                            }
                          >
                            ×
                          </button>
                        </span>
                      ))}
                    </div>
                  )}
                </div>
                <FieldDescription>Se bloquean la captura y la observación de las aplicaciones de la lista (solo nombres .exe).</FieldDescription>
                <Row label="Indicador visual al capturar pantalla"><Switch aria-label="Indicador visual al capturar pantalla" checked={draft.capture_indicator} onCheckedChange={v=>change("capture_indicator",v)}/></Row>
                <Row label="Ocultar rostros detectados"><Switch aria-label="Ocultar rostros detectados" checked={draft.redact_faces} onCheckedChange={v=>change("redact_faces",v)}/></Row>
                <Row label="Ocultar texto detectado"><Switch aria-label="Ocultar texto detectado" checked={draft.redact_text} onCheckedChange={v=>change("redact_text",v)}/></Row>
                <Row label="Enviar capturas redactadas al modelo (experimental)"><Switch aria-label="Enviar capturas redactadas al modelo" checked={draft.send_screenshots} onCheckedChange={v=>change("send_screenshots",v)}/></Row>
                <FieldDescription>Opcional y apagado por defecto. Solo envía una imagen PNG (máx. 2 MB) en modo Segundo plano o Teclado y ratón a tu proveedor configurado, respetando exclusiones, bloqueo de contraseñas y la redacción local de rostros/texto. Si la captura falla, continúa solo con UI Automation.</FieldDescription>
                <Row label="Captura solo a petición (bajo demanda)">
                  <Switch aria-label="Captura solo a petición" checked disabled />
                </Row>
                <FieldDescription>
                  La vista previa permanece en el equipo. Los campos de
                  contraseña detectados bloquean la captura.
                </FieldDescription>
              </Section>
              <Section title={t("sec_audio_privacy")} icon={Mic}>
                <Row label="Micrófono solo al mantener pulsado"><Switch disabled={draft.listen_mode === "session"} aria-label="Micrófono solo al mantener pulsado" checked={draft.hold && draft.listen_mode !== "session"} onCheckedChange={v=>change("hold",v)}/></Row>
                <Row label="Respaldo local con Whisper si falla la nube">
                  <Switch
                    aria-label="Respaldo local con Whisper si falla la nube"
                    checked={draft.fallback_local}
                    onCheckedChange={(v) => change("fallback_local", v)}
                  />
                </Row>
                <Row label="Procesamiento de voz local (On-Device)">
                  <Switch
                    aria-label="Procesamiento de voz local"
                    checked={draft.voice_provider === "Whisper local"}
                    onCheckedChange={(v) =>
                      setDraft((p) => ({
                        ...p,
                        voice_provider: v ? "Whisper local" : "",
                        voice_model: v ? (["tiny", "base", "small", "medium"].includes(p.voice_model) ? p.voice_model : "base") : "",
                        voice_endpoint: "",
                      }))
                    }
                  />
                </Row>
                <Row label="No almacenar grabaciones de voz">
                  <Switch aria-label="No almacenar grabaciones" checked disabled />
                </Row>
                <FieldDescription>
                  El audio se procesa en memoria y se elimina al terminar. El motor de transcripción recibe el audio; el modelo de tareas recibe solo el texto.
                </FieldDescription>
              </Section>
              <Section title={t("sec_history_privacy")} icon={History}>
                <Row label="No permitir entrenamiento con mis datos (política local)">
                  <Switch aria-label="No permitir entrenamiento" checked disabled />
                </Row>
                <Row label="Guardar historial local">
                  <Switch
                    aria-label="Guardar historial"
                    checked={draft.history_enabled}
                    onCheckedChange={(v) => change("history_enabled", v)}
                  />
                </Row>
                <Row label="Borrar historial automáticamente"><select aria-label="Borrar historial automáticamente" value={draft.history_days} onChange={e=>change("history_days",Number(e.target.value))}><option value={0}>Nunca</option><option value={1}>Después de 1 día</option><option value={7}>Después de 7 días</option><option value={30}>Después de 30 días</option></select></Row>
                <FieldDescription>Las entradas caducadas se eliminan al iniciar, guardar ajustes o iniciar una tarea.</FieldDescription>
                <Row label="Hasta seis tareas recientes (cifrado con DPAPI)">
                  <Button
                    variant="outline"
                    onClick={() => {
                      void invoke<boolean>("clear_history")
                        .then((removed) =>
                          setMessage(
                            removed
                              ? "Historial eliminado"
                              : "No se pudo confirmar la eliminación",
                          ),
                        )
                        .catch((e) => setMessage(String(e)));
                    }}
                  >
                    Borrar historial
                  </Button>
                </Row>
                <Row label="Claves API">
                  <span>Administrador de credenciales de Windows</span>
                </Row>
              </Section>
              <Section title="Confirmaciones" icon={ShieldCheck}>
                <Row label="Acciones reales en la ventana seleccionada">
                  <span>Aprobación obligatoria</span>
                </Row>
                <FieldDescription>
                  Los modos de control pueden enviar al modelo los nombres de
                  los controles de la ventana.
                </FieldDescription>
              </Section>
            </TabsContent>
            <TabsContent value="general">
              <p className="settings-intro">Ajusta la apariencia y el comportamiento de la aplicación.</p>
              <Section title={t("sec_app_system")} icon={Settings2}>
                <Row label={t("ui_language")}>
                  <select
                    aria-label={t("ui_language")}
                    value={draft.ui_language}
                    onChange={(e) => {
                      const lang = e.target.value;
                      change("ui_language", lang);
                      void i18n.changeLanguage(lang);
                    }}
                  >
                    <option value="es">Español (España)</option>
                    <option value="en">English</option>
                  </select>
                </Row>
                <Row label="Tema de apariencia">
                  <ToggleGroup.Root
                    className="segments"
                    type="single"
                    aria-label="Tema"
                    value={draft.theme}
                    onValueChange={(v) => v && change("theme", v)}
                  >
                    <ToggleGroup.Item value="light">Claro</ToggleGroup.Item>
                    <ToggleGroup.Item value="dark">Oscuro</ToggleGroup.Item>
                    <ToggleGroup.Item value="system">
                      Usar sistema
                    </ToggleGroup.Item>
                  </ToggleGroup.Root>
                </Row>
                <Row label="Color de acento">
                  <select aria-label="Color de acento" value={["#c8102e", "#0f7bff", "#7c5cff", "#10a37f", "#f59e0b", "#8a94a6"].includes(draft.accent_color.toLowerCase()) ? draft.accent_color.toLowerCase() : "custom"} onChange={e => { if (e.target.value !== "custom") change("accent_color", e.target.value); }}>
                    <option value="#c8102e">Ares</option><option value="#0f7bff">Océano</option><option value="#7c5cff">Violeta</option><option value="#10a37f">Esmeralda</option><option value="#f59e0b">Ámbar</option><option value="#8a94a6">Grafito</option><option value="custom">Personalizado</option>
                  </select>
                  <input aria-label="Elegir color de acento" type="color" value={draft.accent_color} onChange={e => change("accent_color", e.target.value)} />
                </Row>
                <Row label="Densidad de la interfaz"><select aria-label="Densidad de la interfaz" value={draft.density} onChange={e => change("density", e.target.value as Preferences["density"])}><option value="normal">Normal</option><option value="compact">Compacta</option></select></Row>
                <Row label="Iniciar AresDive con Windows"><Switch aria-label="Iniciar con Windows" checked={draft.autostart} onCheckedChange={v=>change("autostart",v)}/></Row>
                <Row label="Iniciar en la bandeja del sistema">
                  <Switch
                    aria-label="Iniciar en la bandeja del sistema"
                    checked={draft.tray_start}
                    onCheckedChange={(v) => change("tray_start", v)}
                  />
                </Row>
                <Row label="Clic izquierdo en el icono de bandeja">
                  <select aria-label="Clic izquierdo en el icono de bandeja" value={draft.tray_left_click}
                    onChange={(e) => change("tray_left_click", e.target.value as Preferences["tray_left_click"])}>
                    <option value="toggle-bar">Mostrar u ocultar la barra</option>
                    <option value="open-panel">Abrir el panel</option>
                  </select>
                </Row>
                <Row label="Mantener la barra siempre al frente">
                  <Switch
                    aria-label="Siempre al frente"
                    checked={draft.always_on_top}
                    onCheckedChange={(v) => change("always_on_top", v)}
                  />
                </Row>
              </Section>
              <Section title="Apariencia de la barra" icon={SlidersHorizontal}>
                <Row label="Posición de la barra y la burbuja">
                  <select aria-label="Posición de la barra y la burbuja" value={draft.bar_position}
                    onChange={(e) => change("bar_position", e.target.value as Preferences["bar_position"])}>
                    <option value="top">Arriba</option>
                    <option value="bottom">Abajo</option>
                  </select>
                </Row>
                <Row label="Al ocultar la barra">
                  <select aria-label="Al ocultar la barra" value={draft.on_hide}
                    onChange={(e) => change("on_hide", e.target.value as Preferences["on_hide"])}>
                    <option value="bubble">Mostrar burbuja flotante</option>
                    <option value="tray-only">Dejar solo el icono de bandeja</option>
                  </select>
                </Row>
                <Row label="Ocultar al perder el foco en reposo">
                  <Switch
                    aria-label="Ocultar al perder el foco en reposo"
                    checked={draft.hide_blur}
                    onCheckedChange={(v) => change("hide_blur", v)}
                  />
                </Row>
                <Row label="Tamaño de la barra">
                  <ToggleGroup.Root
                    className="segments"
                    type="single"
                    value={String(draft.bar_width)}
                    onValueChange={(v) => v && change("bar_width", Number(v))}
                  >
                    <ToggleGroup.Item value="390">Compacto</ToggleGroup.Item>
                    <ToggleGroup.Item value="480">Normal</ToggleGroup.Item>
                    <ToggleGroup.Item value="560">Ampliado</ToggleGroup.Item>
                  </ToggleGroup.Root>
                </Row>
                <Row label="Forma del cursor del agente">
                  <select aria-label="Forma del cursor del agente" value={draft.cursor_style} onChange={e => change("cursor_style", e.target.value as Preferences["cursor_style"])}>
                    <option value="arrow">Flecha</option><option value="dot">Punto</option><option value="ring">Anillo</option><option value="crosshair">Mira</option>
                  </select>
                </Row>
                <Row label="Color del cursor del agente">
                  <select aria-label="Color del cursor del agente" value={draft.cursor_color === "accent" ? "accent" : "custom"} onChange={e => change("cursor_color", e.target.value === "accent" ? "accent" : draft.accent_color)}><option value="accent">Seguir acento</option><option value="custom">Personalizado</option></select>
                  <input aria-label="Elegir color del cursor" type="color" value={draft.cursor_color === "accent" ? draft.accent_color : draft.cursor_color} onChange={e => change("cursor_color", e.target.value)} />
                </Row>
                <Row label={`Tamaño del cursor · ${draft.cursor_size} px`}><input aria-label="Tamaño del cursor del agente" type="range" min={16} max={40} value={draft.cursor_size} onChange={e => change("cursor_size", Number(e.target.value))}/></Row>
                <Row label="Estela del cursor"><select aria-label="Estela del cursor" value={draft.cursor_trail} onChange={e => change("cursor_trail", e.target.value as Preferences["cursor_trail"])}><option value="off">Apagada</option><option value="short">Corta</option><option value="long">Larga</option></select></Row>
                <Row label="Ondas al hacer clic"><Switch aria-label="Ondas del cursor" checked={draft.cursor_ripple} onCheckedChange={v => change("cursor_ripple", v)} /></Row>
                <Row label="Mostrar etiqueta del control"><Switch aria-label="Mostrar etiqueta del cursor" checked={draft.cursor_label} onCheckedChange={v => change("cursor_label", v)} /></Row>
                <div className="cursor-preview" aria-label="Vista previa del cursor del agente" data-trail={draft.cursor_trail} data-ripple={draft.cursor_ripple ? "on" : "off"} data-label={draft.cursor_label ? "on" : "off"} style={{ "--preview-color": draft.cursor_color === "accent" ? draft.accent_color : draft.cursor_color } as CSSProperties}>
                  <div className="cursor-demo" aria-hidden="true"><span className="cursor-demo-trail"/><span className="cursor-demo-wave"/><span className="cursor-preview-mark" style={{ fontSize: draft.cursor_size }}>{({ arrow: "➤", dot: "●", ring: "◯", crosshair: "⊕" })[draft.cursor_style]}</span><span className="cursor-demo-label">Botón</span></div>
                  <span>Vista previa del cursor</span><button type="button" tabIndex={-1}>Botón</button>
                </div>
                <Row label={draft.pointer_speed === 0 ? "Velocidad del puntero (Drive) · Instantáneo" : `Velocidad del puntero (Drive) · ${draft.pointer_speed}%`}>
                  <Slider
                    aria-label="Velocidad del puntero en Drive"
                    min={0}
                    max={200}
                    step={10}
                    value={[draft.pointer_speed]}
                    onValueChange={(v) => change("pointer_speed", v[0])}
                  />
                </Row>
                <Row label="Barra translúcida">
                  <Switch
                    aria-label="Transparencia"
                    checked={draft.transparency}
                    onCheckedChange={(v) => change("transparency", v)}
                  />
                </Row>
                <Row label={"Opacidad · " + draft.opacity + "%"}>
                  <Slider
                    disabled={!draft.transparency}
                    aria-label="Opacidad"
                    min={70}
                    max={100}
                    value={[draft.opacity]}
                    onValueChange={(v) => change("opacity", v[0])}
                  />
                </Row>
              </Section>
              <Section title="Instrucciones personalizadas" icon={SlidersHorizontal}>
                <textarea
                  aria-label="Instrucciones personalizadas"
                  placeholder="Ej.: Responde siempre en frases cortas. Usa el Bloc de notas para borradores."
                  maxLength={2000}
                  rows={3}
                  value={draft.custom_instructions}
                  onChange={(e) => change("custom_instructions", e.target.value)}
                  style={{
                    width: "100%",
                    resize: "vertical",
                    borderRadius: 8,
                    border: "1px solid var(--border)",
                    background: "var(--card)",
                    color: "var(--foreground)",
                    padding: "8px 10px",
                    fontSize: 12.5,
                  }}
                />
                <div className="option-row">
                  <small>{draft.custom_instructions.length} / 2000</small>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={!draft.custom_instructions}
                    onClick={() => change("custom_instructions", "")}
                  >
                    Restablecer
                  </Button>
                </div>
                <FieldDescription>
                  Se envían al modelo de tareas como preferencias. No pueden anular las confirmaciones manuales ni las reglas de seguridad.
                </FieldDescription>
              </Section>
              <Section title="Notificaciones" icon={AudioLines}>
                <Row label="Mostrar notificaciones de Windows"><Switch aria-label="Mostrar notificaciones de Windows" checked={draft.notifications} onCheckedChange={v=>change("notifications",v)}/></Row>
                <Row label="Avisar al completar una tarea"><Switch aria-label="Avisar al completar una tarea" disabled={!draft.notifications} checked={draft.notify_completion} onCheckedChange={v=>change("notify_completion",v)}/></Row>
                <Row label="Efectos visuales y destellos al actuar"><Switch aria-label="Efectos visuales al actuar" checked={draft.visual_effects} onCheckedChange={v=>change("visual_effects",v)}/></Row>
                <FieldDescription>Windows puede silenciar o agrupar los avisos según sus ajustes.</FieldDescription>
              </Section>
              <Section title={t("sec_updates")} icon={Info}>
                <Row label="Versión actual">
                  <span>AresDive v{version} (Windows · 64-bit)</span>
                </Row>
                <Row label="Estado">
                  <span>{updateInfo || "Canal local"}</span>
                </Row>
                <div className="actions" style={{ justifyContent: "flex-end", flexWrap: "wrap" }}>
                  <Button
                    variant="outline"
                    disabled={checkingUpdates}
                    onClick={() => void runUpdateCheck()}
                  >
                    {checkingUpdates ? "Comprobando…" : t("check_updates")}
                  </Button>
                  <Button variant="outline" onClick={() => openLink("docs")}>
                    {t("documentation")}
                  </Button>
                  <Button variant="outline" onClick={() => openLink("feedback")}>
                    {t("feedback")}
                  </Button>
                </div>
                <FieldDescription>
                  Las preferencias se guardan en este equipo.
                </FieldDescription>
              </Section>
            </TabsContent>
            <TabsContent value="performance">
              <p className="settings-intro">Consulta las mediciones disponibles de este equipo.</p>
              <Section title={t("sec_perf_live")} icon={Activity}>
                <Performance
                  lowPowerMode={saved.low_power_mode}
                  providerName={saved.provider}
                  hwAcceleration={saved.hw_acceleration}
                />
              </Section>
              <Section title={t("sec_perf_resources")} icon={SlidersHorizontal}>
                <Row label="Aceleración por hardware (GPU / NPU)">
                  <Switch
                    aria-label="Aceleración por hardware"
                    checked={draft.hw_acceleration}
                    onCheckedChange={(v) => change("hw_acceleration", v)}
                  />
                </Row>
                <Row label={`Límite de uso de CPU · ${draft.cpu_limit}%`}>
                  <Slider
                    aria-label="Límite de uso de CPU"
                    min={10}
                    max={100}
                    step={10}
                    value={[draft.cpu_limit]}
                    onValueChange={(v) => change("cpu_limit", v[0])}
                  />
                </Row>
                <Row label="Prioridad de AresDive en Windows"><select aria-label="Prioridad del proceso" value={draft.process_priority} onChange={e=>change("process_priority",e.target.value)}><option value="low">Por debajo de lo normal</option><option value="normal">Normal</option><option value="above">Por encima de lo normal</option></select></Row>
                <Row label="Modo de bajo consumo (ahorro de batería)">
                  <Switch
                    aria-label="Modo de bajo consumo"
                    checked={draft.low_power_mode}
                    onCheckedChange={(v) => change("low_power_mode", v)}
                  />
                </Row>
                <Row label="Mostrar mini-gráfica en la bandeja del sistema">
                  <Switch
                    aria-label="Mostrar mini-gráfica en bandeja"
                    checked={draft.tray_monitor}
                    onCheckedChange={(v) => change("tray_monitor", v)}
                  />
                </Row>
                <FieldDescription>Se aplica al proceso de AresDive mediante Windows Job Object y EcoQoS. Los motores externos conservan su propia configuración.</FieldDescription>
              </Section>
              <Section title="Modelos configurados" icon={Cpu}>
                <Row label="Razonamiento y acción">
                  <span>
                    {saved.provider} · {saved.model}
                  </span>
                </Row>
                <Row label="Transcripción">
                  <span>
                    {saved.voice_provider} · {saved.voice_model}
                  </span>
                </Row>
              </Section>
            </TabsContent>
          </div>
        </Tabs>
        <Separator />
        <footer className="settings-footer">
          {tab === "shortcuts" ? (
            <Button
              variant="outline"
              onClick={() =>
                setDraft({
                  ...draft,
                  talk_key: defaults.talk_key,
                  bar_key: defaults.bar_key,
                  settings_key: defaults.settings_key,
                  confirm_key: defaults.confirm_key,
                  mode_key: defaults.mode_key,
                  clipboard_key: defaults.clipboard_key,
                  pause_key: defaults.pause_key,
                  capture_area_key: defaults.capture_area_key,
                  shortcut_sound: defaults.shortcut_sound,
                  block_fullscreen_shortcuts: defaults.block_fullscreen_shortcuts,
                  hold: false,
                  shortcuts: true,
                })
              }
            >
              {t("restore_defaults")}
            </Button>
          ) : tab === "voice" && !message && !dirty ? (
            <Check
              size={14}
              className={
                devices.length > 0 && outputs.length > 0 ? "voice-footer-ok" : undefined
              }
            />
          ) : (
            <Lock size={13} />
          )}
          <span role="status">
            {message ||
              (dirty
                ? t("dirty")
                : tab === "voice"
                  ? devices.length > 0 && outputs.length > 0
                    ? "Micrófono y altavoces conectados"
                    : devices.length > 0
                      ? "Solo micrófono detectado"
                      : outputs.length > 0
                        ? "Solo altavoces detectados"
                        : "Sin dispositivos de audio detectados"
                  : t("local_settings"))}
          </span>
          <Button
            variant="outline"
            onClick={() => {
              setDraft(saved);
              setPendingKeys({});
              setCloseConfirm(false);
              setMessage(t("discarded"));
            }}
          >
            {t("cancel")}
          </Button>
          <Button
            disabled={!dirty || !ready || busy}
            onClick={() => void save()}
          >
            {busy ? t("saving") : t("save")}
          </Button>
        </footer>
      </div>
    </main>
  );
}
