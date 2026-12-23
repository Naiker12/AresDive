// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub redact_faces: bool,
    pub redact_text: bool,
    #[serde(default)]
    pub send_screenshots: bool,
    pub notifications: bool,
    pub notify_completion: bool,
    pub process_priority: String,
    pub cpu_limit: u8,
    pub hw_acceleration: bool,
    pub auto_punctuation: bool,
    pub ui_language: String,
    pub pause_key: String,
    pub capture_area_key: String,
    pub low_power_mode: bool,
    pub tray_monitor: bool,
    pub visual_effects: bool,
    pub capture_indicator: bool,
    pub ducking: bool,
    pub shortcut_sound: bool,
    pub block_fullscreen_shortcuts: bool,
    pub clipboard_key: String,
    pub excluded_apps: Vec<String>,
    pub indexed_folders: Vec<String>,
    pub history_days: u16,
    pub autostart: bool,
    pub language: String,
    pub realtime: bool,
    pub mode_key: String,
    pub confirm_key: String,
    pub tray_start: bool,
    pub tray_left_click: String,
    pub on_hide: String,
    pub bar_position: String,
    pub accent_color: String,
    pub cursor_color: String,
    pub cursor_style: String,
    pub cursor_size: u8,
    pub cursor_trail: String,
    pub cursor_ripple: bool,
    pub cursor_label: bool,
    pub density: String,
    pub hide_blur: bool,
    pub bar_width: u32,
    pub sounds: bool,
    pub alerts: bool,
    pub spoken: bool,
    pub tts_provider: String,
    pub tts_model: String,
    pub tts_endpoint: String,
    pub tts_voice: String,
    pub tts_output: String,
    pub rate: i32,
    pub volume: i32,
    pub shortcuts: bool,
    pub talk_key: String,
    pub bar_key: String,
    pub settings_key: String,
    pub hold: bool,
    pub microphone: String,
    pub noise: bool,
    pub sensitivity: i32,
    pub vad: bool,
    pub history_enabled: bool,
    pub theme: String,
    pub transparency: bool,
    pub opacity: u8,
    pub always_on_top: bool,
    pub provider: String,
    pub model: String,
    pub endpoint: String,
    pub region: String,
    pub project: String,
    pub api_version: String,
    pub voice_provider: String,
    pub voice_model: String,
    pub voice_endpoint: String,
    pub execution_mode: String,
    pub pointer_speed: u16,
    pub fallback_local: bool,
    pub fallback_provider: String,
    pub fallback_model: String,
    pub fallback_endpoint: String,
    pub fallback_mode: String,
    pub listen_mode: String,
    pub session_silence_ms: u16,
    pub session_idle_minutes: u16,
    pub session_max_phrases_per_min: u16,
    pub session_max_minutes: u16,
    pub custom_instructions: String,
    pub onboarding_completed: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            redact_faces: false,
            redact_text: false,
            send_screenshots: false,
            notifications: false,
            notify_completion: true,
            process_priority: "normal".into(),
            cpu_limit: 100,
            hw_acceleration: false,
            auto_punctuation: true,
            ui_language: "es".into(),
            pause_key: "Ctrl+Alt+KeyP".into(),
            capture_area_key: "Ctrl+Shift+KeyA".into(),
            low_power_mode: false,
            tray_monitor: false,
            visual_effects: true,
            capture_indicator: true,
            ducking: false,
            shortcut_sound: false,
            block_fullscreen_shortcuts: false,
            clipboard_key: "Ctrl+Alt+KeyV".into(),
            excluded_apps: Vec::new(),
            indexed_folders: Vec::new(),
            history_days: 0,
            autostart: false,
            language: "es".into(),
            realtime: false,
            mode_key: "Ctrl+Alt+KeyM".into(),
            confirm_key: "Ctrl+Enter".into(),
            tray_start: false,
            tray_left_click: "toggle-bar".into(),
            on_hide: "bubble".into(),
            bar_position: "top".into(),
            accent_color: "#c8102e".into(),
            cursor_color: "accent".into(),
            cursor_style: "arrow".into(),
            cursor_size: 22,
            cursor_trail: "short".into(),
            cursor_ripple: true,
            cursor_label: true,
            density: "normal".into(),
            hide_blur: false,
            bar_width: 390,
            sounds: false,
            alerts: false,
            spoken: false,
            tts_provider: String::new(),
            tts_model: String::new(),
            tts_endpoint: String::new(),
            tts_voice: "".into(),
            tts_output: "".into(),
            rate: 0,
            volume: 80,
            shortcuts: true,
            talk_key: "Ctrl+Alt+Space".into(),
            bar_key: "Ctrl+Shift+Space".into(),
            settings_key: "Ctrl+Alt+KeyS".into(),
            hold: false,
            microphone: "".into(),
            noise: true,
            sensitivity: 50,
            vad: false,
            history_enabled: true,
            theme: "dark".into(),
            transparency: true,
            opacity: 94,
            always_on_top: true,
            provider: String::new(),
            model: String::new(),
            endpoint: String::new(),
            region: String::new(),
            project: String::new(),
            api_version: String::new(),
            voice_provider: String::new(),
            voice_model: String::new(),
            voice_endpoint: String::new(),
            execution_mode: "actuar".into(),
            pointer_speed: 100,
            fallback_local: false,
            fallback_provider: String::new(),
            fallback_model: String::new(),
            fallback_endpoint: String::new(),
            fallback_mode: "off".into(),
            listen_mode: "push".into(),
            session_silence_ms: 1200,
            session_idle_minutes: 2,
            session_max_phrases_per_min: 30,
            session_max_minutes: 60,
            custom_instructions: String::new(),
            onboarding_completed: false,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Appearance {
    pub theme: String,
    pub transparency: bool,
    pub opacity: u8,
    pub accent_color: String,
    pub cursor_color: String,
    pub cursor_style: String,
    pub cursor_size: u8,
    pub cursor_trail: String,
    pub cursor_ripple: bool,
    pub cursor_label: bool,
    pub density: String,
}
impl From<&Preferences> for Appearance {
    fn from(p: &Preferences) -> Self { Self { theme: p.theme.clone(), transparency: p.transparency, opacity: p.opacity, accent_color: p.accent_color.clone(), cursor_color: p.cursor_color.clone(), cursor_style: p.cursor_style.clone(), cursor_size: p.cursor_size, cursor_trail: p.cursor_trail.clone(), cursor_ripple: p.cursor_ripple, cursor_label: p.cursor_label, density: p.density.clone() } }
}
fn hex_color(value: &str) -> bool { value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|c| c.is_ascii_hexdigit()) }
fn valid_appearance(a: &Appearance) -> bool {
    ["dark", "light", "system"].contains(&a.theme.as_str()) && (70..=100).contains(&a.opacity)
        && hex_color(&a.accent_color) && (a.cursor_color == "accent" || hex_color(&a.cursor_color))
        && ["arrow", "dot", "ring", "crosshair"].contains(&a.cursor_style.as_str()) && (16..=40).contains(&a.cursor_size)
        && ["off", "short", "long"].contains(&a.cursor_trail.as_str()) && ["compact", "normal"].contains(&a.density.as_str())
}
#[derive(Default)]
pub struct AppearanceState(std::sync::Mutex<(bool, u64, Option<Appearance>)>);
fn accept_preview(current: &mut (bool, u64, Option<Appearance>), revision: u64, appearance: Appearance) -> bool {
    if !current.0 || revision <= current.1 { return false; }
    current.1 = revision;
    current.2 = Some(appearance);
    true
}

