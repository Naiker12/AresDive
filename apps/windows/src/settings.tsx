import { useModelCatalog } from "./model-picker";
import { useEffect, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  Settings2,
  Cpu,
  ShieldCheck,
  Mic,
  Keyboard,
  X,
  SlidersHorizontal,
  Monitor,
  AudioLines,
  History,
  Lock,
  ChevronRight,
  Activity,
  Info,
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
import { defaults, type Preferences } from "./preferences";
import { ProviderCredentials } from "./provider-credentials";
import { VoiceSettings } from "./voice-settings";
import { ProviderPicker } from "./provider-picker";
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
  return (
    <Row label="Nivel de entrada">
      <div className="actions">
        <meter
          aria-label="Nivel de entrada"
          min={0}
          max={1}
          value={testing ? level : 0}
        />
        <Button variant="outline" onClick={() => test(!testing)}>
          {testing ? "Detener" : "Probar micrófono"}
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
      update([saved.talk_key, saved.bar_key, saved.settings_key,saved.confirm_key,saved.mode_key][e.payload]);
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
  const [pointer, setPointer] = useState(0);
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
  const models = useModelCatalog(draft);
  function setDraft(next: Parameters<typeof updateDraft>[0]) {
    setMessage("");
    updateDraft(next);
  }
  const [ready, setReady] = useState(!isTauri());
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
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
  const change = <K extends keyof Preferences>(key: K, value: Preferences[K]) =>
    setDraft((p) => ({ ...p, [key]: value }));

  const [voices, setVoices] = useState<[string, string][]>([]);
  const [outputs,setOutputs]=useState<[string,string][]>([]);
  const [speaking, setSpeaking] = useState(false);
  const [devices, setDevices] = useState<MediaDeviceInfo[]>([]);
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
      await invoke("stop_speech");
      return;
    }
    setSpeaking(true);
    try {
      await invoke("speak", {
        text: "La salida de voz de AresDive está activa.",
        voice: draft.tts_voice,
        output: draft.tts_output,
        rate: draft.rate,
        volume: draft.volume,
      });
    } catch (e) {
      setMessage(String(e));
    } finally {
      setSpeaking(false);
    }
  }
  const [installing, setInstalling] = useState("");
  const [installStatus, setInstallStatus] = useState("");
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
    }
  }
  const dirty = JSON.stringify(draft) !== JSON.stringify(saved);
  async function save() {
    setBusy(true);
    setMessage("");
    try {
      await invoke("save_preferences", { preferences: draft });
      if (!draft.history_enabled)
        localStorage.removeItem("aresdive.command-history");
      setSaved(draft);
      setMessage("Cambios guardados");
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <main className="settings-host">
      {pointer > 0 && <i className="pointer" style={{ left: pointer }} />}
      <div className="settings-window">
        <header className="settings-heading" data-tauri-drag-region>
          <img src={icon} alt="" />
          <strong>
            AresDive <span>· Configuración</span>
          </strong>
          <Button
            variant="ghost"
            size="icon"
            aria-label="Cerrar configuración"
            onClick={() => void invoke("hide_settings")}
          >
            <X />
          </Button>
        </header>
        <Tabs value={tab} onValueChange={setTab}>
          <TabsList variant="line" className="settings-tabs">
            {[
              ["models", "Modelos"],
              ["voice", "Voz y audio"],
              ["shortcuts", "Atajos"],
              ["privacy", "Privacidad"],
              ["general", "General"],
              ["performance", "Rendimiento"],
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
                  <div className="option-row">
                    <small role="status">
                      {installing
                        ? "Instalando " + installing + "…"
                        : installStatus ||
                          "Requiere Ollama en este equipo. La descarga puede ocupar varios GB."}
                    </small>
                    <Button
                      variant="outline"
                      disabled={!!installing || !draft.model.trim()}
                      onClick={() => void installLocal()}
                    >
                      Instalar modelo
                    </Button>
                  </div>
                )}
                <ProviderCredentials
                  catalog={models}
                  key={JSON.stringify([draft.provider, draft.endpoint])}
                  profile={draft}
                />
              </Section>
              <Section title="Motor de voz" icon={AudioLines}>
                <Row label="Reconocimiento">
                  <Button variant="outline" onClick={() => setTab("voice")}>
                    <span className="truncate">
                      {draft.voice_provider} · {draft.voice_model}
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
              <p className="settings-intro">Configura el micrófono, el reconocimiento y las respuestas de voz.</p>
              <Section title="Entrada (micrófono)" icon={Mic}>
                <Row label="Dispositivo de entrada">
                  <select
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
                <Row label={"Sensibilidad · " + draft.sensitivity + "%"}>
                  <Slider
                    aria-label="Sensibilidad"
                    min={0}
                    max={100}
                    value={[draft.sensitivity]}
                    onValueChange={(v) => change("sensitivity", v[0])}
                  />
                </Row>
                <div className="pair">
                  <Row label="Supresión de ruido">
                    <Switch
                      aria-label="Supresión de ruido"
                      checked={draft.noise}
                      onCheckedChange={(v) => change("noise", v)}
                    />
                  </Row>
                  <Row label="Enviar tras 1,2 s de silencio">
                    <Switch
                      disabled={draft.hold}
                      aria-label="Detección de silencio"
                      checked={draft.vad && !draft.hold}
                      onCheckedChange={(v) => change("vad", v)}
                    />
                  </Row>
                </div>
                <Row label="Mantener pulsado para hablar"><Switch aria-label="Mantener pulsado para hablar" checked={draft.hold} onCheckedChange={v=>change("hold",v)}/></Row>
                <Row label="Grabar y enviar">
                  <Keys
                    keys={draft.shortcuts ? draft.talk_key : "Desactivado"}
                  />
                </Row>
                <FieldDescription>
                  {draft.hold
                    ? "Mantén pulsado el atajo y suéltalo para enviar."
                    : "Pulsa una vez para hablar y otra para enviar."}{" "}
                  La grabación termina a los 20 segundos. Si activas la transcripción durante la escucha, un motor remoto recibe audio varias veces y puede consumir cuota.
                </FieldDescription>
              </Section>
              <Section title="Reconocimiento de voz" icon={AudioLines}>
                <Row label="Idioma de reconocimiento"><select aria-label="Idioma de reconocimiento" value={draft.language} onChange={e=>change("language",e.target.value)}><option value="auto">Detectar automáticamente</option><option value="es">Español</option><option value="en">Inglés</option></select></Row>
                <Row label="Transcripción durante la escucha"><Switch aria-label="Transcripción durante la escucha" checked={draft.realtime} onCheckedChange={v=>change("realtime",v)}/></Row>
                <details>
                  <summary>
                    {draft.voice_provider} ·{" "}
                    {draft.voice_model || "Seleccionar modelo"} · Configurar
                    reconocimiento
                  </summary>
                  <VoiceSettings value={draft} onChange={setDraft} />
                </details>
              </Section>
              <Section title="Salida de audio" icon={Monitor}>
                <Row label="Respuestas habladas">
                  <Switch
                    aria-label="Respuestas habladas"
                    checked={draft.spoken}
                    onCheckedChange={(v) => change("spoken", v)}
                  />
                </Row>
                <Row label="Dispositivo de salida"><select aria-label="Dispositivo de salida" value={draft.tts_output} onChange={e=>change("tts_output",e.target.value)}><option value="">Predeterminado de Windows</option>{outputs.map(([id,name])=><option key={id} value={id}>{name}</option>)}{draft.tts_output&&!outputs.some(([id])=>id===draft.tts_output)&&<option value={draft.tts_output}>Dispositivo no disponible</option>}</select></Row>
                <Row label="Voz de Windows">
                  <div className="actions">
                    <select
                      aria-label="Voz de Windows"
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
                      {speaking ? "Detener" : "Probar voz"}
                    </Button>
                  </div>
                </Row>
                <div className="pair">
                  <Row label={"Velocidad · " + draft.rate}>
                    <Slider
                      aria-label="Velocidad"
                      min={-10}
                      max={10}
                      value={[draft.rate]}
                      onValueChange={(v) => change("rate", v[0])}
                    />
                  </Row>
                  <Row label={"Volumen · " + draft.volume + "%"}>
                    <Slider
                      aria-label="Volumen"
                      min={0}
                      max={100}
                      value={[draft.volume]}
                      onValueChange={(v) => change("volume", v[0])}
                    />
                  </Row>
                </div>
              </Section>
              <Section title="Sonidos" icon={AudioLines}>
                <Row label="Activar y detener el micrófono">
                  <Switch
                    aria-label="Activar y detener el micrófono"
                    checked={draft.sounds}
                    onCheckedChange={(v) => change("sounds", v)}
                  />
                </Row>
                <Row label="Avisar de errores">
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
                <Row label="Alternar modo temporal"><ShortcutEditor saved={saved} value={draft.mode_key} update={v=>change("mode_key",v)}/></Row>
                <Row label="Confirmar acción propuesta"><ShortcutEditor saved={saved} value={draft.confirm_key} update={v=>change("confirm_key",v)}/></Row>
                <Row label="Mantener pulsado para hablar">
                  <Switch
                    aria-label="Mantener pulsado"
                    checked={draft.hold}
                    onCheckedChange={(v) => change("hold", v)}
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
              <Section title="Captura de pantalla" icon={Monitor}>
                <Row label="Aplicaciones excluidas"><span>{draft.excluded_apps.length} seleccionadas</span></Row>
                <label htmlFor="excluded-apps">Nombres de ejecutables separados por comas</label><input id="excluded-apps" value={draft.excluded_apps.join(", ")} onChange={e=>change("excluded_apps",e.target.value.split(",").map(v=>v.trimStart()))} onBlur={()=>change("excluded_apps",draft.excluded_apps.map(v=>v.trim()).filter(Boolean))}/><FieldDescription>Se bloquean la captura y la observación de las aplicaciones de la lista.</FieldDescription>
                <Row label="Ocultar rostros detectados"><Switch aria-label="Ocultar rostros detectados" checked={draft.redact_faces} onCheckedChange={v=>change("redact_faces",v)}/></Row>
                <Row label="Ocultar texto detectado"><Switch aria-label="Ocultar texto detectado" checked={draft.redact_text} onCheckedChange={v=>change("redact_text",v)}/></Row>
                <FieldDescription>Windows oculta las zonas detectadas en la vista previa local. La detección puede omitir contenido. Si el análisis no está disponible, se cancela la captura.</FieldDescription>
                <Row label="Captura manual">
                  <span>Solo a petición</span>
                </Row>
                <FieldDescription>
                  La vista previa permanece en el equipo. Los campos de
                  contraseña detectados bloquean la captura.
                </FieldDescription>
              </Section>
              <Section title="Audio y micrófono" icon={Mic}>
                <Row label="Micrófono solo al mantener pulsado"><Switch aria-label="Micrófono solo al mantener pulsado" checked={draft.hold} onCheckedChange={v=>change("hold",v)}/></Row>
                <Row label="Activación del micrófono">
                  <span>Botón o atajo</span>
                </Row>
                <Row label="Grabaciones">
                  <span>Solo en memoria</span>
                </Row>
                <FieldDescription>
                  El motor de transcripción recibe el audio. El modelo de tareas
                  recibe la petición transcrita.
                </FieldDescription>
              </Section>
              <Section title="Historial y datos locales" icon={History}>
                <Row label="Guardar historial local">
                  <Switch
                    aria-label="Guardar historial"
                    checked={draft.history_enabled}
                    onCheckedChange={(v) => change("history_enabled", v)}
                  />
                </Row>
                <Row label="Borrar historial automáticamente"><select aria-label="Borrar historial automáticamente" value={draft.history_days} onChange={e=>change("history_days",Number(e.target.value))}><option value={0}>Nunca</option><option value={1}>Después de 1 día</option><option value={7}>Después de 7 días</option><option value={30}>Después de 30 días</option></select></Row>
                <FieldDescription>Las entradas caducadas se eliminan al iniciar, guardar ajustes o iniciar una tarea.</FieldDescription>
                <Row label="Hasta seis tareas recientes en este equipo">
                  <Button
                    variant="outline"
                    onClick={() => {
                      localStorage.removeItem("aresdive.command-history");
                      setMessage("Historial eliminado");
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
              <Section title="Aplicación y sistema" icon={Settings2}>
                <Row label="Idioma de la interfaz">
                  <span>Español</span>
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
                <Row label="Iniciar AresDive con Windows"><Switch aria-label="Iniciar con Windows" checked={draft.autostart} onCheckedChange={v=>change("autostart",v)}/></Row>
                <Row label="Iniciar en la bandeja del sistema">
                  <Switch
                    aria-label="Iniciar en la bandeja del sistema"
                    checked={draft.tray_start}
                    onCheckedChange={(v) => change("tray_start", v)}
                  />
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
              <Section title="Notificaciones" icon={AudioLines}>
                <Row label="Mostrar notificaciones de Windows"><Switch aria-label="Mostrar notificaciones de Windows" checked={draft.notifications} onCheckedChange={v=>change("notifications",v)}/></Row>
                <Row label="Avisar al completar una tarea"><Switch aria-label="Avisar al completar una tarea" disabled={!draft.notifications} checked={draft.notify_completion} onCheckedChange={v=>change("notify_completion",v)}/></Row>
                <FieldDescription>Windows puede silenciar o agrupar los avisos según sus ajustes.</FieldDescription>
              </Section>
              <Section title="Acerca de AresDive" icon={Info}>
                <Row label="Aplicación de escritorio">
                  <span>Windows · v{version}</span>
                </Row>
                <Row label="Mostrar u ocultar la barra">
                  <Keys
                    keys={draft.shortcuts ? draft.bar_key : "Desactivado"}
                  />
                </Row>
                <FieldDescription>
                  Las preferencias se guardan en este equipo.
                </FieldDescription>
              </Section>
            </TabsContent>
            <TabsContent value="performance">
              <p className="settings-intro">Consulta las mediciones disponibles de este equipo.</p>
              <Section title="Rendimiento del sistema" icon={Activity}>
                <Performance />
              </Section>
              <Section title="Control de recursos" icon={SlidersHorizontal}>
                <Row label="Prioridad de AresDive en Windows"><select aria-label="Prioridad del proceso" value={draft.process_priority} onChange={e=>change("process_priority",e.target.value)}><option value="low">Por debajo de lo normal</option><option value="normal">Normal</option><option value="above">Por encima de lo normal</option></select></Row>
                <FieldDescription>Se aplica al proceso de AresDive. Los motores externos conservan su propia prioridad.</FieldDescription>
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
          <Lock size={13} />
          <span role="status">
            {message ||
              (dirty ? "Tienes cambios sin guardar" : "Ajustes locales")}
          </span>
          <Button
            variant="outline"
            onClick={() => {
              setDraft(saved);
              setMessage("Cambios descartados");
            }}
          >
            Cancelar
          </Button>
          <Button
            disabled={!dirty || !ready || busy}
            onClick={() => void save()}
          >
            {busy ? "Guardando…" : "Guardar cambios"}
          </Button>
        </footer>
      </div>
    </main>
  );
}
