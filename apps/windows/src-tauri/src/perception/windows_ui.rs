// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use super::*;

#[tauri::command]
pub(crate) fn report_phase(
    app: tauri::AppHandle,
    phase: String,
    detail: Option<String>,
) -> Result<(), String> {
    if !matches!(
        phase.as_str(),
        "idle" | "listening" | "session" | "transcribing" | "error"
    ) {
        return Err("Fase de interfaz no permitida.".into());
    }
    let is_session = phase == "session";
    let prev = SESSION_ACTIVE.swap(is_session, Ordering::SeqCst);
    if prev != is_session {
        if let Some(tray) = app.tray_by_id("aresdive-tray") {
            let tip = if is_session {
                "AresDive · Sesión de escucha activa"
            } else {
                "AresDive"
            };
            let _ = tray.set_tooltip(Some(tip));
        }
    }
    emit_phase(&app, &phase, detail.as_deref());
    Ok(())
}

#[tauri::command]
pub(crate) fn clear_annotations(app: tauri::AppHandle) {
    annotations::emit_clear(&app);
}

pub(crate) fn virtual_screen_bounds() -> (i32, i32, i32, i32) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        (x, y, w.max(1), h.max(1))
    }
}

pub(crate) fn target_rect(
    line: &str,
    rects: Option<&std::collections::HashMap<u32, (observe::ElementRect, Option<String>)>>,
    hwnd: Option<isize>,
) -> Option<(observe::ElementRect, &'static str, Option<String>)> {
    let (rect, kind, label) = if let Some(ref_idx) = extract_element_index(line) {
        let (rect, label) = rects?.get(&ref_idx)?;
        (*rect, "element", label.clone())
    } else if let Some((x, y)) = extract_click_point(line) {
        (observe::ElementRect { x: x.checked_sub(12)?, y: y.checked_sub(12)?, w: 24, h: 24 }, "point", None)
    } else { return None; };
    if rect.w <= 0 || rect.h <= 0 { return None; }
    let Some(target_hwnd) = hwnd else { return Some((rect, kind, label)); };
    let mut win_rect = windows::Win32::Foundation::RECT::default();
    let ok = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(
        windows::Win32::Foundation::HWND(target_hwnd as *mut std::ffi::c_void), &mut win_rect,
    ).is_ok() };
    let right = i64::from(rect.x) + i64::from(rect.w);
    let bottom = i64::from(rect.y) + i64::from(rect.h);
    if !ok || right <= i64::from(win_rect.left) || i64::from(rect.x) >= i64::from(win_rect.right)
        || bottom <= i64::from(win_rect.top) || i64::from(rect.y) >= i64::from(win_rect.bottom) { return None; }
    Some((rect, kind, label))
}

// Sample only during approved Drive clicks. The input worker still owns all
// movement, cancellation and foreground checks. No position is persisted.
pub(crate) struct ClickTrace(std::sync::mpsc::Sender<()>);
impl Drop for ClickTrace {
    fn drop(&mut self) { let _ = self.0.send(()); }
}

pub(crate) fn trace_drive_click<R: Runtime>(app: &tauri::AppHandle<R>, id: &str) -> Option<ClickTrace> {
    let layer = app.get_webview_window("pointer-layer")?;
    let id = id.to_owned();
    let (stop, stopped) = std::sync::mpsc::channel();
    std::thread::Builder::new().name("drive-trace".into()).spawn(move || {
        let mut last = None;
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(5) {
            let Ok(pos) = layer.cursor_position() else { break; };
            if last != Some(pos) {
                last = Some(pos);
                let _ = layer.emit("drive-motion", json!({"id": id, "x": pos.x, "y": pos.y}));
            }
            if !matches!(stopped.recv_timeout(Duration::from_millis(16)),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout)) { break; }
        }
    }).ok()?;
    Some(ClickTrace(stop))
}