#[tauri::command]
pub fn preview_appearance(app: tauri::AppHandle, state: tauri::State<'_, AppearanceState>, revision: u64, appearance: Appearance) -> Result<(), String> {
    if !valid_appearance(&appearance) { return Err("Apariencia no válida".into()); }
    let mut current = state.0.lock().map_err(|e| e.to_string())?;
    if !accept_preview(&mut current, revision, appearance.clone()) { return Ok(()); }
    app.emit("appearance:changed", appearance).map_err(|e| e.to_string())
}
pub fn emit_appearance<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if let Ok(current) = app.state::<AppearanceState>().0.lock() {
        if let Some(appearance) = &current.2 { let _ = app.emit("appearance:changed", appearance); }
    }
}
pub fn reset_appearance(app: &tauri::AppHandle, active: bool) -> Result<(), String> {
    let preferences = load_preferences(app.clone())?;
    let appearance = Appearance::from(&preferences);
    let state = app.state::<AppearanceState>();
    let mut current = state.0.lock().map_err(|e| e.to_string())?;
    *current = (active, 0, Some(appearance.clone()));
    app.emit("appearance:changed", appearance).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn load_preferences<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Preferences, String> {
    let path = app
        .path()
        .app_config_dir()
        .map_err(|_| "No se pudo localizar la configuración")?
        .join("preferences.json");
    match std::fs::read(path) {
        Ok(bytes) => {
            let mut preferences: Preferences =
                serde_json::from_slice(&bytes).map_err(|_| "Configuración no válida")?;
            // Clear legacy simulated placeholder; user chooses a real model from catalog.
            if preferences.provider == "Simulación" {
                preferences.provider.clear();
                preferences.model.clear();
                preferences.endpoint.clear();
            }
            // Single automatic execution mode: local command -> UI Automation -> mouse/keyboard.
            if preferences.execution_mode != "actuar" {
                preferences.execution_mode = "actuar".into();
            }
            Ok(preferences)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::default()),
        Err(_) => Err("No se pudo leer la configuración".into()),
    }
}
#[tauri::command]
pub fn save_preferences(app: tauri::AppHandle, preferences: Preferences) -> Result<Vec<String>, String> {
    crate::providers::validate_voice_profile(&preferences)?;
    if !valid_appearance(&Appearance::from(&preferences)) { return Err("Apariencia no válida".into()); }
    if !["low", "normal", "above"].contains(&preferences.process_priority.as_str()) {
        return Err("Prioridad no válida".into());
    }
    if !["es", "en"].contains(&preferences.ui_language.as_str()) {
        return Err("Idioma de interfaz no válido".into());
    }
    if !(10..=100).contains(&preferences.cpu_limit) {
        return Err("El límite de CPU debe estar entre 10% y 100%".into());
    }
    if preferences.excluded_apps.len() > 50
        || preferences
            .excluded_apps
            .iter()
            .any(|s| !valid_excluded_app(s))
    {
        return Err("Usa nombres de ejecutables terminados en .exe, sin rutas".into());
    }
    if preferences.indexed_folders.len() > 20
        || preferences
            .indexed_folders
            .iter()
            .any(|s| !crate::context::files::valid_indexed_folder(s))
    {
        return Err("Las carpetas del índice deben ser rutas absolutas de usuario válidas (máx. 20).".into());
    }
    if !["auto", "es", "en"].contains(&preferences.language.as_str())
        || ![0, 1, 7, 30].contains(&preferences.history_days)
        || !["toggle-bar", "open-panel"].contains(&preferences.tray_left_click.as_str())
        || !["bubble", "tray-only"].contains(&preferences.on_hide.as_str())
        || !["top", "bottom"].contains(&preferences.bar_position.as_str())
        || ![390, 480, 560].contains(&preferences.bar_width)
        || !(-10..=10).contains(&preferences.rate)
        || !(0..=100).contains(&preferences.volume)
        || !(0..=100).contains(&preferences.sensitivity)
        || !["dark", "light", "system"].contains(&preferences.theme.as_str())
        || !(70..=100).contains(&preferences.opacity)
        || !["dictate", "actuar", "live", "dry-run", "background", "drive"].contains(&preferences.execution_mode.as_str())
        || preferences.pointer_speed > 300
        || !["push", "session", "wake"].contains(&preferences.listen_mode.as_str())
        || !(700..=2000).contains(&preferences.session_silence_ms)
        || !(1..=30).contains(&preferences.session_idle_minutes)
        || !(5..=120).contains(&preferences.session_max_phrases_per_min)
        || !(5..=240).contains(&preferences.session_max_minutes)
    {
        return Err("Preferencias fuera de rango".into());
    }
    if preferences.hold && preferences.listen_mode == "session" {
        return Err("No puedes activar 'Mantener pulsado' y 'Sesión continua' al mismo tiempo.".into());
    }
    if preferences.custom_instructions.chars().count() > 2000 {
        return Err("Las instrucciones personalizadas no pueden superar 2000 caracteres.".into());
    }
    if preferences.provider.len() > 100
        || preferences.model.len() > 200
        || preferences.endpoint.len() > 500
    {
        return Err("Perfil demasiado largo".into());
    }
    if !preferences.endpoint.is_empty() {
        let url = tauri::Url::parse(&preferences.endpoint).map_err(|_| "URL no válida")?;
        if !["http", "https"].contains(&url.scheme())
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("Usa una URL HTTP sin credenciales, parámetros ni fragmentos".into());
        }
    }
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "No se pudo localizar la configuración")?;
    std::fs::create_dir_all(&dir).map_err(|_| "No se pudo crear la configuración")?;
    let bytes = serde_json::to_vec_pretty(&preferences).map_err(|_| "No se pudo serializar")?;
    let temp = dir.join("preferences.tmp");
    std::fs::write(&temp, bytes).map_err(|_| "No se pudieron guardar los ajustes")?;
    let previous = load_preferences(app.clone())?;
    let unavailable_keys = crate::bind_keys(&app, &preferences)?;
    if preferences.autostart != previous.autostart {
        if let Err(error) = set_autostart(preferences.autostart) {
            let _ = crate::bind_keys(&app, &previous);
            return Err(error);
        }
    }
    if let Err(error) = set_process_priority(&preferences.process_priority) {
        let _ = crate::bind_keys(&app, &previous);
        if preferences.autostart != previous.autostart {
            let _ = set_autostart(previous.autostart);
        }
        return Err(error);
    }
    if preferences.cpu_limit != previous.cpu_limit {
        if let Err(error) = set_cpu_limit(preferences.cpu_limit) {
            let _ = set_process_priority(&previous.process_priority);
            let _ = crate::bind_keys(&app, &previous);
            if preferences.autostart != previous.autostart {
                let _ = set_autostart(previous.autostart);
            }
            return Err(error);
        }
    }
    if preferences.low_power_mode != previous.low_power_mode {
        if let Err(error) = set_low_power_mode(preferences.low_power_mode) {
            let _ = set_cpu_limit(previous.cpu_limit);
            let _ = set_process_priority(&previous.process_priority);
            let _ = crate::bind_keys(&app, &previous);
            if preferences.autostart != previous.autostart {
                let _ = set_autostart(previous.autostart);
            }
            return Err(error);
        }
    }
    if std::fs::rename(temp, dir.join("preferences.json")).is_err() {
        let _ = set_low_power_mode(previous.low_power_mode);
        let _ = set_cpu_limit(previous.cpu_limit);
        let _ = set_process_priority(&previous.process_priority);
        let _ = crate::bind_keys(&app, &previous);
        if preferences.autostart != previous.autostart {
            let _ = set_autostart(previous.autostart);
        }
        return Err("No se pudieron guardar los ajustes".into());
    }
    if previous.bar_position != preferences.bar_position {
        crate::dock::clear_bar_position();
    }
    if !preferences.spoken {
        crate::desktop::stop_speech();
    }
    if !preferences.ducking {
        crate::desktop::restore_audio_ducking();
    }
    crate::set_tray_monitor(app.clone(), preferences.tray_monitor);
    let _ = crate::history::purge_for_preferences(
        &app,
        preferences.history_enabled,
        preferences.history_days,
    );
    if let Some(bar) = app.get_webview_window("command-bar") {
        bar.set_always_on_top(preferences.always_on_top)
            .map_err(|_| "No se pudo actualizar la ventana")?;
    }
    {
        let state = app.state::<AppearanceState>();
        let mut current = state.0.lock().map_err(|e| e.to_string())?;
        current.2 = Some(Appearance::from(&preferences));
        app.emit("appearance:changed", current.2.clone()).map_err(|e| e.to_string())?;
    }
    let (saved_notice, saved_kind) = if !unavailable_keys.is_empty() {
        (
            format!("Guardado · atajo ocupado: {}", unavailable_keys.join(", "))
                .chars()
                .take(60)
                .collect::<String>(),
            "warning",
        )
    } else if !preferences.provider.trim().is_empty() {
        (
            format!("Cambios guardados · {}", preferences.provider.trim())
                .chars()
                .take(60)
                .collect::<String>(),
            "success",
        )
    } else {
        ("Cambios guardados".into(), "success")
    };
    app.emit("preferences:changed", preferences)
        .map_err(|_| "No se pudo actualizar la interfaz")?;
    let _ = crate::notice::push_notice(
        &app,
        crate::notice::Notice {
            text: saved_notice,
            action: None,
            secondary_action: None,
            kind: saved_kind.into(),
            key: Some("settings-saved".into()),
            duration_ms: crate::notice::default_duration_ms(saved_kind, false),
        },
    );
    Ok(unavailable_keys)
}
// Select the side with enough space, shortening the panel only when needed.
fn fit_settings_beside_bar(height: u32, below: i64, above: i64, minimum: i64) -> Option<(bool, u32)> {
    let place_below = below >= i64::from(height)
        || (above < i64::from(height) && below >= above);
    let room = if place_below { below } else { above };
    if room < minimum { return None; }
    Some((place_below, height.min(room as u32)))
}

