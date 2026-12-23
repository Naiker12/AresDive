// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, sync::Mutex};
use tauri::{Emitter, Manager};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub action: Option<String>,
    pub secondary_action: Option<String>,
    pub kind: String,
    pub key: Option<String>,
    pub duration_ms: u32,
}

#[derive(Default)]
struct NoticeQueue {
    current: Option<Notice>,
    pending: VecDeque<Notice>,
}

const MAX_PENDING: usize = 8;

impl NoticeQueue {
    fn push(&mut self, notice: Notice) -> Notice {
        // Only one transient command is relevant. Never cover an exit decision.
        let transient = |n: &Notice| matches!(n.key.as_deref(),
            Some("task" | "voice-error" | "session-state" | "live-voice" | "task-paused"));
        if transient(&notice) {
            self.pending.retain(|n| !transient(n));
            if self.current.as_ref().is_some_and(|n| transient(n) ||
                (n.action.is_none() && matches!(n.kind.as_str(), "success" | "info"))) {
                self.current = Some(notice.clone());
                return notice;
            }
        }
        if let Some(ref key) = notice.key {
            if self.current.as_ref().and_then(|n| n.key.as_deref()) == Some(key.as_str()) {
                self.current = Some(notice.clone());
                return notice;
            }
            if let Some(slot) = self
                .pending
                .iter_mut()
                .find(|n| n.key.as_deref() == Some(key.as_str()))
            {
                *slot = notice;
                return self.current.clone().unwrap();
            }
        }
        // Live captions replace an existing live caption immediately.
        if notice.kind == "live" && self.current.as_ref().is_some_and(|n| n.kind == "live") {
            self.current = Some(notice.clone());
            return notice;
        }
        // High-priority exit confirmation or error interrupts a passive live/info notice.
        let interrupt = notice.action.as_deref() == Some("confirm-exit")
            || (notice.kind == "error"
                && self
                    .current
                    .as_ref()
                    .is_some_and(|n| matches!(n.kind.as_str(), "live" | "info")));
        if self.current.is_none() || interrupt {
            if let Some(prev) = self.current.take() {
                if prev.kind != "live" && self.pending.len() < MAX_PENDING {
                    self.pending.push_front(prev);
                }
            }
            self.current = Some(notice.clone());
            notice
        } else {
            if self.pending.len() >= MAX_PENDING {
                self.pending.pop_front();
            }
            self.pending.push_back(notice);
            self.current.clone().unwrap()
        }
    }

    fn dismiss_current(&mut self) -> Option<Notice> {
        self.current = self.pending.pop_front();
        self.current.clone()
    }

    fn dismiss_key(&mut self, key: &str) -> (bool, Option<Notice>) {
        self.pending.retain(|n| n.key.as_deref() != Some(key));
        if self.current.as_ref().and_then(|n| n.key.as_deref()) == Some(key) {
            self.current = self.pending.pop_front();
            (true, self.current.clone())
        } else {
            (false, self.current.clone())
        }
    }
}

#[derive(Default)]
pub struct NoticeState(Mutex<NoticeQueue>);

impl NoticeState {
    pub fn has_exit_confirmation(&self) -> bool {
        self.0
            .lock()
            .ok()
            .and_then(|q| {
                q.current
                    .as_ref()
                    .map(|n| n.action.as_deref() == Some("confirm-exit"))
            })
            .unwrap_or(false)
    }
}

pub fn valid_action(action: &str) -> bool {
    matches!(
        action,
        "open-settings:voice"
            | "open-settings:models"
            | "retry-voice"
            | "resume-session"
            | "stop-session"
            | "switch-back-provider"
            | "confirm-exit"
    )
}

pub fn valid_kind(kind: &str) -> bool {
    matches!(kind, "info" | "success" | "warning" | "error" | "live")
}

pub fn default_duration_ms(kind: &str, has_action: bool) -> u32 {
    if kind == "live" {
        return 0;
    }
    if has_action {
        return 10_000;
    }
    match kind {
        "success" => 3_000,
        "info" => 4_000,
        "warning" => 6_000,
        "error" => 8_000,
        _ => 4_000,
    }
}

fn compact_text(raw: &str, limit: usize) -> String {
    let one_line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= limit { return one_line; }
    let prefix: String = one_line.chars().take(limit.saturating_sub(1)).collect();
    let text = prefix.rsplit_once(' ').map_or(prefix.as_str(), |(words, _)| words);
    format!("{}…", text.trim_end_matches([',', '.', ':']))
}

