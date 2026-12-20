use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::VecDeque, sync::Mutex};
use tauri::{Emitter, Manager};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct ActionRequest { pub id: String, pub token: Option<String> }
#[derive(Default)]
struct Inner { revision: u64, snapshot: Option<Value>, queue: VecDeque<ActionRequest> }
impl Inner {
    fn update(&mut self, revision: u64, snapshot: Value) -> bool {
        if revision <= self.revision { return false; }
        self.revision = revision;
        self.snapshot = Some(snapshot);
        true
    }
}
#[derive(Default)]
pub struct ActionsState(Mutex<Inner>);

fn valid_request(id: &str) -> bool {
    matches!(id, "close" | "cancel-confirm" | "approve-confirm" | "approve-task" | "cancel-consent" | "approve-consent" | "discard-clipboard" | "submit-clipboard" | "pause" | "stop" | "stop-speech" | "cycle-mode" | "dismiss-setup" | "open-setup")
}

#[tauri::command]
pub fn actions_update(app: tauri::AppHandle, state: tauri::State<'_, ActionsState>, revision: u64, snapshot: Value) -> Result<(), String> {
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    if !inner.update(revision, snapshot.clone()) { return Ok(()); }
    if let Some(window) = app.get_webview_window("actions") { window.emit("actions:snapshot", (revision, snapshot)).map_err(|e| e.to_string())?; }
    Ok(())
}

#[tauri::command]
pub fn actions_ready(state: tauri::State<'_, ActionsState>) -> Result<(u64, Option<Value>), String> {
    let inner = state.0.lock().map_err(|e| e.to_string())?;
    Ok((inner.revision, inner.snapshot.clone()))
}

#[tauri::command]
pub fn actions_request(app: tauri::AppHandle, state: tauri::State<'_, ActionsState>, id: String, token: Option<String>) -> Result<(), String> {
    if !valid_request(&id) || token.as_ref().is_some_and(|t| t.len() > 512) { return Err("Acción no permitida".into()); }
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    if inner.queue.len() >= 32 { return Err("Demasiadas acciones pendientes".into()); }
    inner.queue.push_back(ActionRequest { id, token });
    drop(inner);
    app.get_webview_window("command-bar").ok_or("Barra no disponible")?.emit("actions:request", ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn actions_take_requests(state: tauri::State<'_, ActionsState>) -> Result<Vec<ActionRequest>, String> {
    Ok(state.0.lock().map_err(|e| e.to_string())?.queue.drain(..).collect())
}

#[tauri::command]
pub fn actions_visibility(app: tauri::AppHandle, visible: bool, focus: bool) -> Result<(), String> {
    let window = app.get_webview_window("actions").ok_or("Ventana de acciones no disponible")?;
    if !visible { return window.hide().map_err(|e| e.to_string()); }
    if let Some(bar) = app.get_webview_window("command-bar") {
        if let (Ok(p), Ok(s), Ok(size), Ok(Some(monitor))) = (bar.outer_position(), bar.outer_size(), window.outer_size(), bar.current_monitor()) {
            let work = monitor.work_area(); let left = i64::from(work.position.x); let top = i64::from(work.position.y);
            let right = left + i64::from(work.size.width); let bottom = top + i64::from(work.size.height);
            let gap = (8.0 * monitor.scale_factor()).round() as i64;
            let x = (i64::from(p.x) + i64::from(s.width) / 2 - i64::from(size.width) / 2).clamp(left, (right - i64::from(size.width)).max(left));
            let above = i64::from(p.y) - i64::from(size.height) - gap;
            let y = if above >= top { above } else { (i64::from(p.y) + i64::from(s.height) + gap).min((bottom - i64::from(size.height)).max(top)) };
            window.set_position(tauri::PhysicalPosition::new(x as i32, y as i32)).map_err(|e| e.to_string())?;
        }
    }
    crate::settings::emit_appearance(&app);
    if focus {
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    } else {
        let hwnd = window.hwnd().map_err(|e| e.to_string())?;
        // Showing a normal Win32 window can activate it even with Tauri's
        // initial `focus: false`; keep the foreground app when only reporting progress.
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
            hwnd, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
        ); }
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
    fn requests_use_closed_allowlist() {
        assert!(valid_request("approve-confirm"));
        assert!(valid_request("approve-consent"));
        assert!(!valid_request("run-command"));
        assert!(!valid_request("grant_provider_consent"));
    }
}