#[tauri::command]
pub fn show_settings(app: tauri::AppHandle, tab: Option<String>) -> Result<(), String> {
    let window = app
        .get_webview_window("settings")
        .ok_or("Ajustes no disponibles")?;
    if !window.is_visible().unwrap_or(false) {
        reset_appearance(&app, true)?;
        let _ = window.emit("settings:opened", load_preferences(app.clone())?);
    }
    let command_bar = app.get_webview_window("command-bar");
    let monitor = command_bar
        .as_ref()
        .and_then(|bar| bar.current_monitor().ok().flatten())
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let work = monitor.work_area();
        let scale = monitor.scale_factor();
        let margin = (12.0 * scale).round() as i32;
        let available_width = (i64::from(work.size.width) - i64::from(margin) * 2).max(1) as u32;
        let available_height = (i64::from(work.size.height) - i64::from(margin) * 2).max(1) as u32;
        let current = window.outer_size().map_err(|e| e.to_string())?;
        let width = current.width.min(available_width);
        let mut height = current.height.min(available_height);
        let left = i64::from(work.position.x) + i64::from(margin);
        let top = i64::from(work.position.y) + i64::from(margin);
        let right = i64::from(work.position.x) + i64::from(work.size.width) - i64::from(margin);
        let bottom = i64::from(work.position.y) + i64::from(work.size.height) - i64::from(margin);
        let px = |value: f64| (value * scale).round() as i64;
        let anchor = command_bar.as_ref().filter(|bar| bar.is_visible().unwrap_or(false))
            .and_then(|bar| Some((bar.outer_position().ok()?, bar.outer_size().ok()?)))
            .filter(|(_, size)| i64::from(size.width) >= px(120.0));
        let mut x = left + (i64::from(available_width) - i64::from(width)) / 2;
        let mut y = top;
        let mut pointer = 0.0;
        if let Some((position, size)) = anchor {
            // The close control floats outside the row. The gear center is 26 DIP
            // from the right edge including transparent padding and border.
            let gear_x = i64::from(position.x) + i64::from(size.width) - px(26.0);
            x = (gear_x - px(36.0)).clamp(left, (right - i64::from(width)).max(left));
            let below = i64::from(position.y) + i64::from(size.height);
            let room_below = (bottom - below).max(0);
            let room_above = (i64::from(position.y) - top).max(0);
            let minimum = px(340.0).min(i64::from(available_height));
            let side = if let Some((place_below, fitted)) = fit_settings_beside_bar(height, room_below, room_above, minimum) {
                height = fitted;
                y = if place_below { below } else { i64::from(position.y) - i64::from(height) };
                if place_below { 1.0 } else { -1.0 }
            } else {
                y = below.clamp(top, (bottom - i64::from(height)).max(top));
                0.0
            };
            let offset = gear_x - x;
            if offset >= px(18.0) && offset <= i64::from(width) - px(18.0) {
                pointer = side * offset as f64 / scale;
            }
        }
        window.set_size(tauri::PhysicalSize::new(width, height)).map_err(|e| e.to_string())?;
        window.set_position(tauri::PhysicalPosition::new(x as i32, y as i32)).map_err(|e| e.to_string())?;
        window.emit("settings:pointer", pointer).map_err(|e| e.to_string())?;
    }
    window.show().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    if let Some(tab) = tab {
        window
            .emit("settings:tab", tab)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[tauri::command]
pub fn resize_settings(app: tauri::AppHandle, compact: bool) -> Result<(), String> {
    let window = app.get_webview_window("settings").ok_or("Ajustes no disponibles")?;
    let (width, height) = if compact { (540, 520) } else { (600, 720) };
    window.set_size(tauri::LogicalSize::new(width, height)).map_err(|e| e.to_string())?;
    show_settings(app, None)
}

#[tauri::command]
pub fn toggle_settings(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("settings")
        .ok_or("Ajustes no disponibles")?;
    if window.is_visible().map_err(|e| e.to_string())? {
        hide_settings(app)
    } else {
        show_settings(app, None)
    }
}
#[tauri::command]
pub fn hide_settings(app: tauri::AppHandle) -> Result<(), String> {
    reset_appearance(&app, false)?;
    app.get_webview_window("settings")
        .ok_or("Ajustes no disponibles")?
        .hide()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn system_sample() -> Result<[u64; 4], String> {
    use windows::Win32::{
        Foundation::FILETIME,
        System::{
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::GetSystemTimes,
        },
    };
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
    // Output pointers refer to initialized, writable stack values.
    unsafe {
        GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user))
            .map_err(|e| e.to_string())?;
        GlobalMemoryStatusEx(&mut mem).map_err(|e| e.to_string())?;
    }
    let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
    Ok([
        ticks(idle),
        ticks(kernel) + ticks(user),
        mem.ullTotalPhys - mem.ullAvailPhys,
        mem.ullTotalPhys,
    ])
}

