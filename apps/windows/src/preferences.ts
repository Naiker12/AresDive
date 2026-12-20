import { useEffect } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import i18n from "./i18n";
export type ExecutionMode = "dictate" | "dry-run" | "background" | "drive";
export type Preferences = {
  redact_faces: boolean;
  redact_text: boolean;
  notifications: boolean;
  notify_completion: boolean;
  process_priority: string;
  cpu_limit: number;
  hw_acceleration: boolean;
  auto_punctuation: boolean;
  ui_language: string;
  pause_key: string;
  capture_area_key: string;
  low_power_mode: boolean;
  tray_monitor: boolean;
  visual_effects: boolean;
  capture_indicator: boolean;
  ducking: boolean;
  shortcut_sound: boolean;
  block_fullscreen_shortcuts: boolean;
  clipboard_key: string;
  excluded_apps: string[];
  history_days: number;
  autostart: boolean;
  language: string;
  realtime: boolean;
  mode_key: string;
  confirm_key: string;
  tray_start: boolean;
  hide_blur: boolean;
  bar_width: number;
  sounds: boolean;
  alerts: boolean;
  spoken: boolean;
  tts_provider: string;
  tts_model: string;
  tts_endpoint: string;
  tts_voice: string;
  tts_output: string;
  rate: number;
  volume: number;
  shortcuts: boolean;
  talk_key: string;
  bar_key: string;
  settings_key: string;
  hold: boolean;
  microphone: string;
  noise: boolean;
  sensitivity: number;
  vad: boolean;
  history_enabled: boolean;
  theme: string;
  transparency: boolean;
  opacity: number;
  always_on_top: boolean;
  provider: string;
  model: string;
  endpoint: string;
  region: string;
  project: string;
  api_version: string;
  voice_provider: string;
  voice_model: string;
  voice_endpoint: string;
  execution_mode: ExecutionMode;
  pointer_speed: number;
  fallback_local: boolean;
};
export const defaults: Preferences = {
  redact_faces: false,
  redact_text: false,
  notifications: false,
  notify_completion: true,
  process_priority: "normal",
  cpu_limit: 100,
  hw_acceleration: false,
  auto_punctuation: true,
  ui_language: "es",
  pause_key: "Ctrl+Alt+KeyP",
  capture_area_key: "Ctrl+Shift+KeyA",
  low_power_mode: false,
  tray_monitor: false,
  visual_effects: true,
  capture_indicator: true,
  ducking: false,
  shortcut_sound: false,
  block_fullscreen_shortcuts: false,
  clipboard_key: "Ctrl+Alt+KeyV",
  excluded_apps: [],
  history_days: 0,
  autostart: false,
  language: "es",
  realtime: false,
  mode_key: "Ctrl+Alt+KeyM",
  confirm_key: "Ctrl+Enter",
  tray_start: false,
  hide_blur: false,
  bar_width: 390,
  sounds: false,
  alerts: false,
  spoken: false,
  tts_provider: "",
  tts_model: "",
  tts_endpoint: "",
  tts_voice: "",
  tts_output: "",
  rate: 0,
  volume: 80,
  shortcuts: true,
  talk_key: "Ctrl+Alt+Space",
  bar_key: "Ctrl+Shift+Space",
  settings_key: "Ctrl+Alt+KeyS",
  hold: false,
  microphone: "",
  noise: true,
  sensitivity: 50,
  vad: false,
  history_enabled: true,
  theme: "dark",
  transparency: true,
  opacity: 94,
  always_on_top: true,
  provider: "",
  model: "",
  endpoint: "",
  region: "",
  project: "",
  api_version: "",
  voice_provider: "",
  voice_model: "",
  voice_endpoint: "",
  execution_mode: "dry-run",
  pointer_speed: 100,
  fallback_local: false,
};
export function applyPreferences(p: Preferences) {
  document.documentElement.dataset.theme = p.theme;
  document.documentElement.classList.toggle(
    "dark",
    p.theme === "dark" ||
      (p.theme === "system" &&
        matchMedia("(prefers-color-scheme: dark)").matches),
  );
  document.documentElement.dataset.transparency = p.transparency ? "on" : "off";
  document.documentElement.style.setProperty(
    "--ad-surface-opacity",
    String(p.opacity / 100),
  );
  if (p.ui_language && i18n.language !== p.ui_language) {
    void i18n.changeLanguage(p.ui_language);
  }
}
export function usePreferences() {
  useEffect(() => {
    if (!isTauri()) {
      applyPreferences(defaults);
      return;
    }
    let dispose: (() => void) | undefined;
    let active = true;
    void invoke<Preferences>("load_preferences")
      .then((p) => {
        if (active) applyPreferences(p);
      })
      .catch(() => applyPreferences(defaults));
    void listen<Preferences>("preferences:changed", (e) =>
      applyPreferences(e.payload),
    ).then((fn) => {
      if (active) dispose = fn;
      else fn();
    });
    return () => {
      active = false;
      dispose?.();
    };
  }, []);
}
