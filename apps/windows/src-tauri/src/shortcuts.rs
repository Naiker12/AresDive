// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use super::*;

pub(crate) static EDITING_KEY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[tauri::command]
pub(crate) fn edit_shortcut(active: bool) {
    EDITING_KEY.store(active, Ordering::Relaxed);
}
pub(crate) fn toggle_pause_inner<R: Runtime>(app: &tauri::AppHandle<R>) -> bool {
    let active = app
        .state::<Session>()
        .0
        .lock()
        .is_ok_and(|g| g.is_some());
    if !active {
        PAUSED.store(false, Ordering::SeqCst);
        let _ = app.emit("task:paused", false);
        return false;
    }
    let next = !PAUSED.load(Ordering::SeqCst);
    PAUSED.store(next, Ordering::SeqCst);
    let _ = app.emit("task:paused", next);
    if next {
        emit_phase(app, "awaiting_confirmation", Some("En pausa · pulsa el atajo para reanudar"));
    } else {
        emit_phase(app, "interpreting", None);
    }
    next
}

#[tauri::command]
pub(crate) fn toggle_pause(app: tauri::AppHandle) -> bool {
    toggle_pause_inner(&app)
}

#[tauri::command]
pub(crate) fn shortcut_status(app: tauri::AppHandle) -> bool {
    app.state::<KeyBindings>()
        .0
        .lock()
        .is_ok_and(|v| v.0.len() == 7)
}
#[derive(Default)]
pub(crate) struct KeyBindings(pub(crate) std::sync::Mutex<(Vec<Shortcut>, bool)>);
pub(crate) fn parse_keys(p: &settings::Preferences) -> Result<Vec<Shortcut>, String> {
    let mut keys = vec![];
    for raw in [
        &p.talk_key,
        &p.bar_key,
        &p.settings_key,
        &p.confirm_key,
        &p.clipboard_key,
        &p.pause_key,
        &p.capture_area_key,
    ] {
        let key: Shortcut = raw.parse().map_err(|_| format!("Atajo no válido: {raw}"))?;
        if key.mods.is_empty() || keys.contains(&key) {
            return Err("Usa combinaciones distintas con modificadores".into());
        }
        keys.push(key);
    }
    if !p.shortcuts {
        keys.clear()
    }
    Ok(keys)
}
pub(crate) fn friendly_shortcut_label(raw: &str) -> String {
    raw.split('+')
        .map(|part| match part.trim().to_ascii_lowercase().as_str() {
            "control" | "ctrl" => "Ctrl".to_string(),
            "shift" => "Shift".to_string(),
            "alt" => "Alt".to_string(),
            "super" | "meta" => "Win".to_string(),
            "space" => "Espacio".to_string(),
            s if s.starts_with("key") && s.len() == 4 => s[3..].to_ascii_uppercase(),
            s if s.starts_with("digit") && s.len() == 6 => s[5..].to_string(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(c) => c.to_ascii_uppercase().to_string() + chars.as_str(),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

pub(crate) fn bind_keys(app: &tauri::AppHandle, p: &settings::Preferences) -> Result<Vec<String>, String> {
    let next = parse_keys(p)?;
    let state = app.state::<KeyBindings>();
    let mut current = state.0.lock().map_err(|_| "Atajos bloqueados")?;
    let manager = app.global_shortcut();
    for &old in current.0.iter().filter(|k| !next.contains(k)) {
        let _ = manager.unregister(old);
    }
    let mut registered = vec![];
    let mut unavailable = vec![];
    for &key in &next {
        if current.0.contains(&key) {
            registered.push(key);
            continue;
        }
        if manager.register(key).is_ok() {
            registered.push(key);
        } else {
            unavailable.push(friendly_shortcut_label(&key.to_string()));
        }
    }
    *current = (registered, p.hold);
    Ok(unavailable)
}