fn valid_excluded_app(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name.len() <= 128
        && name.to_ascii_lowercase().ends_with(".exe")
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?'))
}
pub(crate) fn verify_excluded<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    hwnd: windows::Win32::Foundation::HWND,
) -> Result<(), String> {
    let prefs = load_preferences(app.clone())?;
    if prefs.excluded_apps.is_empty() {
        return Ok(());
    }
    let mut pid = 0;
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    let target = crate::executor::Target::bind(hwnd.0 as isize, pid).map_err(str::to_string)?;
    let name = target.executable().map_err(str::to_string)?;
    if prefs
        .excluded_apps
        .iter()
        .any(|s| s.trim().eq_ignore_ascii_case(&name))
    {
        return Err("Esta aplicación está excluida de la captura y observación.".into());
    }
    Ok(())
}
fn set_autostart(enabled: bool) -> Result<(), String> {
    use winreg::{enums::*, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            KEY_SET_VALUE,
        )
        .map_err(|_| "No se pudo acceder al inicio de Windows")?;
    if enabled {
        let exe = std::env::current_exe().map_err(|_| "No se encontró la aplicación")?;
        let command = format!("\"{}\"", exe.display());
        key.set_value("AresDive", &command)
            .map_err(|_| "No se pudo configurar el inicio de Windows")?;
    } else if let Err(e) = key.delete_value("AresDive") {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err("No se pudo quitar el inicio de Windows".into());
        }
    }
    Ok(())
}

