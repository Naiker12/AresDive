use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{Emitter, Manager};

#[derive(Clone, Serialize, Deserialize)]
pub struct Notice {
    pub text: String,
    pub action: String,
}

#[derive(Default)]
pub struct NoticeState(Mutex<Option<Notice>>);

fn valid_action(action: &str) -> bool {
    matches!(action, "open-settings:voice" | "open-settings:models")
}

#[tauri::command]
pub fn show_notice(app: tauri::AppHandle, state: tauri::State<'_, NoticeState>, text: String, action: String) -> Result<(), String> {
    if !valid_action(&action) { return Err("Acción de aviso inválida".into()); }
    let text: String = text.chars().take(60).collect();
    let notice = Notice { text, action };
    *state.0.lock().map_err(|e| e.to_string())? = Some(notice.clone());
    let window = app.get_webview_window("notice").ok_or("Aviso no disponible")?;
    if let Some(bar) = app.get_webview_window("command-bar") {
        if let (Ok(position), Ok(size), Ok(notice_size), Ok(Some(monitor))) = (bar.outer_position(), bar.outer_size(), window.outer_size(), bar.current_monitor()) {
            let work = monitor.work_area();
            let left = work.position.x;
            let right = i64::from(left) + i64::from(work.size.width);
            let top = work.position.y;
            let bottom = i64::from(top) + i64::from(work.size.height);
            let margin = (8.0 * monitor.scale_factor()).round() as i32;
            let x = (i64::from(position.x) + i64::from(size.width) / 2 - i64::from(notice_size.width) / 2).clamp(i64::from(left), (right - i64::from(notice_size.width)).max(i64::from(left)));
            let above = i64::from(position.y) - i64::from(notice_size.height) - i64::from(margin);
            let y = if above >= i64::from(top) { above } else { (i64::from(position.y) + i64::from(size.height) + i64::from(margin)).min((bottom - i64::from(notice_size.height)).max(i64::from(top))) };
            window.set_position(tauri::PhysicalPosition::new(x as i32, y as i32)).map_err(|e| e.to_string())?;
        }
    }
    crate::settings::emit_appearance(&app);
    window.emit("notice:show", notice).map_err(|e| e.to_string())?;
    window.show().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn notice_ready(state: tauri::State<'_, NoticeState>) -> Result<Option<Notice>, String> {
    Ok(state.0.lock().map_err(|e| e.to_string())?.clone())
}

#[tauri::command]
pub fn notice_action(app: tauri::AppHandle, state: tauri::State<'_, NoticeState>, id: String) -> Result<(), String> {
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    if id != "close" && !guard.as_ref().is_some_and(|n| n.action == id && valid_action(&id)) {
        return Err("Acción de aviso inválida".into());
    }
    *guard = None;
    drop(guard);
    if let Some(window) = app.get_webview_window("notice") { window.hide().map_err(|e| e.to_string())?; }
    match id.as_str() {
        "close" => Ok(()),
        "open-settings:voice" => crate::settings::show_settings(app, Some("voice".into())),
        "open-settings:models" => crate::settings::show_settings(app, Some("models".into())),
        _ => Err("Acción de aviso inválida".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actions_are_an_explicit_allowlist() {
        assert!(valid_action("open-settings:voice"));
        assert!(valid_action("open-settings:models"));
        assert!(!valid_action("quit"));
        assert!(!valid_action("open-settings:privacy"));
    }
}