pub(crate) fn emit_agent_target<R: Runtime>(
    app: &tauri::AppHandle<R>, cmd_id: &str, phase: &str, line: &str,
    rects: Option<&std::collections::HashMap<u32, (observe::ElementRect, Option<String>)>>,
    hwnd: Option<isize>,
) -> Option<Value> {
    if !settings::load_preferences(app.clone()).map(|p| p.visual_effects).unwrap_or(true) { return None; }
    let Some((rect, kind, label)) = target_rect(line, rects, hwnd) else { return None; };
    let (origin_x, origin_y, _, _) = virtual_screen_bounds();
    let scale = app
        .get_webview_window("pointer-layer")
        .and_then(|w| w.scale_factor().ok())
        .unwrap_or(1.0);
    let start = app.get_webview_window("command-bar").and_then(|bar| {
        if !bar.is_visible().ok()? { return None; }
        let pos = bar.outer_position().ok()?;
        let size = bar.outer_size().ok()?;
        Some(json!({"x": (pos.x + size.width as i32 / 2 - origin_x) as f64 / scale,
                    "y": (pos.y + size.height as i32 / 2 - origin_y) as f64 / scale}))
    });
    let payload = json!({
        "start": start,
        "type": "agent-target",
        "cmd_id": cmd_id,
        "phase": phase,
        "kind": kind,
        "click": extract_click_point(line).is_some(),
        "monitor": 0,
        "origin_x": origin_x,
        "origin_y": origin_y,
        "scale": scale,
        "rect": rect,
        "label": label,
    });
    settings::emit_appearance(app);
    if let Some(layer) = app.get_webview_window("pointer-layer") {
        if matches!(phase, "proposed" | "approved" | "acting" | "confirming") {
            let _ = layer.set_ignore_cursor_events(true);
            if layer.is_visible().ok() == Some(false) {
                let _ = visual_windows::show_without_activation(&layer);
            }
        }
    }
    let _ = app.emit("agent-target", &payload);
    Some(payload)
}

pub(crate) fn extract_element_index(line: &str) -> Option<u32> {
    // A reference inside quoted text is not a target.
    let mut parts = line.split_whitespace();
    match parts.next()? {
        "press" | "type" | "point" => parts.next()?.strip_prefix('#')?.parse().ok(),
        _ => None,
    }
}

pub(crate) fn extract_click_point(line: &str) -> Option<(i32, i32)> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "click" {
        return None;
    }
    let x = parts.next()?.parse::<i32>().ok()?;
    let y = parts.next()?.parse::<i32>().ok()?;
    Some((x, y))
}

pub(crate) fn emit_capture_indicator<R: Runtime>(app: &tauri::AppHandle<R>) {
    if !settings::load_preferences(app.clone())
        .map(|p| p.capture_indicator)
        .unwrap_or(true)
    {
        return;
    }
    if let Some(layer) = app.get_webview_window("pointer-layer") {
        let _ = layer.set_ignore_cursor_events(true);
        if layer.is_visible().ok() == Some(false) {
            let _ = visual_windows::show_without_activation(&layer);
        }
    }
    let _ = app.emit("capture-indicator", json!({ "duration_ms": 750 }));
}

pub(crate) static TRAY_MONITOR_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(crate) static TRAY_MONITOR_RUNNING: AtomicBool = AtomicBool::new(false);