#[test]
fn appearance_preview_validates_and_rejects_stale_or_closed_updates() {
    let appearance = Appearance::from(&Preferences::default());
    assert!(valid_appearance(&appearance));
    let mut invalid = appearance.clone();
    invalid.accent_color = "red;".into();
    assert!(!valid_appearance(&invalid));
    invalid = appearance.clone();
    invalid.cursor_size = 255;
    assert!(!valid_appearance(&invalid));
    invalid = appearance.clone();
    invalid.cursor_trail = "unknown".into();
    assert!(!valid_appearance(&invalid));
    invalid = appearance.clone();
    invalid.density = "unknown".into();
    assert!(!valid_appearance(&invalid));
    let mut state = (true, 0, None);
    assert!(accept_preview(&mut state, 2, appearance.clone()));
    assert!(!accept_preview(&mut state, 1, appearance.clone()));
    state.0 = false;
    assert!(!accept_preview(&mut state, 3, appearance));
}

#[test]
fn settings_panel_fits_around_the_bar() {
    assert_eq!(fit_settings_beside_bar(720, 800, 20, 340), Some((true, 720)));
    assert_eq!(fit_settings_beside_bar(720, 630, 20, 340), Some((true, 630)));
    assert_eq!(fit_settings_beside_bar(720, 20, 800, 340), Some((false, 720)));
    assert_eq!(fit_settings_beside_bar(720, 20, 500, 340), Some((false, 500)));
    assert_eq!(fit_settings_beside_bar(720, 100, 200, 340), None);
}