pub fn notice_width(notice: &Notice) -> u32 {
    let chars = notice.text.chars().count() as u32;
    let text_px = chars * 6 + 46;
    let primary_px = if notice.action.is_some() { 86 } else { 0 };
    let secondary_px = if notice.secondary_action.is_some() {
        92
    } else {
        0
    };
    (text_px + primary_px + secondary_px).clamp(160, 360)
}

fn present_notice(app: &tauri::AppHandle, notice: &Notice) -> Result<(), String> {
    if notice.action.as_deref() != Some("confirm-exit") {
        if let Some(actions) = app.get_webview_window("actions") {
            if actions.is_visible().unwrap_or(false) {
                return Ok(());
            }
        }
    }
    let window = app.get_webview_window("notice").ok_or("Aviso no disponible")?;
    let width = notice_width(notice);
    window.set_size(tauri::LogicalSize::new(width, 32)).map_err(|e| e.to_string())?;
    crate::dock::position_auxiliary(app, &window)?;
    crate::settings::emit_appearance(app);
    window
        .emit("notice:show", notice.clone())
        .map_err(|e| e.to_string())?;
    crate::visual_windows::show_without_activation(&window)
}

pub fn push_notice(app: &tauri::AppHandle, notice: Notice) -> Result<(), String> {
    let state = app.state::<NoticeState>();
    let active = state.0.lock().map_err(|e| e.to_string())?.push(notice);
    present_notice(app, &active)
}

#[tauri::command]
pub fn show_notice(
    app: tauri::AppHandle,
    state: tauri::State<'_, NoticeState>,
    text: String,
    action: Option<String>,
    secondary_action: Option<String>,
    kind: Option<String>,
    key: Option<String>,
) -> Result<(), String> {
    let action = action.filter(|s| !s.is_empty());
    let secondary_action = secondary_action.filter(|s| !s.is_empty());
    if let Some(ref a) = action {
        if !valid_action(a) {
            return Err("Acción de aviso inválida".into());
        }
    }
    if let Some(ref a) = secondary_action {
        if !valid_action(a) {
            return Err("Acción secundaria de aviso inválida".into());
        }
    }
    let kind = kind.unwrap_or_else(|| {
        if action.is_some() {
            "error".into()
        } else {
            "info".into()
        }
    });
    if !valid_kind(&kind) {
        return Err("Tipo de aviso inválido".into());
    }
    let text = compact_text(&text, if action.is_some() { 36 } else { 50 });
    let key = key.filter(|k| !k.is_empty()).map(|k| k.chars().take(48).collect::<String>());
    let duration_ms = if key.as_deref() == Some("voice-error") { 0 } else {
        default_duration_ms(&kind, action.is_some() || secondary_action.is_some())
    };
    let notice = Notice {
        text,
        action,
        secondary_action,
        kind,
        key,
        duration_ms,
    };
    let active = state.0.lock().map_err(|e| e.to_string())?.push(notice);
    present_notice(&app, &active)
}

