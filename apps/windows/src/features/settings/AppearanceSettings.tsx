// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { Settings2, SlidersHorizontal } from "lucide-react";
import { ToggleGroup } from "radix-ui";
import { Switch } from "@/components/ui/switch";
import { Slider } from "@/components/ui/slider";
import type { Preferences } from "@/app/preferences";
import { Section, Row } from "./controls";

type Props = {
  draft: Preferences;
  change: <K extends keyof Preferences>(key: K, value: Preferences[K]) => void;
};

export function AppearanceSettings({ draft, change }: Props) {
  const { t, i18n } = useTranslation();
  return <>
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
  </>;
}