pub(crate) fn tray_graph_rgba(history: &[f64]) -> Vec<u8> {
    let mut rgba = vec![0u8; 16 * 16 * 4];
    // Dark rounded frame
    for y in 0..16usize {
        for x in 0..16usize {
            let corner = (x == 0 || x == 15) && (y == 0 || y == 15);
            if corner {
                continue;
            }
            let p = (y * 16 + x) * 4;
            let border = x == 0 || x == 15 || y == 0 || y == 15;
            if border {
                rgba[p..p + 4].copy_from_slice(&[82, 90, 112, 255]);
            } else {
                rgba[p..p + 4].copy_from_slice(&[22, 26, 36, 245]);
            }
        }
    }
    // Draw up to 12 vertical bars inside x=2..14, y=2..14
    let slice = if history.len() > 12 {
        &history[history.len() - 12..]
    } else {
        history
    };
    let offset = 12 - slice.len();
    for (i, &cpu) in slice.iter().enumerate() {
        let clamped = cpu.clamp(0.0, 100.0);
        let h = ((clamped / 100.0) * 11.0).round() as usize;
        let h = h.max(if clamped > 1.0 { 1 } else { 0 });
        let color: [u8; 4] = if clamped >= 80.0 {
            [237, 35, 72, 255]
        } else if clamped >= 50.0 {
            [245, 165, 36, 255]
        } else {
            [52, 211, 153, 255]
        };
        let x = 2 + offset + i;
        for dy in 0..h {
            let y = 13 - dy;
            let p = (y * 16 + x) * 4;
            rgba[p..p + 4].copy_from_slice(&color);
        }
    }
    rgba
}

