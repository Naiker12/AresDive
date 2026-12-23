// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import i18n from "./i18n";
export type ListenMode = "push" | "session" | "wake";
export type ExecutionMode = "dictate" | "actuar" | "live";
export type Preferences = {
  redact_faces: boolean;
  redact_text: boolean;
  send_screenshots: boolean;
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
  indexed_folders: string[];
  history_days: number;
  autostart: boolean;
  language: string;
  realtime: boolean;
  mode_key: string;
  confirm_key: string;
  tray_start: boolean;
  tray_left_click: "toggle-bar" | "open-panel";
  on_hide: "bubble" | "tray-only";
  bar_position: "top" | "bottom";
  accent_color: string;
  cursor_color: string;
  cursor_style: "arrow" | "dot" | "ring" | "crosshair";
  cursor_size: number;
  cursor_trail: "off" | "short" | "long";
  cursor_ripple: boolean;
  cursor_label: boolean;
  density: "compact" | "normal";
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
  fallback_provider: string;
  fallback_model: string;
  fallback_endpoint: string;
  fallback_mode: "off" | "ask" | "auto";
  listen_mode: ListenMode;
  session_silence_ms: number;
  session_idle_minutes: number;
  session_max_phrases_per_min: number;
  session_max_minutes: number;
  custom_instructions: string;
  onboarding_completed: boolean;
};
export const defaults: Preferences = {
  redact_faces: false,
  redact_text: false,
  send_screenshots: false,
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
  indexed_folders: [],
  history_days: 0,
  autostart: false,
  language: "es",
  realtime: false,
  mode_key: "Ctrl+Alt+KeyM",
  confirm_key: "Ctrl+Enter",
  tray_start: false,
  tray_left_click: "toggle-bar",
  on_hide: "bubble",
  bar_position: "top",
  accent_color: "#c8102e",
  cursor_color: "accent",
  cursor_style: "arrow",
  cursor_size: 22,
  cursor_trail: "short",
  cursor_ripple: true,
  cursor_label: true,
  density: "normal",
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
  execution_mode: "actuar",
  pointer_speed: 100,
  fallback_local: false,
  fallback_provider: "",
  fallback_model: "",
  fallback_endpoint: "",
  fallback_mode: "off",
  listen_mode: "push",
  session_silence_ms: 1200,
  session_idle_minutes: 2,
  session_max_phrases_per_min: 30,
  session_max_minutes: 60,
  custom_instructions: "",
  onboarding_completed: false,
};
export type Appearance = Pick<Preferences, "theme" | "transparency" | "opacity" | "accent_color" | "cursor_color" | "cursor_style" | "cursor_size" | "cursor_trail" | "cursor_ripple" | "cursor_label" | "density">;
export function appearanceOf(p: Preferences): Appearance {
  return { theme: p.theme, transparency: p.transparency, opacity: p.opacity, accent_color: p.accent_color, cursor_color: p.cursor_color, cursor_style: p.cursor_style, cursor_size: p.cursor_size, cursor_trail: p.cursor_trail, cursor_ripple: p.cursor_ripple, cursor_label: p.cursor_label, density: p.density };
}
export function applyAppearance(p: Appearance) {
  const root = document.documentElement;
  root.dataset.theme = p.theme;
  root.classList.toggle("dark", p.theme === "dark" || (p.theme === "system" && matchMedia("(prefers-color-scheme: dark)").matches));
  root.dataset.transparency = p.transparency ? "on" : "off";
  root.dataset.cursorStyle = p.cursor_style;
  root.dataset.cursorTrail = p.cursor_trail;
  root.dataset.cursorRipple = p.cursor_ripple ? "on" : "off";
  root.dataset.cursorLabel = p.cursor_label ? "on" : "off";
  root.dataset.density = p.density;
  root.style.setProperty("--ad-surface-opacity", String(p.opacity / 100));
  root.style.setProperty("--primary", p.accent_color);
  const channels = [1, 3, 5].map(index => parseInt(p.accent_color.slice(index, index + 2), 16) / 255).map(value => value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
  const luminance = 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
  root.style.setProperty("--primary-foreground", luminance > 0.179 ? "#000000" : "#ffffff");
  root.style.setProperty("--ring", p.accent_color);
  root.style.setProperty("--ad-cursor-color", p.cursor_color === "accent" ? p.accent_color : p.cursor_color);
  root.style.setProperty("--ad-cursor-size", `${p.cursor_size}px`);
}
export function applyPreferences(p: Preferences) {
  applyAppearance(appearanceOf(p));
  if (p.ui_language && i18n.language !== p.ui_language) void i18n.changeLanguage(p.ui_language);
}
export function usePreferences() {
  useEffect(() => {
    if (!isTauri()) { applyPreferences(defaults); return; }
    let active = true;
    const disposers: Array<() => void> = [];
    let appearanceEventReceived = false;
    void invoke<Preferences>("load_preferences").then(p => { if (active && !appearanceEventReceived) applyPreferences(p); }).catch(() => { if (active && !appearanceEventReceived) applyPreferences(defaults); });
    void listen<Preferences>("preferences:changed", e => { appearanceEventReceived = true; applyPreferences(e.payload); }).then(fn => { if (active) disposers.push(fn); else fn(); });
    void listen<Appearance>("appearance:changed", e => { appearanceEventReceived = true; applyAppearance(e.payload); }).then(fn => { if (active) disposers.push(fn); else fn(); });
    const media = matchMedia("(prefers-color-scheme: dark)");
    const changed = () => { if (document.documentElement.dataset.theme === "system") document.documentElement.classList.toggle("dark", media.matches); };
    media.addEventListener("change", changed);
    return () => { active = false; disposers.forEach(fn => fn()); media.removeEventListener("change", changed); };
  }, []);
}
export function useVisualEvents() {
  useEffect(() => {
    let active = true; let dispose: (() => void) | undefined;
    void listen<Appearance>("appearance:changed", e => applyAppearance(e.payload)).then(fn => { if (active) dispose = fn; else fn(); });
    return () => { active = false; dispose?.(); };
  }, []);
}