#[tauri::command]
pub fn dismiss_notice(
    app: tauri::AppHandle,
    state: tauri::State<'_, NoticeState>,
    key: Option<String>,
) -> Result<(), String> {
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    let (changed, next) = match key.as_deref().filter(|k| !k.is_empty()) {
        Some(k) => guard.dismiss_key(k),
        None => (guard.current.is_some(), guard.dismiss_current()),
    };
    drop(guard);
    if !changed {
        return Ok(());
    }
    if let Some(next_notice) = next {
        present_notice(&app, &next_notice)
    } else {
        if let Some(window) = app.get_webview_window("notice") {
            let _ = window.emit("notice:clear", ());
            window.hide().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

#[tauri::command]
pub fn notice_ready(state: tauri::State<'_, NoticeState>) -> Result<Option<Notice>, String> {
    Ok(state.0.lock().map_err(|e| e.to_string())?.current.clone())
}

#[tauri::command]
pub fn notice_action(
    app: tauri::AppHandle,
    state: tauri::State<'_, NoticeState>,
    id: String,
    expected: Notice,
) -> Result<(), String> {
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    // A stale timer or click cannot dismiss a newer verdict.
    if guard.current.as_ref() != Some(&expected) { return Ok(()); }
    if id != "close" {
        let allowed = guard.current.as_ref().is_some_and(|n| {
            (n.action.as_deref() == Some(id.as_str())
                || n.secondary_action.as_deref() == Some(id.as_str()))
                && valid_action(&id)
        });
        if !allowed {
            return Err("Acción de aviso inválida".into());
        }
    }
    let next = guard.dismiss_current();
    drop(guard);

    if id == "confirm-exit" {
        if let Some(window) = app.get_webview_window("notice") {
            let _ = window.hide();
        }
        crate::force_exit_app(&app);
        return Ok(());
    }

    if let Some(next_notice) = next {
        let _ = present_notice(&app, &next_notice);
    } else if let Some(window) = app.get_webview_window("notice") {
        let _ = window.emit("notice:clear", ());
        window.hide().map_err(|e| e.to_string())?;
    }

    match id.as_str() {
        "close" => Ok(()),
        "open-settings:voice" => crate::settings::show_settings(app, Some("voice".into())),
        "open-settings:models" => crate::settings::show_settings(app, Some("models".into())),
        "retry-voice" => {
            crate::show_command_bar(app.clone())?;
            app.get_webview_window("command-bar")
                .ok_or("Barra no disponible")?
                .emit("voice:toggle", ())
                .map_err(|e| e.to_string())
        }
        "resume-session" => {
            crate::show_command_bar(app.clone())?;
            app.get_webview_window("command-bar")
                .ok_or("Barra no disponible")?
                .emit("voice:session", "start")
                .map_err(|e| e.to_string())
        }
        "stop-session" => {
            if let Some(bar) = app.get_webview_window("command-bar") {
                bar.emit("voice:session", "stop")
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        "switch-back-provider" => {
            if let Some(bar) = app.get_webview_window("command-bar") {
                bar.emit("provider:switch-back", ())
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        _ => Err("Acción de aviso inválida".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(text: &str, kind: &str, key: Option<&str>, action: Option<&str>) -> Notice {
        Notice {
            text: text.into(),
            action: action.map(String::from),
            secondary_action: None,
            kind: kind.into(),
            key: key.map(String::from),
            duration_ms: default_duration_ms(kind, action.is_some()),
        }
    }

    #[test]
    fn actions_are_an_explicit_allowlist() {
        assert!(valid_action("open-settings:voice"));
        assert!(valid_action("open-settings:models"));
        assert!(valid_action("retry-voice"));
        assert!(valid_action("resume-session"));
        assert!(valid_action("stop-session"));
        assert!(valid_action("switch-back-provider"));
        assert!(valid_action("confirm-exit"));
        assert!(!valid_action("quit"));
        assert!(!valid_action("open-settings:privacy"));
    }

    #[test]
    fn queue_replaces_by_key_and_advances_on_dismiss() {
        let mut q = NoticeQueue::default();
        let first = q.push(sample("Uno", "info", Some("k1"), None));
        assert_eq!(first.text, "Uno");
        let replaced = q.push(sample("Uno actualizado", "info", Some("k1"), None));
        assert_eq!(replaced.text, "Uno actualizado");
        let still_first = q.push(sample("Dos", "success", Some("k2"), None));
        assert_eq!(still_first.text, "Uno actualizado");
        let next = q.dismiss_current().unwrap();
        assert_eq!(next.text, "Dos");
        assert!(q.dismiss_current().is_none());
    }

    #[test]
    fn verdict_replaces_loading_without_replaying_it() {
        let mut q = NoticeQueue::default();
        q.push(sample("Buscando", "live", Some("task"), None));
        assert_eq!(q.push(sample("Listo", "success", Some("task"), None)).text, "Listo");
        assert!(q.dismiss_current().is_none());
    }

    #[test]
    fn voice_error_is_immediate_and_retry_does_not_resurface_old_tasks() {
        let mut q = NoticeQueue::default();
        q.push(sample("Listo", "success", Some("task"), None));
        let err = q.push(sample("Sin audio", "error", Some("voice-error"), Some("retry-voice")));
        assert_eq!(err.action.as_deref(), Some("retry-voice"));
        assert!(q.dismiss_current().is_none());
        assert_eq!(compact_text("  No hay   sonido disponible", 17), "No hay sonido…");
        assert_eq!(compact_text("áéíóú", 4), "áéí…");
    }

    #[test]
    fn durations_and_widths_respect_bounds() {
        assert_eq!(default_duration_ms("success", false), 3_000);
        assert_eq!(default_duration_ms("info", false), 4_000);
        assert_eq!(default_duration_ms("error", false), 8_000);
        assert_eq!(default_duration_ms("error", true), 10_000);
        assert_eq!(default_duration_ms("live", false), 0);

        let short = sample("Ok", "success", None, None);
        assert_eq!(notice_width(&short), 160);
        let long = sample(
            "Error de micrófono muy largo que requiere dos botones",
            "error",
            None,
            Some("retry-voice"),
        );
        assert_eq!(notice_width(&long), 360);
    }
}
