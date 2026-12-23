// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct ActionRequest {
    pub id: String,
    pub token: Option<String>,
}

#[derive(Default)]
struct Inner {
    revision: u64,
    snapshot: Option<Value>,
    queue: VecDeque<(Instant, ActionRequest)>,
}

const REQUEST_TTL: Duration = Duration::from_secs(10);

fn fresh_requests(
    queue: &mut VecDeque<(Instant, ActionRequest)>,
    now: Instant,
) -> Vec<ActionRequest> {
    queue
        .drain(..)
        .filter_map(|(at, request)| {
            (now.saturating_duration_since(at) < REQUEST_TTL).then_some(request)
        })
        .collect()
}

pub fn clamp_actions_size(width: u32, height: u32) -> (u32, u32) {
    (width.clamp(320, 420), height.clamp(110, 380))
}

impl Inner {
    fn update(&mut self, revision: u64, snapshot: Value) -> bool {
        if revision <= self.revision {
            return false;
        }
        self.revision = revision;
        self.snapshot = Some(snapshot);
        true
    }
}

#[derive(Default)]
pub struct ActionsState(Mutex<Inner>);

fn valid_request(id: &str) -> bool {
    matches!(
        id,
        "close"
            | "cancel-confirm"
            | "approve-confirm"
            | "approve-task"
            | "cancel-consent"
            | "approve-consent"
            | "discard-clipboard"
            | "submit-clipboard"
            | "pause"
            | "stop"
            | "stop-speech"
            | "dismiss-setup"
            | "open-setup"
            | "open-models"
            | "switch-provider"
            | "test-provider"
    )
}

#[tauri::command]
pub fn actions_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, ActionsState>,
    revision: u64,
    snapshot: Value,
) -> Result<(), String> {
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    if !inner.update(revision, snapshot.clone()) {
        return Ok(());
    }
    for label in ["actions", "confirmation"] {
        if let Some(window) = app.get_webview_window(label) {
            window.emit("actions:snapshot", (revision, snapshot.clone())).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn should_hide_immediately(id: &str) -> bool {
    matches!(id, "close" | "discard-clipboard")
}

#[tauri::command]
pub fn actions_ready(
    app: tauri::AppHandle,
    state: tauri::State<'_, ActionsState>,
) -> Result<(u64, Option<Value>), String> {
    crate::settings::emit_appearance(&app);
    let inner = state.0.lock().map_err(|e| e.to_string())?;
    Ok((inner.revision, inner.snapshot.clone()))
}

#[tauri::command]
pub fn actions_request(
    app: tauri::AppHandle,
    state: tauri::State<'_, ActionsState>,
    id: String,
    token: Option<String>,
) -> Result<(), String> {
    if !valid_request(&id) || token.as_ref().is_some_and(|t| t.len() > 512) {
        return Err("Acción no permitida".into());
    }
    if should_hide_immediately(&id) {
        if let Some(window) = app.get_webview_window("actions") {
            window.hide().map_err(|e| e.to_string())?;
        }
    }
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    if inner.queue.len() >= 32 {
        return Err("Demasiadas acciones pendientes".into());
    }
    inner
        .queue
        .push_back((Instant::now(), ActionRequest { id, token }));
    drop(inner);
    app.get_webview_window("command-bar")
        .ok_or("Barra no disponible")?
        .emit("actions:request", ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn actions_take_requests(
    state: tauri::State<'_, ActionsState>,
) -> Result<Vec<ActionRequest>, String> {
    Ok(fresh_requests(
        &mut state.0.lock().map_err(|e| e.to_string())?.queue,
        Instant::now(),
    ))
}

#[tauri::command]
pub fn actions_resize(app: tauri::AppHandle, width: u32, height: u32) -> Result<(), String> {
    let window = app
        .get_webview_window("actions")
        .ok_or("Ventana de acciones no disponible")?;
    let (w, h) = clamp_actions_size(width, height);
    window
        .set_size(tauri::LogicalSize::new(w, h))
        .map_err(|e| e.to_string())?;
    crate::dock::position_auxiliary(&app, &window)
}

#[tauri::command]
pub fn actions_visibility(app: tauri::AppHandle, visible: bool, focus: bool) -> Result<(), String> {
    let window = app
        .get_webview_window("actions")
        .ok_or("Ventana de acciones no disponible")?;
    if !visible {
        return window.hide().map_err(|e| e.to_string());
    }
    if !app.state::<crate::notice::NoticeState>().has_exit_confirmation() {
        if let Some(notice) = app.get_webview_window("notice") {
            let _ = notice.hide();
        }
    }
    crate::dock::position_auxiliary(&app, &window)?;
    crate::settings::emit_appearance(&app);
    if focus {
        crate::visual_windows::set_visual_window_focus(&window, true)?;
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    } else {
        crate::visual_windows::show_without_activation(&window)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_snapshots_do_not_replace_current_state() {
        let mut inner = Inner::default();
        assert!(inner.update(2, serde_json::json!({"step": "current"})));
        assert!(!inner.update(1, serde_json::json!({"step": "old"})));
        assert!(!inner.update(2, serde_json::json!({"step": "duplicate"})));
        assert_eq!(inner.snapshot.unwrap()["step"], "current");
    }
    #[test]
    fn requests_expire_before_delivery() {
        let now = Instant::now();
        let mut queue = VecDeque::from([
            (
                now - REQUEST_TTL,
                ActionRequest {
                    id: "approve-confirm".into(),
                    token: Some("old".into()),
                },
            ),
            (
                now,
                ActionRequest {
                    id: "cancel-confirm".into(),
                    token: Some("current".into()),
                },
            ),
        ]);
        let result = fresh_requests(&mut queue, now);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].token.as_deref(), Some("current"));
        assert!(queue.is_empty());
    }

    #[test]
    fn requests_use_closed_allowlist() {
        assert!(valid_request("approve-confirm"));
        assert!(valid_request("approve-consent"));
        assert!(valid_request("switch-provider"));
        assert!(valid_request("test-provider"));
        assert!(!valid_request("run-command"));
        assert!(!valid_request("grant_provider_consent"));
    }

    #[test]
    fn actions_resize_clamps_dimensions() {
        assert_eq!(clamp_actions_size(100, 40), (320, 110));
        assert_eq!(clamp_actions_size(390, 240), (390, 240));
        assert_eq!(clamp_actions_size(900, 900), (420, 380));
    }

    #[test]
    fn close_and_discard_clipboard_hide_immediately() {
        assert!(should_hide_immediately("close"));
        assert!(should_hide_immediately("discard-clipboard"));
        assert!(!should_hide_immediately("submit-clipboard"));
        assert!(!should_hide_immediately("approve-confirm"));
    }
}