pub(crate) fn set_tray_monitor(app: tauri::AppHandle, enabled: bool) {
    TRAY_MONITOR_ACTIVE.store(enabled, Ordering::SeqCst);
    if !enabled {
        if let Some(tray) = app.tray_by_id("aresdive-tray") {
            let _ = tray.set_icon(Some(app_icon_image()));
            let _ = tray.set_tooltip(Some("AresDive"));
        }
        return;
    }
    if TRAY_MONITOR_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    std::thread::spawn(move || {
        let mut prev: Option<[u64; 2]> = None;
        let mut history: Vec<f64> = Vec::with_capacity(12);
        while TRAY_MONITOR_ACTIVE.load(Ordering::SeqCst) {
            if let Ok([idle, total_t, used_mem, total_mem]) = settings::system_sample() {
                if let Some([p_idle, p_total]) = prev {
                    if total_t > p_total {
                        let cpu = (100.0
                            * (1.0
                                - (idle.saturating_sub(p_idle) as f64)
                                    / (total_t.saturating_sub(p_total) as f64)))
                            .clamp(0.0, 100.0);
                        let ram = if total_mem > 0 {
                            (100.0 * used_mem as f64 / total_mem as f64).clamp(0.0, 100.0)
                        } else {
                            0.0
                        };
                        history.push(cpu);
                        if history.len() > 12 {
                            history.remove(0);
                        }
                        if let Some(tray) = app.tray_by_id("aresdive-tray") {
                            let _ = tray.set_icon(Some(Image::new_owned(
                                tray_graph_rgba(&history),
                                16,
                                16,
                            )));
                            let _ = tray.set_tooltip(Some(format!(
                                "AresDive · CPU {:.0}% · RAM {:.0}%",
                                cpu, ram
                            )));
                        }
                    }
                }
                prev = Some([idle, total_t]);
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        if let Some(tray) = app.tray_by_id("aresdive-tray") {
            let _ = tray.set_icon(Some(app_icon_image()));
            let _ = tray.set_tooltip(Some("AresDive"));
        }
        TRAY_MONITOR_RUNNING.store(false, Ordering::SeqCst);
    });
}

pub(crate) fn app_icon_rgba() -> (Vec<u8>, u32, u32) {
    const ICON_PNG: &[u8] = include_bytes!("../../icons/128x128.png");
    let decoder = png::Decoder::new(std::io::Cursor::new(ICON_PNG));
    if let Ok(mut reader) = decoder.read_info() {
        let mut buf = vec![0u8; reader.output_buffer_size().unwrap_or(0)];
        if let Ok(info) = reader.next_frame(&mut buf) {
            let bytes = &buf[..info.buffer_size()];
            let rgba = match info.color_type {
                png::ColorType::Rgba => bytes.to_vec(),
                png::ColorType::Rgb => {
                    let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                    for px in bytes.chunks_exact(3) {
                        out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                    out
                }
                _ => Vec::new(),
            };
            if !rgba.is_empty() {
                return (rgba, info.width, info.height);
            }
        }
    }
    // Fallback matching AresDive brand color (#c8102e on #202020) if PNG decoding ever failed.
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for y in 0..16usize {
        for x in 0..16usize {
            let pixel = (y * 16 + x) * 4;
            let border = y < 2 || y > 13 || x < 2 || x > 13;
            rgba[pixel..pixel + 4].copy_from_slice(if border {
                &[32, 32, 32, 255]
            } else {
                &[200, 16, 46, 255]
            });
        }
    }
    (rgba, 16, 16)
}

pub(crate) fn app_icon_image() -> Image<'static> {
    let (rgba, width, height) = app_icon_rgba();
    Image::new_owned(rgba, width, height)
}

pub(crate) fn show_window<R: Runtime>(app: &tauri::AppHandle<R>, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub(crate) fn tray_window_label(action: &str) -> Option<&'static str> {
    match action {
        "show" => Some("main"),
        "command" => Some("command-bar"),
        _ => None,
    }
}

pub(crate) fn show_tray_window<R: Runtime>(app: &tauri::AppHandle<R>, action: &str) {
    if let Some(label) = tray_window_label(action) {
        show_window(app, label);
    }
}

#[tauri::command]
pub(crate) async fn inspect_foreground(app: tauri::AppHandle) -> Result<observe::Observation, String> {
    if INSPECTING.swap(true, Ordering::SeqCst) {
        return Err("Ya hay una inspección en curso.".into());
    }
    INSPECT_CANCELLED.store(false, Ordering::SeqCst);
    tauri::async_runtime::spawn_blocking(move || {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if INSPECT_CANCELLED.load(Ordering::SeqCst) {
                INSPECTING.store(false, Ordering::SeqCst);
                return Err("Inspección cancelada.".into());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        if let Err(reason) = settings::verify_excluded(&app, hwnd) {
            INSPECTING.store(false, Ordering::SeqCst);
            return Err(reason);
        }
        let result = executor::run_worker(
            executor::WorkerRequest::Inspect {
                hwnd: hwnd.0 as isize,
            },
            || INSPECT_CANCELLED.load(Ordering::SeqCst),
        )
        .and_then(|value| {
            serde_json::from_value(value.ok_or_else(|| "Inspección vacía.".to_string())?)
                .map_err(|_| "Respuesta de inspección inválida.".to_string())
        });
        INSPECTING.store(false, Ordering::SeqCst);
        result
    })
    .await
    .map_err(|_| "No se pudo completar la observación.".to_string())?
}
#[tauri::command]
pub(crate) async fn capture_foreground(app: tauri::AppHandle) -> Result<capture::Preview, String> {
    if INSPECTING.swap(true, Ordering::SeqCst) {
        return Err("Ya hay una observación en curso.".into());
    }
    INSPECT_CANCELLED.store(false, Ordering::SeqCst);
    tauri::async_runtime::spawn_blocking(move || {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if INSPECT_CANCELLED.load(Ordering::SeqCst) {
                INSPECTING.store(false, Ordering::SeqCst);
                return Err("Captura cancelada.".into());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        if let Err(reason) = settings::verify_excluded(&app, hwnd) {
            INSPECTING.store(false, Ordering::SeqCst);
            return Err(reason);
        }
        emit_capture_indicator(&app);
        let prefs = match settings::load_preferences(app.clone()) {
            Ok(p) => p,
            Err(e) => {
                INSPECTING.store(false, Ordering::SeqCst);
                return Err(e);
            }
        };
        let result = executor::run_worker(
            executor::WorkerRequest::Capture {
                hwnd: hwnd.0 as isize,
                faces: prefs.redact_faces,
                text: prefs.redact_text,
            },
            || INSPECT_CANCELLED.load(Ordering::SeqCst),
        )
        .and_then(|value| {
            serde_json::from_value(value.ok_or_else(|| "Captura vacía.".to_string())?)
                .map_err(|_| "Respuesta de captura inválida.".to_string())
        });
        INSPECTING.store(false, Ordering::SeqCst);
        result
    })
    .await
    .map_err(|_| "No se pudo completar la captura.".to_string())?
}

#[tauri::command]
pub(crate) fn cancel_inspection() -> Result<(), String> {
    if !INSPECTING.load(Ordering::SeqCst) {
        return Err("No hay una inspección en curso.".into());
    }
    INSPECT_CANCELLED.store(true, Ordering::SeqCst);
    Ok(())
}
#[tauri::command]
pub(crate) fn stop_shortcut_available() -> bool {
    stop_hook::available()
}

#[tauri::command]
pub(crate) fn hide_command_bar(app: tauri::AppHandle) -> Result<(), String> {
    for label in ["notice", "actions"] {
        if let Some(aux) = app.get_webview_window(label) { let _ = aux.hide(); }
    }
    app.get_webview_window("command-bar")
        .ok_or_else(|| "No se encontró la barra de comandos.".to_string())?
        .hide()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn show_dashboard(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "No se encontró la ventana principal.".to_string())?;
    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn show_command_bar(app: tauri::AppHandle) -> Result<(), String> {
    dictate::remember_foreground();
    let window = app
        .get_webview_window("command-bar")
        .ok_or_else(|| "No se encontró la barra de comandos.".to_string())?;
    dock::position_bar(&window, true)?;
    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())?;
    window
        .emit("command-bar:show", ())
        .map_err(|error| error.to_string())
}

pub(crate) fn should_collapse_bar(visible: bool, bubble: bool) -> bool {
    visible && !bubble
}

pub(crate) fn toggle_command_bar(app: &tauri::AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("command-bar").ok_or("Barra no disponible")?;
    if should_collapse_bar(window.is_visible().map_err(|error| error.to_string())?, BAR_BUBBLE.load(Ordering::SeqCst)) {
        window.emit("command-bar:hide", ()).map_err(|error| error.to_string())
    } else {
        show_command_bar(app.clone())
    }
}

pub(crate) fn force_exit_app(app: &tauri::AppHandle) {
    CANCELLED.store(true, Ordering::SeqCst);
    if let Ok(session) = app.state::<Session>().0.lock() {
        if let Some(sender) = session.as_ref() {
            let _ = sender.send(Control::Stop);
        }
    }
    app.exit(0);
}

pub(crate) fn exit_from_tray(app: &tauri::AppHandle) {
    let active = app
        .state::<Session>()
        .0
        .lock()
        .map(|session| session.is_some())
        .unwrap_or(true);
    if active {
        let notice = notice::Notice {
            text: "Hay una tarea en curso. ¿Detener y salir?".into(),
            action: Some("confirm-exit".into()),
            secondary_action: None,
            kind: "warning".into(),
            key: Some("confirm-exit".into()),
            duration_ms: 10_000,
        };
        if notice::push_notice(app, notice).is_ok() {
            return;
        }
    }
    force_exit_app(app);
}

#[tauri::command]
pub(crate) fn quit_app(app: tauri::AppHandle) {
    exit_from_tray(&app);
}

#[tauri::command]
pub(crate) fn command_bar_ready(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("command-bar")
        .ok_or("Barra no disponible")?;
    dock::position_bar(&window, true)?;
    if settings::load_preferences(app.clone())
        .unwrap_or_default()
        .tray_start
    {
        return Ok(());
    }
    show_command_bar(app)
}

pub(crate) fn command_bar_size(preferred: u32, listening: bool, bubble: bool) -> (u32, u32) {
    if bubble { (64, 56) }
    else if listening { (preferred.clamp(280, 560), 46) }
    else { (250, 46) }
}

#[tauri::command]
pub(crate) fn resize_command_bar(
    app: tauri::AppHandle,
    listening: bool,
    bubble: bool,
) -> Result<(), String> {
    let preferred = settings::load_preferences(app.clone())
        .unwrap_or_default()
        .bar_width;
    let (width, height) = command_bar_size(preferred, listening, bubble);
    let window = app.get_webview_window("command-bar").ok_or("Barra no disponible")?;
    // Keep the horizontal centre stable while the input expands or collapses.
    let old = window.outer_size().map_err(|e| e.to_string())?;
    let pos = window.outer_position().map_err(|e| e.to_string())?;
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let next: tauri::PhysicalSize<u32> = tauri::LogicalSize::new(width, height).to_physical(scale);
    if old != next {
        window.set_size(next).map_err(|e| e.to_string())?;
        if window.is_visible().unwrap_or(false) {
            dock::remember_bar_position(pos.x + (old.width as i32 - next.width as i32) / 2, pos.y);
        }
    }
    BAR_BUBBLE.store(bubble, Ordering::SeqCst);
    dock::position_bar(&window, false)?;
    align_notice(&app);
    Ok(())
}

pub(crate) fn align_notice(app: &tauri::AppHandle) {
    for label in ["notice", "actions"] {
        if let Some(w) = app.get_webview_window(label) {
            if w.is_visible().unwrap_or(false) { let _ = dock::position_auxiliary(app, &w); }
        }
    }
}

/// Geometry helper inspired by Benson's `WithTemporaryDodgeAsync`:
/// returns true when a click point lands inside the floating bar bounds plus `pad` pixels.
pub(crate) fn point_hits_bar(
    px: i32,
    py: i32,
    bar_x: i32,
    bar_y: i32,
    bar_w: i32,
    bar_h: i32,
    pad: i32,
) -> bool {
    if bar_w <= 0 || bar_h <= 0 {
        return false;
    }
    let p = pad.max(0);
    px >= bar_x.saturating_sub(p)
        && px <= bar_x.saturating_add(bar_w).saturating_add(p)
        && py >= bar_y.saturating_sub(p)
        && py <= bar_y.saturating_add(bar_h).saturating_add(p)
}

/// RAII guard inspired by Benson's `WithTemporaryDodgeAsync`:
/// hides the floating command bar for 25 ms when an approved Drive click lands
/// within `pad` px of it, then restores it on drop.
pub(crate) struct BarDodgeGuard<R: Runtime>(tauri::WebviewWindow<R>);
impl<R: Runtime> Drop for BarDodgeGuard<R> {
    fn drop(&mut self) {
        let _ = self.0.show();
    }
}

pub(crate) fn dodge_bar_for_click<R: Runtime>(
    app: &tauri::AppHandle<R>,
    line: &str,
    pad: i32,
) -> Option<BarDodgeGuard<R>> {
    let (px, py) = extract_click_point(line)?;
    let bar = app.get_webview_window("command-bar")?;
    if !bar.is_visible().unwrap_or(false) {
        return None;
    }
    let pos = bar.outer_position().ok()?;
    let size = bar.outer_size().ok()?;
    if !point_hits_bar(px, py, pos.x, pos.y, size.width as i32, size.height as i32, pad) {
        return None;
    }
    bar.hide().ok()?;
    std::thread::sleep(Duration::from_millis(25));
    Some(BarDodgeGuard(bar))
}

#[cfg(test)]
mod dodge_tests {
    use super::point_hits_bar;

    #[test]
    fn bar_dodge_respects_padding_bounds() {
        assert!(point_hits_bar(120, 50, 100, 40, 300, 44, 36));
        assert!(point_hits_bar(64, 40, 100, 40, 300, 44, 36));
        assert!(!point_hits_bar(63, 40, 100, 40, 300, 44, 36));
        assert!(!point_hits_bar(120, 121, 100, 40, 300, 44, 36));
        assert!(!point_hits_bar(100, 40, 100, 40, 0, 44, 36));
    }
}