#[test]
fn old_preferences_default_to_toggling_the_bar_from_tray() {
    let preferences: Preferences = serde_json::from_str("{}").expect("legacy preferences");
    assert_eq!(preferences.tray_left_click, "toggle-bar");
    assert_eq!(preferences.on_hide, "bubble");
    assert_eq!(preferences.bar_position, "top");
    assert_eq!(preferences.cursor_trail, "short");
    assert!(preferences.cursor_ripple && preferences.cursor_label);
    assert_eq!(preferences.density, "normal");
    let restored: Preferences = serde_json::from_str(&serde_json::to_string(&preferences).unwrap()).unwrap();
    assert_eq!(restored.tray_left_click, "toggle-bar");
}

#[test]
fn desktop_excluded_names() {
    assert!(valid_excluded_app("notepad.exe"));
    assert!(valid_excluded_app("MY APP.EXE"));
    for invalid in ["", "notepad", "C:\\notepad.exe", "../x.exe", "bad?.exe"] {
        assert!(!valid_excluded_app(invalid));
    }
}

pub(crate) fn set_process_priority(value: &str) -> Result<(), String> {
    use windows::Win32::System::Threading::{
        GetCurrentProcess, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS,
        BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    };
    let class = match value {
        "low" => BELOW_NORMAL_PRIORITY_CLASS,
        "normal" => NORMAL_PRIORITY_CLASS,
        "above" => ABOVE_NORMAL_PRIORITY_CLASS,
        _ => return Err("Prioridad no válida".into()),
    };
    unsafe { SetPriorityClass(GetCurrentProcess(), class) }
        .map_err(|_| "No se pudo cambiar la prioridad del proceso".into())
}

