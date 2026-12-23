// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Cpu, Hand, Mic, ShieldCheck, Sparkles } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { LuminousOrb } from "../command-bar/LuminousOrb";
import { defaults, type Preferences } from "../../app/preferences";
import { clampOnboardingStep, ONBOARDING_STEPS, TOTAL_ONBOARDING_STEPS } from "./steps";
import "./onboarding.css";

interface OnboardingTourProps {
  initialPreferences?: Preferences;
  onFinish: (updated?: Preferences) => void;
}

export function OnboardingTour({ initialPreferences = defaults, onFinish }: OnboardingTourProps) {
  const [step, setStep] = useState(0);
  const [prefs, setPrefs] = useState<Preferences>(initialPreferences);
  const [saving, setSaving] = useState(false);

  async function saveAndClose(next: Preferences) {
    setSaving(true);
    try {
      if (isTauri()) {
        await invoke("save_preferences", { preferences: next });
      }
    } catch {
      // Keep UI responsive even if saving fails in preview mode.
    } finally {
      setSaving(false);
      onFinish(next);
    }
  }

  function complete() {
    void saveAndClose({ ...prefs, onboarding_completed: true });
  }

  function openSettingsTab(tab: string) {
    if (isTauri()) {
      void invoke("show_settings", { tab }).catch(() => undefined);
    }
  }

  const orbMood =
    step === 0
      ? "idle"
      : step === 1
        ? "thinking"
        : step === 2
          ? "listening"
          : step === 3
            ? "confirming"
            : step === 4
              ? "working"
              : "done";

  return (
    <div className="onboarding-overlay" role="dialog" aria-modal="true" aria-label="Tour inicial de AresDive">
      <div className="onboarding-shell">
        <div className="onboarding-top">
          <span className="onboarding-step-label">
            Paso {step + 1} de {TOTAL_ONBOARDING_STEPS}
          </span>
          <div className="onboarding-dots" aria-hidden="true">
            {ONBOARDING_STEPS.map((meta, idx) => (
              <span
                key={meta.id}
                className="onboarding-dot"
                data-active={idx === step ? "true" : "false"}
                data-done={idx < step ? "true" : "false"}
              />
            ))}
          </div>
          <button type="button" className="onboarding-skip" onClick={complete} disabled={saving}>
            Saltar
          </button>
        </div>

        <div className="onboarding-body">
          <div className="onboarding-hero">
            <LuminousOrb mood={orbMood} size={46} />
            {step === 0 && (
              <>
                <h1>Bienvenido a AresDive</h1>
                <p>
                  Tu asistente de voz para Windows. Un solo modo automático: ejecuta órdenes locales
                  al instante, usa UI Automation y solo mueve el ratón cuando hace falta.
                </p>
              </>
            )}
            {step === 1 && (
              <>
                <h1>Conecta tu proveedor de IA</h1>
                <p>
                  Elige OpenAI, Gemini, Anthropic, Ollama local o cualquier servidor compatible.
                  Tus claves se guardan en el Administrador de credenciales de Windows.
                </p>
              </>
            )}
            {step === 2 && (
              <>
                <h1>Voz y micrófono</h1>
                <p>
                  Puedes usar Whisper local (sin enviar audio a internet) o un proveedor en la nube.
                  Pulsa tu atajo global para hablar desde cualquier ventana.
                </p>
              </>
            )}
            {step === 3 && (
              <>
                <h1>Privacidad y capturas</h1>
                <p>
                  Tú decides si el modelo puede ver capturas de la ventana objetivo. Los campos de
                  contraseña nunca se capturan ni se escriben.
                </p>
              </>
            )}
            {step === 4 && (
              <>
                <h1>Gestos con la mano (opcional)</h1>
                <p>
                  Controla el puntero usando la cámara 100 % en tu equipo con MediaPipe local.
                  Está apagado por defecto y ningún fotograma se guarda ni se envía.
                </p>
              </>
            )}
            {step === 5 && (
              <>
                <h1>Todo listo para empezar</h1>
                <p>
                  AresDive ya está preparado. Puedes volver a ver este tour cuando quieras desde
                  Configuración → General.
                </p>
              </>
            )}
          </div>

          {step === 0 && (
            <div className="onboarding-pills">
              <span className="onboarding-pill">Órdenes locales al instante</span>
              <span className="onboarding-pill">Confirmación en acciones sensibles</span>
              <span className="onboarding-pill">Doble Esc detiene todo</span>
            </div>
          )}

          {step === 1 && (
            <div className="onboarding-card">
              <div className="onboarding-row">
                <div>
                  <strong><Cpu size={14} style={{ display: "inline", marginRight: 6 }} />Proveedor actual</strong>
                  <small>{prefs.provider ? `${prefs.provider}${prefs.model ? ` · ${prefs.model}` : ""}` : "Sin configurar todavía"}</small>
                </div>
                <Button variant="outline" size="sm" onClick={() => openSettingsTab("models")}>
                  Configurar
                </Button>
              </div>
              <small style={{ color: "rgba(255,255,255,0.52)" }}>
                Puedes terminar el tour y configurar tu clave más tarde desde Ajustes.
              </small>
            </div>
          )}

          {step === 2 && (
            <div className="onboarding-card">
              <div className="onboarding-row">
                <div>
                  <strong><Mic size={14} style={{ display: "inline", marginRight: 6 }} />Atajo para hablar</strong>
                  <small>Mantén o pulsa para dictar tu petición</small>
                </div>
                <span className="onboarding-kbd">Ctrl + Alt + Espacio</span>
              </div>
              <div className="onboarding-row">
                <div>
                  <strong>Motor de voz</strong>
                  <small>{prefs.voice_provider || "Whisper local o nube (configurable)"}</small>
                </div>
                <Button variant="outline" size="sm" onClick={() => openSettingsTab("voice")}>
                  Elegir voz
                </Button>
              </div>
            </div>
          )}

          {step === 3 && (
            <div className="onboarding-card">
              <div className="onboarding-row">
                <div>
                  <strong><ShieldCheck size={14} style={{ display: "inline", marginRight: 6 }} />Permitir capturas de ventana</strong>
                  <small>Opcional. Ayuda al agente a leer botones e interfaces visuales.</small>
                </div>
                <Switch
                  aria-label="Permitir capturas de ventana"
                  checked={prefs.send_screenshots}
                  onCheckedChange={(checked) => setPrefs((p) => ({ ...p, send_screenshots: checked }))}
                />
              </div>
              <small style={{ color: "rgba(255,255,255,0.52)" }}>
                Siempre respeta tus apps excluidas y nunca captura campos de contraseña.
              </small>
            </div>
          )}

          {step === 4 && (
            <div className="onboarding-card">
              <div className="onboarding-row">
                <div>
                  <strong><Hand size={14} style={{ display: "inline", marginRight: 6 }} />Control por gestos</strong>
                  <small>Palma 1 s activa · Pellizco = clic · Puño 0,5 s = detener todo.</small>
                </div>
                <Button variant="outline" size="sm" onClick={() => openSettingsTab("general")}>
                  Ajustes
                </Button>
              </div>
            </div>
          )}

          {step === 5 && (
            <div className="onboarding-grid-3">
              <div className="onboarding-mini">
                <strong>Hablar</strong>
                <span>Pulsa <span className="onboarding-kbd">Ctrl+Alt+Esp</span> o el icono de micrófono.</span>
              </div>
              <div className="onboarding-mini">
                <strong>Barra flotante</strong>
                <span>Escribe o dicta desde <span className="onboarding-kbd">Ctrl+Shift+Esp</span>.</span>
              </div>
              <div className="onboarding-mini">
                <strong>Parada total</strong>
                <span>Doble <span className="onboarding-kbd">Esc</span> o mover el ratón detiene al agente.</span>
              </div>
            </div>
          )}
        </div>

        <div className="onboarding-footer">
          <Button
            variant="ghost"
            onClick={() => setStep((s) => clampOnboardingStep(s - 1))}
            disabled={step === 0 || saving}
          >
            Atrás
          </Button>
          {step < TOTAL_ONBOARDING_STEPS - 1 ? (
            <Button onClick={() => setStep((s) => clampOnboardingStep(s + 1))}>
              Siguiente
            </Button>
          ) : (
            <Button onClick={complete} disabled={saving}>
              <Sparkles size={14} style={{ marginRight: 6 }} />
              Empezar a usar AresDive
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