#[test]
fn desktop_process_priority() {
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetPriorityClass, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS,
        NORMAL_PRIORITY_CLASS, PROCESS_CREATION_FLAGS,
    };
    unsafe {
        let process = GetCurrentProcess();
        let original = GetPriorityClass(process);
        assert_ne!(original, 0);
        set_process_priority("low").expect("prioridad baja");
        let low = GetPriorityClass(process);
        SetPriorityClass(process, PROCESS_CREATION_FLAGS(original)).expect("restaurar prioridad");
        assert_eq!(low, BELOW_NORMAL_PRIORITY_CLASS.0);
        assert_ne!(NORMAL_PRIORITY_CLASS.0, 0);
    }
    assert!(set_process_priority("unknown").is_err());
}

static CPU_JOB: std::sync::Mutex<Option<isize>> = std::sync::Mutex::new(None);

pub(crate) fn set_cpu_limit(percent: u8) -> Result<(), String> {
    use windows::Win32::{
        Foundation::HANDLE,
        System::{
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JobObjectCpuRateControlInformation,
                SetInformationJobObject, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION,
                JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
                JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
            },
            Threading::GetCurrentProcess,
        },
    };
    if !(10..=100).contains(&percent) {
        return Err("El límite de CPU debe estar entre 10% y 100%".into());
    }
    let mut guard = CPU_JOB.lock().map_err(|_| "Control de CPU bloqueado")?;
    if percent == 100 && guard.is_none() {
        return Ok(());
    }
    let job = match *guard {
        Some(raw) => HANDLE(raw as *mut std::ffi::c_void),
        None => {
            let created = unsafe { CreateJobObjectW(None, None) }
                .map_err(|_| "No se pudo crear el control de CPU")?;
            if let Err(_) = unsafe { AssignProcessToJobObject(created, GetCurrentProcess()) } {
                unsafe {
                    let _ = windows::Win32::Foundation::CloseHandle(created);
                }
                return Err("No se pudo aplicar el límite de CPU en este proceso".into());
            }
            *guard = Some(created.0 as isize);
            created
        }
    };
    let info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
        ControlFlags: if percent >= 100 {
            Default::default()
        } else {
            JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP
        },
        Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 {
            CpuRate: u32::from(percent) * 100,
        },
    };
    unsafe {
        SetInformationJobObject(
            job,
            JobObjectCpuRateControlInformation,
            std::ptr::addr_of!(info).cast(),
            std::mem::size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
        )
    }
    .map_err(|_| "No se pudo actualizar el límite de CPU".into())
}

pub(crate) fn set_low_power_mode(enabled: bool) -> Result<(), String> {
    use windows::Win32::System::Threading::{
        GetCurrentProcess, ProcessPowerThrottling, SetProcessInformation,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE,
    };
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: if enabled {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
    };
    unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            std::ptr::addr_of!(state).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    }
    .map_err(|_| "No se pudo actualizar el modo de bajo consumo".into())
}

fn current_thread_count() -> u64 {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
                TH32CS_SNAPPROCESS,
            },
            Threading::GetCurrentProcessId,
        },
    };
    unsafe {
        let pid = GetCurrentProcessId();
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return 0;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut threads = 0u64;
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                if entry.th32ProcessID == pid {
                    threads = u64::from(entry.cntThreads);
                    break;
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        threads
    }
}

#[tauri::command]
pub fn system_info() -> Result<serde_json::Value, String> {
    use winreg::{enums::*, RegKey};
    let cpu_mhz = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("~MHz").ok())
        .unwrap_or(0);
    let cpu_name = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .ok()
        .and_then(|k| k.get_value::<String, _>("ProcessorNameString").ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    Ok(serde_json::json!({
        "cpu_ghz": if cpu_mhz > 0 { Some((cpu_mhz as f64) / 1000.0) } else { None },
        "cpu_name": cpu_name,
    }))
}

#[tauri::command]
pub fn process_sample() -> Result<[u64; 4], String> {
    use windows::Win32::{
        Foundation::FILETIME,
        System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
            Threading::{GetCurrentProcess, GetProcessTimes},
        },
    };
    let mut mem = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    mem.cb = size;
    let [mut created, mut exit, mut kernel, mut user] = [FILETIME::default(); 4];
    unsafe {
        let process = GetCurrentProcess();
        GetProcessMemoryInfo(process, std::ptr::addr_of_mut!(mem).cast(), size)
            .map_err(|_| "No se pudo leer la memoria del proceso")?;
        GetProcessTimes(process, &mut created, &mut exit, &mut kernel, &mut user)
            .map_err(|_| "No se pudo leer el tiempo del proceso")?;
    }
    let ticks = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    Ok([
        ticks(kernel) + ticks(user),
        mem.WorkingSetSize as u64,
        mem.PrivateUsage as u64,
        current_thread_count(),
    ])
}
#[test]
fn desktop_process_metrics() {
    let [ticks, working, private, threads] = process_sample().unwrap();
    assert!(ticks > 0 && working > 0 && private > 0 && threads > 0);
}
#[test]
fn desktop_power_mode_and_cpu_limit() {
    assert!(set_cpu_limit(5).is_err());
    assert!(set_low_power_mode(true).is_ok());
    assert!(set_low_power_mode(false).is_ok());
}
