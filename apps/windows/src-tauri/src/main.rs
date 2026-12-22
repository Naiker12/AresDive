#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod accelerators;
mod actions;
mod annotations;
mod app_context;
mod binding;
mod brain_ipc;
mod capture;
mod desktop;
mod desktop_control;
mod dock;
mod dictate;
mod executor;
mod gestures;
mod history;
mod input;
mod open;
mod install;
mod local_agents;
mod notifications;
mod notice;
mod observe;
mod privacy;
mod providers;
mod redact;
mod settings;
mod stop_hook;
mod telemetry;
mod whisper;
mod ui_state;
mod confirmation;
mod visual_windows;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, Runtime, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tungstenite::Message;

#[derive(Debug)]
enum Control {
    Stop,
    Confirm(String, bool, bool),
}
#[derive(Default)]
struct Session(Mutex<Option<mpsc::Sender<Control>>>);
static START: OnceLock<Instant> = OnceLock::new();
static IDS: AtomicU64 = AtomicU64::new(1);
static CANCELLED: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static INSPECTING: AtomicBool = AtomicBool::new(false);
static INSPECT_CANCELLED: AtomicBool = AtomicBool::new(false);
static BAR_BUBBLE: AtomicBool = AtomicBool::new(false);

fn envelope(kind: &str) -> Value {
    json!({"v": 1, "type": kind, "id": format!("win-{}", IDS.fetch_add(1, Ordering::Relaxed)),
        "ts": START.get_or_init(Instant::now).elapsed().as_millis() as u64})
}
#[cfg(test)]
fn matches_task_target(command: &Value, device: &str, epoch: u64) -> bool {
    command.get("target").is_some_and(|target| {
        target.get("device").and_then(Value::as_str) == Some(device)
            && target.get("app").is_none_or(Value::is_null)
            && target.get("window").is_none_or(Value::is_null)
    }) && command.get("frame_epoch").and_then(Value::as_u64) == Some(epoch)
}
fn confirmation_reply(
    pending: &mut Option<String>,
    request_id: &str,
    accepted: bool,
) -> Option<Value> {
    if pending.as_deref() != Some(request_id) {
        return None;
    }
    let id = pending.take()?;
    let mut reply = envelope("confirm_response");
    reply["request_id"] = json!(id);
    reply["accepted"] = json!(accepted);
    Some(reply)
}
fn is_informational(line: &str) -> bool {
    matches!(
        line.split_whitespace().next(),
        Some(
            "say"
                | "note"
                | "done"
                | "task"
                | "wait"
                | "point"
                | "circle"
                | "arrow"
                | "highlight"
                | "clear"
        )
    )
}

fn is_drive_allowed(line: &str) -> bool {
    open::is_launch(line) || input::validate_command(line).is_ok()
}

fn matches_approval(command: &Value, approval: &Value) -> bool {
    command.get("line").and_then(Value::as_str).is_some()
        && command.get("line") == approval.get("action")
        && command.get("task").and_then(Value::as_str).is_some()
        && command.get("task") == approval.get("task")
        && command.get("target") == approval.get("target")
}
fn send(
    socket: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    value: &Value,
) -> Result<(), String> {
    socket
        .send(Message::Text(value.to_string().into()))
        .map_err(|e| e.to_string())
}
static SESSION_ACTIVE: AtomicBool = AtomicBool::new(false);

fn emit_phase<R: Runtime>(app: &tauri::AppHandle<R>, phase: &str, detail: Option<&str>) {
    let payload = json!({
        "phase": phase,
        "detail": detail,
        "ts": START.get_or_init(Instant::now).elapsed().as_millis() as u64,
    });
    let _ = app.emit("agent-phase", &payload);
    if let Some(state) = ui_state::from_phase(phase, PAUSED.load(Ordering::SeqCst)) {
        let _ = app.emit("ui:event", json!({ "state": state, "phase": phase, "detail": detail, "ts": payload["ts"] }));
    }
}

fn phase_for_event(event: &Value) -> Option<(&'static str, Option<String>)> {
    let kind = event["type"].as_str().unwrap_or_default();
    match kind {
        "select-window" => {
            let secs = event["seconds"].as_u64().unwrap_or(0);
            Some(("proposing", Some(format!("Selecciona una ventana ({secs} s)"))))
        }
        "confirm_request" => Some(("awaiting_confirmation", None)),
        "command" => Some(("proposing", None)),
        "action-start" => Some(("acting", None)),
        "action-result" => {
            let ok = event["ok"].as_bool().unwrap_or(false);
            Some(("verifying", Some(if ok { "OK".into() } else { "Falló".into() })))
        }
        "state" => match event["state"].as_str() {
            Some("thinking") => Some(("interpreting", None)),
            Some("listening") => Some(("listening", None)),
            Some("working") => Some(("acting", None)),
            Some("paused") => Some(("awaiting_confirmation", None)),
            Some("done") => Some(("done", None)),
            Some("idle") => Some(("idle", None)),
            _ => None,
        },
        "stopped" => Some(("stopped", None)),
        "error" | "client_error" => Some((
            "error",
            event["message"].as_str().map(|s| s.to_string()),
        )),
        _ => None,
    }
}

fn notify<R: Runtime>(app: &tauri::AppHandle<R>, event: Value) {
    let _ = app.emit("brain-event", &event);
    let kind = event["type"].as_str().unwrap_or_default();
    if let Ok(prefs) = settings::load_preferences(app.clone()) {
        let done = kind == "state" && event["state"] == "done";
        let failed = kind == "client_error" || kind == "error";
        let bar_visible = app.get_webview_window("command-bar").is_some_and(|bar| bar.is_visible().unwrap_or(false));
        if !bar_visible && prefs.notifications && ((done && prefs.notify_completion) || failed) {
            notifications::show(
                app,
                if done {
                    "Tarea terminada"
                } else {
                    "La tarea necesita atención"
                },
            );
        }
    }
    if let Some((phase, detail)) = phase_for_event(&event) {
        emit_phase(app, phase, detail.as_deref());
    }
}

#[tauri::command]
fn report_phase(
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
fn clear_annotations(app: tauri::AppHandle) {
    annotations::emit_clear(&app);
}

fn virtual_screen_bounds() -> (i32, i32, i32, i32) {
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

fn target_rect(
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
struct ClickTrace(std::sync::mpsc::Sender<()>);
impl Drop for ClickTrace {
    fn drop(&mut self) { let _ = self.0.send(()); }
}

fn trace_drive_click<R: Runtime>(app: &tauri::AppHandle<R>, id: &str) -> Option<ClickTrace> {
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

fn emit_agent_target<R: Runtime>(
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

fn extract_element_index(line: &str) -> Option<u32> {
    // A reference inside quoted text is not a target.
    let mut parts = line.split_whitespace();
    match parts.next()? {
        "press" | "type" | "point" => parts.next()?.strip_prefix('#')?.parse().ok(),
        _ => None,
    }
}

fn extract_click_point(line: &str) -> Option<(i32, i32)> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "click" {
        return None;
    }
    let x = parts.next()?.parse::<i32>().ok()?;
    let y = parts.next()?.parse::<i32>().ok()?;
    Some((x, y))
}

fn emit_capture_indicator<R: Runtime>(app: &tauri::AppHandle<R>) {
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

static TRAY_MONITOR_ACTIVE: AtomicBool = AtomicBool::new(false);
static TRAY_MONITOR_RUNNING: AtomicBool = AtomicBool::new(false);

fn tray_graph_rgba(history: &[f64]) -> Vec<u8> {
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

fn app_icon_rgba() -> (Vec<u8>, u32, u32) {
    const ICON_PNG: &[u8] = include_bytes!("../icons/128x128.png");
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

fn app_icon_image() -> Image<'static> {
    let (rgba, width, height) = app_icon_rgba();
    Image::new_owned(rgba, width, height)
}

fn show_window<R: Runtime>(app: &tauri::AppHandle<R>, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn tray_window_label(action: &str) -> Option<&'static str> {
    match action {
        "show" => Some("main"),
        "command" => Some("command-bar"),
        _ => None,
    }
}

fn show_tray_window<R: Runtime>(app: &tauri::AppHandle<R>, action: &str) {
    if let Some(label) = tray_window_label(action) {
        show_window(app, label);
    }
}

#[tauri::command]
fn start_task(
    app: tauri::AppHandle,
    state: tauri::State<'_, Session>,
    text: String,
    observe_window: Option<bool>,
    real_mode: Option<bool>,
    drive_mode: Option<bool>,
) -> Result<(), String> {
    if text.trim().is_empty() || text.chars().count() > 4096 {
        return Err("Escribe una tarea de hasta 4096 caracteres.".into());
    }
    let drive_mode = drive_mode.unwrap_or(false);
    let real_mode = real_mode.unwrap_or(false) || drive_mode;
    if real_mode && (!observe_window.unwrap_or(false) || !stop_hook::available()) {
        return Err("El modo real requiere una ventana y parada global disponible.".into());
    }
    let desktop = real_mode.then(|| desktop_control::reserve(&app)).transpose()?;
    let profile = settings::load_preferences(app.clone())?;
    privacy::ensure_consent(&app, &profile.provider, &profile.endpoint)?;
    let (endpoint, token) = app.state::<brain_ipc::BrainProcess>().endpoint_and_token("ws")?;
    let provider_config = providers::configuration_with_fallback(&app, &profile)?;
    let provider_name = profile.provider.clone();
    let provider_is_local = privacy::is_local_provider(&profile.provider, &profile.endpoint);
    let pointer_speed = profile.pointer_speed;
    let _ = history::append_entry(&app, &text, profile.history_enabled, profile.history_days);
    let (tx, rx) = mpsc::channel();
    let mut slot = state.0.lock().map_err(|_| "Error de sesión")?;
    if slot.is_some() {
        return Err("Ya hay una tarea activa.".into());
    }
    stop_hook::clear();
    PAUSED.store(false, Ordering::SeqCst);
    CANCELLED.store(false, Ordering::SeqCst);
    *slot = Some(tx);
    drop(slot);
    std::thread::spawn(move || {
        let _desktop = desktop;
        let observation = if observe_window.unwrap_or(false) {
            let external_fg = || {
                let candidate = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow()
                };
                if candidate.0.is_null() {
                    return None;
                }
                let mut pid = 0u32;
                unsafe {
                    windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
                        candidate,
                        Some(&mut pid),
                    );
                }
                if pid != 0 && pid != std::process::id() {
                    Some(candidate)
                } else {
                    None
                }
            };
            let hwnd = if let Some(active) = external_fg().or_else(dictate::previous_external_hwnd) {
                active
            } else {
                notify(&app, json!({"type":"select-window","seconds":3}));
                let selection_deadline = Instant::now() + Duration::from_secs(3);
                let mut picked = None;
                while Instant::now() < selection_deadline {
                    if CANCELLED.load(Ordering::SeqCst) || stop_hook::is_stopped() {
                        notify(&app, json!({"type":"stopped"}));
                        if let Ok(mut slot) = app.state::<Session>().0.lock() {
                            *slot = None;
                        }
                        return;
                    }
                    if let Some(active) = external_fg() {
                        picked = Some(active);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                let Some(selected) = picked else {
                    notify(&app, json!({"type":"client_error", "message":"No se seleccionó una ventana externa. Activa la aplicación y reintenta."}));
                    if let Ok(mut slot) = app.state::<Session>().0.lock() {
                        *slot = None;
                    }
                    return;
                };
                selected
            };
            if let Err(reason) = settings::verify_excluded(&app, hwnd) {
                notify(&app, json!({"type":"client_error","message":reason}));
                if let Ok(mut slot) = app.state::<Session>().0.lock() {
                    *slot = None;
                }
                return;
            }
            emit_capture_indicator(&app);
            match executor::run_worker(
                executor::WorkerRequest::Observe {
                    hwnd: hwnd.0 as isize,
                },
                || {
                    CANCELLED.load(Ordering::SeqCst)
                        || stop_hook::is_stopped()
                        || stop_hook::take_human_input()
                },
            ) {
                Ok(Some(data)) => {
                    let target: executor::Target = match serde_json::from_value(
                        data["target"].clone(),
                    ) {
                        Ok(target) => target,
                        Err(_) => {
                            notify(
                                &app,
                                json!({"type":"client_error", "message":"Respuesta de observación inválida."}),
                            );
                            if let Ok(mut slot) = app.state::<Session>().0.lock() {
                                *slot = None;
                            }
                            return;
                        }
                    };
                    let observation: observe::Observation = match serde_json::from_value(
                        data["observation"].clone(),
                    ) {
                        Ok(observation) => observation,
                        Err(_) => {
                            notify(
                                &app,
                                json!({"type":"client_error", "message":"Respuesta de observación inválida."}),
                            );
                            if let Ok(mut slot) = app.state::<Session>().0.lock() {
                                *slot = None;
                            }
                            return;
                        }
                    };
                    let mapping: std::collections::HashMap<u32, String> =
                        match serde_json::from_value(data["mapping"].clone()) {
                            Ok(mapping) => mapping,
                            Err(_) => {
                                notify(
                                    &app,
                                    json!({"type":"client_error", "message":"Mapa de controles inválido."}),
                                );
                                if let Ok(mut slot) = app.state::<Session>().0.lock() {
                                    *slot = None;
                                }
                                return;
                            }
                        };
                    let elements: Vec<Value> = observation
                        .elements
                        .iter()
                        .filter(|e| mapping.contains_key(&e.id))
                        .map(|e| {
                            let mut item = json!({
                                "id": e.id,
                                "name": observe::sanitize_element_name(&e.name),
                                "control_type": e.control_type
                            });
                            if let Some(r) = e.rect {
                                item["rect"] = json!({"x": r.x, "y": r.y, "w": r.w, "h": r.h});
                            }
                            if e.dialog {
                                item["dialog"] = json!(true);
                            }
                            item
                        })
                        .collect();
                    let rects: std::collections::HashMap<u32, (observe::ElementRect, Option<String>)> =
                        observation
                            .elements
                            .iter()
                            .filter_map(|e| {
                                let r = e.rect?;
                                let label = if e.password {
                                    None
                                } else {
                                    Some(observe::sanitize_element_name(&e.name))
                                };
                                Some((e.id, (r, label)))
                            })
                            .collect();
                    let application = data["application"].as_str().unwrap_or_default().to_string();
                    let window = format!("{}:{}", target.process_id, target.hwnd);
                    stop_hook::watch_process(target.process_id);
                    Some((
                        target,
                        elements,
                        IDS.fetch_add(1, Ordering::Relaxed),
                        mapping,
                        application,
                        window,
                        rects,
                    ))
                }
                Err(reason) => {
                    if CANCELLED.load(Ordering::SeqCst) || stop_hook::is_stopped() {
                        notify(&app, json!({"type":"stopped"}));
                        if let Ok(mut slot) = app.state::<Session>().0.lock() {
                            *slot = None;
                        }
                        return;
                    }
                    notify(&app, json!({"type":"client_error", "message":reason}));
                    if let Ok(mut slot) = app.state::<Session>().0.lock() {
                        *slot = None;
                    }
                    return;
                }
                Ok(None) => {
                    notify(
                        &app,
                        json!({"type":"client_error", "message":"Observación vacía."}),
                    );
                    if let Ok(mut slot) = app.state::<Session>().0.lock() {
                        *slot = None;
                    }
                    return;
                }
            }
        } else {
            None
        };
        let control_count = observation
            .as_ref()
            .map_or(0, |(_, elements, _, _, _, _, _)| elements.len());
        app.state::<privacy::SessionEgress>()
            .record_task(&provider_name, provider_is_local, control_count);
        if let Err(reason) = run_session(
            &app,
            &token,
            &text,
            rx,
            observation,
            real_mode,
            drive_mode,
            pointer_speed,
            provider_config,
            &endpoint,
        ) {
            notify(&app, json!({"type":"client_error", "message":reason}));
        }
        if let Ok(mut slot) = app.state::<Session>().0.lock() {
            *slot = None;
        }
        stop_hook::clear();
    });
    Ok(())
}

fn maybe_capture_screenshot<R: Runtime>(
    app: &tauri::AppHandle<R>,
    target: &executor::Target,
    last_sig: &mut Option<[u8; capture::THUMB_SIDE * capture::THUMB_SIDE]>,
) -> Option<String> {
    let prefs = settings::load_preferences(app.clone()).ok()?;
    if !prefs.send_screenshots {
        return None;
    }
    let hwnd = windows::Win32::Foundation::HWND(target.hwnd as *mut std::ffi::c_void);
    let (preview, sig) =
        capture::capture_for_model(hwnd, prefs.redact_faces, prefs.redact_text, 1280).ok()?;
    if preview.data_url.len() > 2_000_000 || !preview.data_url.starts_with("data:image/png;base64,") {
        return None;
    }
    if let Some(prev) = last_sig.as_ref() {
        if !capture::frames_differ(prev, &sig, 2) {
            return None;
        }
    }
    *last_sig = Some(sig);
    emit_capture_indicator(app);
    Some(preview.data_url)
}

fn run_session<R: Runtime>(
    app: &tauri::AppHandle<R>,
    token: &str,
    text: &str,
    rx: mpsc::Receiver<Control>,
    observation: Option<(
        executor::Target,
        Vec<Value>,
        u64,
        std::collections::HashMap<u32, String>,
        String,
        String,
        std::collections::HashMap<u32, (observe::ElementRect, Option<String>)>,
    )>,
    real_mode: bool,
    drive_mode: bool,
    pointer_speed: u16,
    provider_config: Value,
    endpoint: &str,
) -> Result<(), String> {
    let mut observation = observation;
    let mut task_auto_approve = false;
    let mut socket = brain_ipc::connect_and_auth(endpoint, token, Duration::from_millis(200))?;
    send(&mut socket, &provider_config)?;
    let mut hello = envelope("hello");
    hello["platform"] = json!("windows");
    hello["capabilities"] = if real_mode {
        if drive_mode {
            json!(["dry-run", "background", "drive"])
        } else {
            json!(["dry-run", "background"])
        }
    } else {
        json!(["dry-run"])
    };
    send(&mut socket, &hello)?;
    let mut started = false;
    let mut pending: Option<String> = None;
    let mut pending_details: Option<Value> = None;
    let mut approval: Option<Value> = None;
    let mut approval_deadline: Option<Instant> = None;
    let mut snapshot: Option<binding::Snapshot> = None;
    let mut last_frame_sig: Option<[u8; capture::THUMB_SIDE * capture::THUMB_SIDE]> = None;
    let expected_target = if real_mode {
        let (_, _, _, _, application, window, _) = observation.as_ref().ok_or("Falta observación.")?;
        json!({"device":"local-win", "app":application, "window":window})
    } else {
        json!({"device":"local-win", "app":null, "window":null})
    };
    loop {
        if stop_hook::take_human_input() {
            let _ = send(&mut socket, &envelope("stop"));
            let _ = socket.close(None);
            notify(
                app,
                json!({"type":"stopped", "reason":"human_intervention"}),
            );
            return Ok(());
        }
        if stop_hook::take_stop() {
            PAUSED.store(false, Ordering::SeqCst);
            let _ = app.emit("task:paused", false);
            let _ = send(&mut socket, &envelope("stop"));
            let _ = socket.close(None);
            notify(app, json!({"type":"stopped"}));
            return Ok(());
        }
        if PAUSED.load(Ordering::SeqCst) {
            while let Ok(control) = rx.try_recv() {
                if matches!(control, Control::Stop) {
                    PAUSED.store(false, Ordering::SeqCst);
                    let _ = app.emit("task:paused", false);
                    let _ = send(&mut socket, &envelope("stop"));
                    let _ = socket.close(None);
                    notify(app, json!({"type":"stopped"}));
                    return Ok(());
                }
            }
            std::thread::sleep(Duration::from_millis(40));
            continue;
        }
        while let Ok(control) = rx.try_recv() {
            match control {
                Control::Stop => {
                    let _ = send(&mut socket, &envelope("stop"));
                    let _ = socket.close(None);
                    notify(app, json!({"type":"stopped"}));
                    return Ok(());
                }
                Control::Confirm(request_id, accepted, remember_for_task) => {
                    let valid = accepted
                        && approval_deadline.is_some_and(|deadline| Instant::now() < deadline);
                    if valid && remember_for_task {
                        task_auto_approve = true;
                    }
                    if valid && drive_mode {
                        if let Some((target, _, _, _, _, _, _)) = observation.as_ref() {
                            unsafe {
                                let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(target.process_id);
                            }
                        }
                    }
                    if let Some(reply) = confirmation_reply(&mut pending, &request_id, valid) {
                        approval = if valid {
                            pending_details.take()
                        } else {
                            pending_details.take();
                            None
                        };
                        if !valid {
                            let _ = app.emit("agent-preview-cancelled", &request_id);
                            approval_deadline = None;
                        }
                        send(&mut socket, &reply)?;
                    }
                }
            }
        }
        let message = match socket.read() {
            Ok(m) => m,
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue
            }
            Err(e) => return Err(format!("Conexión terminada: {e}")),
        };
        if message.is_close() {
            return Err("El cerebro cerró la conexión.".into());
        }
        if !message.is_text() {
            continue;
        }
        let value: Value = serde_json::from_str(message.to_text().map_err(|_| "Mensaje inválido")?)
            .map_err(|_| "Mensaje inválido")?;
        if value["v"] != 1 {
            return Err("Versión del protocolo incompatible.".into());
        }
        match value["type"].as_str() {
            Some("state") if value["state"] == "idle" && !started => {
                started = true;
                let mut task = envelope("task_start");
                task["text"] = json!(text);
                task["mode"] = if drive_mode {
                    json!("drive")
                } else if real_mode {
                    json!("background")
                } else {
                    json!("dry-run")
                };
                task["target"] = expected_target.clone();
                if let Some((target, elements, epoch, _, _, _, _)) = &observation {
                    target.verify().map_err(str::to_string)?;
                    task["frame_epoch"] = json!(epoch);
                    task["observation"] = json!(elements);
                    if real_mode {
                        if let Some(shot) = maybe_capture_screenshot(app, target, &mut last_frame_sig) {
                            task["screenshot"] = json!(shot);
                        }
                    }
                }
                send(&mut socket, &task)?;
            }
            Some("command") => {
                let epoch = observation
                    .as_ref()
                    .map_or(0, |(_, _, epoch, _, _, _, _)| *epoch);
                if value["target"] != expected_target
                    || value["frame_epoch"].as_u64() != Some(epoch)
                {
                    return Err(
                        "Comando rechazado: destino u observación no coinciden con la tarea."
                            .into(),
                    );
                }
                if pending.is_some() {
                    return Err("Comando rechazado: confirmación pendiente.".into());
                }
                let line = value["line"].as_str().ok_or("Comando sin contenido")?;
                if line.split_whitespace().next() == Some("run_program") {
                    return Err("Ejecución de programas deshabilitada.".into());
                }
                if drive_mode && !is_informational(line) && !is_drive_allowed(line) {
                    return Err("Acción fuera de la lista permitida de Drive.".into());
                }
                if !drive_mode
                    && real_mode
                    && !is_informational(line)
                    && !matches!(line.split_whitespace().next(), Some("type" | "press"))
                {
                    return Err("Background solo admite type #N y press #N.".into());
                }
                if let Some(approved) = approval.as_ref() {
                    if !approval_deadline
                        .take()
                        .is_some_and(|deadline| Instant::now() < deadline)
                        || !matches_approval(&value, approved)
                    {
                        return Err("Comando rechazado: no coincide con la aprobación.".into());
                    }
                } else if drive_mode && matches!(line.split_whitespace().next(),Some("move"|"scroll"|"open_app"|"open_url")) {
                    // The authenticated brain only omits the card for R1. Still bind it once.
                    approval = Some(json!({"task":value["task"],"target":value["target"],"action":line}));
                } else if !is_informational(line) {
                    return Err("Comando rechazado: falta aprobación local.".into());
                }
                notify(app, value.clone());
                let id = value["id"].as_str().ok_or("Comando sin identificador")?;
                let target_rects = observation.as_ref().map(|(_, _, _, _, _, _, r)| r);
                let target_hwnd = observation.as_ref().map(|(t, _, _, _, _, _, _)| t.hwnd);
                // Preserve the pre-action bounds even if the click closes its window.
                let mut visual = if real_mode && !is_informational(line) {
                    emit_agent_target(app, id, "proposed", line, target_rects, target_hwnd)
                } else { None };
                if is_informational(line) {
                    annotations::emit_from_command(app, id, line, target_rects);
                }
                let started = Instant::now();
                if real_mode && !is_informational(line) {
                    if let Some(event) = &mut visual {
                        event["phase"] = json!("acting");
                        let _ = app.emit("agent-target", &*event);
                    }
                    notify(app, json!({"type":"action-start", "line":line}));
                }
                let execution = if real_mode && !is_informational(line) {
                    let binding = snapshot.as_ref().ok_or("Falta contexto de tarea.")?;
                    let _trace = if drive_mode && visual.as_ref().is_some_and(|v| v["click"] == true) {
                        trace_drive_click(app, id)
                    } else { None };
                    binding::execute_approved(
                        binding,
                        &value,
                        &mut approval,
                        drive_mode,
                        pointer_speed,
                        || {
                            CANCELLED.load(Ordering::SeqCst)
                                || stop_hook::is_stopped()
                                || stop_hook::take_human_input()
                        },
                    )
                } else {
                    approval.take();
                    Ok(())
                };
                if let Some(event) = &mut visual {
                    event["phase"] = json!(if execution.is_ok() { "done" } else { "rejected" });
                    let _ = app.emit("agent-target", &*event);
                }
                let mut result = envelope("command_result");
                result["cmd_id"] = json!(id);
                result["ok"] = json!(execution.is_ok());
                result["app_response_ms"] = json!(started.elapsed().as_secs_f64() * 1000.0);
                // Re-observe target window after a real action succeeds so the brain can
                // run a true multi-step observe -> think -> act -> re-observe loop.
                if execution.is_ok() && real_mode && !is_informational(line) {
                    if let Some(hwnd_val) = target_hwnd {
                        if let Ok(Some(data)) = executor::run_worker(
                            executor::WorkerRequest::Observe { hwnd: hwnd_val },
                            || CANCELLED.load(Ordering::SeqCst) || stop_hook::is_stopped(),
                        ) {
                            if let (Ok(new_target), Ok(new_obs), Ok(new_map)) = (
                                serde_json::from_value::<executor::Target>(data["target"].clone()),
                                serde_json::from_value::<observe::Observation>(data["observation"].clone()),
                                serde_json::from_value::<std::collections::HashMap<u32, String>>(data["mapping"].clone()),
                            ) {
                                let new_elements: Vec<Value> = new_obs
                                    .elements
                                    .iter()
                                    .filter(|e| new_map.contains_key(&e.id))
                                    .map(|e| {
                                        let mut item = json!({
                                            "id": e.id,
                                            "name": observe::sanitize_element_name(&e.name),
                                            "control_type": e.control_type
                                        });
                                        if let Some(r) = e.rect {
                                            item["rect"] = json!({"x": r.x, "y": r.y, "w": r.w, "h": r.h});
                                        }
                                        if e.dialog {
                                            item["dialog"] = json!(true);
                                        }
                                        item
                                    })
                                    .collect();
                                let new_rects: std::collections::HashMap<u32, (observe::ElementRect, Option<String>)> =
                                    new_obs
                                        .elements
                                        .iter()
                                        .filter_map(|e| {
                                            let r = e.rect?;
                                            let label = if e.password {
                                                None
                                            } else {
                                                Some(observe::sanitize_element_name(&e.name))
                                            };
                                            Some((e.id, (r, label)))
                                        })
                                        .collect();
                                let new_epoch = IDS.fetch_add(1, Ordering::Relaxed);
                                result["frame_epoch"] = json!(new_epoch);
                                result["observation"] = json!(new_elements);
                                if let Some(shot) = maybe_capture_screenshot(app, &new_target, &mut last_frame_sig) {
                                    result["screenshot"] = json!(shot);
                                }
                                if let Some(snap) = snapshot.as_mut() {
                                    snap.epoch = new_epoch;
                                    snap.elements = new_map.clone();
                                }
                                let app_name = data["application"].as_str().unwrap_or_default().to_string();
                                let window = format!("{}:{}", new_target.process_id, new_target.hwnd);
                                observation = Some((
                                    new_target,
                                    new_elements,
                                    new_epoch,
                                    new_map,
                                    app_name,
                                    window,
                                    new_rects,
                                ));
                            }
                        }
                    }
                }
                if let Err(reason) = execution {
                    result["error"] = json!(reason);
                }
                notify(
                    app,
                    json!({"type":"action-result","ok":result["ok"],"cmd_id":id}),
                );
                send(&mut socket, &result)?;
            }
            Some("confirm_request") => {
                if pending.is_some()
                    || approval.is_some()
                    || value["action"].as_str().is_none()
                    || value["task"].as_str().is_none()
                    || value["target"] != expected_target
                {
                    return Err("Confirmación inválida o inesperada.".into());
                }
                let seconds = value["timeout_s"]
                    .as_u64()
                    .filter(|seconds| (1..=30).contains(seconds))
                    .ok_or("Plazo de confirmación inválido")?;
                approval_deadline = Some(Instant::now() + Duration::from_secs(seconds));
                pending_details = Some(value.clone());
                let req_id = value["id"]
                    .as_str()
                    .ok_or("Confirmación inválida")?
                    .to_string();
                if let Some(action_line) = value["action"].as_str() {
                    let target_rects = observation.as_ref().map(|(_, _, _, _, _, _, r)| r);
                    let target_hwnd = observation.as_ref().map(|(t, _, _, _, _, _, _)| t.hwnd);
                    let _ = emit_agent_target(app, &req_id, "confirming", action_line, target_rects, target_hwnd);
                }
                // If user explicitly opted in to approve safe actions for the remainder of this
                // exact (task, app, window), consume the confirmation immediately.
                if task_auto_approve && value["risk"] == "R1" && !CANCELLED.load(Ordering::SeqCst) && !stop_hook::is_stopped() {
                    if let Some(mut reply) = confirmation_reply(&mut Some(req_id.clone()), &req_id, true) {
                        approval = Some(value.clone());
                        approval_deadline = Some(Instant::now() + Duration::from_secs(seconds));
                        reply["ts"] = json!(START.get_or_init(Instant::now).elapsed().as_millis() as u64);
                        send(&mut socket, &reply)?;
                        continue;
                    }
                }
                let anchor = value["action"].as_str().and_then(|line| {
                    let rects = observation.as_ref().map(|(_, _, _, _, _, _, r)| r);
                    let hwnd = observation.as_ref().map(|(t, _, _, _, _, _, _)| t.hwnd);
                    hwnd.and_then(|handle| target_rect(line, rects, Some(handle))).map(|(rect, _, label)| (req_id.clone(), rect, label))
                });
                app.state::<confirmation::ConfirmationAnchor>().set(anchor);
                pending = Some(req_id);
                notify(app, value);
            }
            Some("state") if value["state"] == "thinking" && real_mode => {
                if snapshot.is_some() {
                    return Err("Estado de tarea duplicado.".into());
                }
                let task_id = value["task"]
                    .as_str()
                    .ok_or("Falta identificador de tarea")?;
                let (target, _, epoch, elements, app_name, window, _) =
                    observation.as_ref().ok_or("Falta observación")?;
                snapshot = Some(binding::Snapshot {
                    target: *target,
                    task: task_id.into(),
                    app: app_name.clone(),
                    window: window.clone(),
                    epoch: *epoch,
                    elements: elements.clone(),
                });
                notify(app, value);
            }
            Some("state") if value["state"] == "done" => {
                if let Some(state) = app.try_state::<telemetry::TelemetryState>() {
                    state.record_task_metrics(
                        app,
                        value.get("timings_ms").cloned(),
                        value.get("usage").cloned(),
                    );
                }
                notify(app, value);
                return Ok(());
            }
            Some("error") => {
                notify(app, value);
                return Ok(());
            }
            Some("state") => notify(app, value),
            _ => return Err("Mensaje inesperado del cerebro.".into()),
        }
    }
}

#[tauri::command]
fn stop_task(state: tauri::State<'_, Session>) -> Result<(), String> {
    CANCELLED.store(true, Ordering::SeqCst);
    let guard = state.0.lock().map_err(|_| "Error de sesión")?;
    let sender = guard.as_ref().ok_or("No hay una tarea activa")?;
    sender
        .send(Control::Stop)
        .map_err(|_| "La sesión terminó".into())
}
#[tauri::command]
fn confirm_action(
    state: tauri::State<'_, Session>,
    request_id: String,
    accepted: bool,
    remember_for_task: Option<bool>,
) -> Result<(), String> {
    let guard = state.0.lock().map_err(|_| "Error de sesión")?;
    let sender = guard.as_ref().ok_or("No hay una tarea activa")?;
    sender
        .send(Control::Confirm(
            request_id,
            accepted,
            remember_for_task.unwrap_or(false),
        ))
        .map_err(|_| "La sesión terminó".into())
}
#[tauri::command]
async fn inspect_foreground(app: tauri::AppHandle) -> Result<observe::Observation, String> {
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
async fn capture_foreground(app: tauri::AppHandle) -> Result<capture::Preview, String> {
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
fn cancel_inspection() -> Result<(), String> {
    if !INSPECTING.load(Ordering::SeqCst) {
        return Err("No hay una inspección en curso.".into());
    }
    INSPECT_CANCELLED.store(true, Ordering::SeqCst);
    Ok(())
}
#[tauri::command]
fn stop_shortcut_available() -> bool {
    stop_hook::available()
}

#[tauri::command]
fn hide_command_bar(app: tauri::AppHandle) -> Result<(), String> {
    for label in ["notice", "actions"] {
        if let Some(aux) = app.get_webview_window(label) { let _ = aux.hide(); }
    }
    app.get_webview_window("command-bar")
        .ok_or_else(|| "No se encontró la barra de comandos.".to_string())?
        .hide()
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn show_dashboard(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "No se encontró la ventana principal.".to_string())?;
    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())
}

#[tauri::command]
fn show_command_bar(app: tauri::AppHandle) -> Result<(), String> {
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

fn should_collapse_bar(visible: bool, bubble: bool) -> bool {
    visible && !bubble
}

fn toggle_command_bar(app: &tauri::AppHandle) -> Result<(), String> {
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

fn exit_from_tray(app: &tauri::AppHandle) {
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
fn quit_app(app: tauri::AppHandle) {
    exit_from_tray(&app);
}

#[tauri::command]
fn command_bar_ready(app: tauri::AppHandle) -> Result<(), String> {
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

fn command_bar_size(preferred: u32, listening: bool, bubble: bool) -> (u32, u32) {
    if bubble { (64, 56) }
    else if listening { (preferred.clamp(280, 560), 46) }
    else { (250, 46) }
}

#[tauri::command]
fn resize_command_bar(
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

fn align_notice(app: &tauri::AppHandle) {
    if let Some(n) = app.get_webview_window("notice") {
        if n.is_visible().unwrap_or(false) { let _ = dock::position_auxiliary(app, &n); }
    }
}

fn main() {
    if std::env::args_os().any(|arg| arg == "--aresdive-uia-worker") {
        executor::worker_main();
        return;
    }
    stop_hook::start();
    tauri::Builder::default()
        .manage(KeyBindings::default())
        .manage(notice::NoticeState::default())
        .manage(actions::ActionsState::default())
        .manage(confirmation::ConfirmationAnchor::default())
        .manage(settings::AppearanceState::default())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    let Ok(keys) = app.state::<KeyBindings>().0.lock().map(|v| v.clone()) else {
                        return;
                    };
                    let pressed = event.state() == ShortcutState::Pressed;
                    if pressed && EDITING_KEY.load(Ordering::Relaxed) {
                        if let Some(settings) = app
                            .get_webview_window("settings")
                            .filter(|w| w.is_focused().unwrap_or(false))
                        {
                            if let Some(index) = keys.0.iter().position(|k| k == shortcut) {
                                let _ = settings.emit("shortcut:existing", index);
                            }
                            return;
                        }
                    }
                    let prefs = settings::load_preferences(app.clone()).unwrap_or_default();
                    if pressed
                        && prefs.block_fullscreen_shortcuts
                        && desktop::is_fullscreen_active()
                    {
                        return;
                    }
                    let index = keys.0.iter().position(|k| k == shortcut);
                    if pressed && prefs.shortcut_sound && index.is_some() {
                        if let Some(bar) = app.get_webview_window("command-bar") {
                            let _ = bar.emit("shortcut:sound", ());
                        }
                    }
                    match index {
                        Some(0) => {
                            if pressed {
                                dictate::remember_foreground();
                                let _ = show_command_bar(app.clone());
                            }
                            if let Some(bar) = app.get_webview_window("command-bar") {
                                if prefs.listen_mode == "session" {
                                    if pressed {
                                        let _ = bar.emit("voice:session", "toggle");
                                    }
                                } else if keys.1 {
                                    let _ = bar.emit("voice:hold", pressed);
                                } else if pressed {
                                    let _ = bar.emit("voice:toggle", ());
                                }
                            }
                            return;
                        }
                        Some(2) if pressed => {
                            let _ = settings::show_settings(app.clone(), None);
                            return;
                        }
                        Some(3) if pressed => {
                            if let Some(bar) = app.get_webview_window("command-bar") {
                                let _ = bar.emit("task:confirm", ());
                            }
                            return;
                        }
                        Some(4) if pressed => {
                            let _ = show_command_bar(app.clone());
                            if let Some(bar) = app.get_webview_window("command-bar") {
                                let _ = bar.emit("task:cycle-mode", ());
                            }
                            return;
                        }
                        Some(5) if pressed => {
                            let text = desktop::read_clipboard_text();
                            let _ = show_command_bar(app.clone());
                            if let Some(bar) = app.get_webview_window("command-bar") {
                                let _ = bar.emit("task:clipboard", text);
                            }
                            return;
                        }
                        Some(6) if pressed => {
                            toggle_pause_inner(app);
                            return;
                        }
                        Some(7) if pressed => {
                            let handle = app.clone();
                            std::thread::spawn(move || {
                                let hwnd = unsafe {
                                    windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow()
                                };
                                if let Err(reason) = settings::verify_excluded(&handle, hwnd) {
                                    let _ = handle.emit("region-capture-error", reason);
                                    show_window(&handle, "main");
                                    return;
                                }
                                let p = settings::load_preferences(handle.clone()).unwrap_or_default();
                                emit_capture_indicator(&handle);
                                match capture::capture_region_interactive(p.redact_faces, p.redact_text) {
                                    Ok(Some(preview)) => {
                                        let _ = handle.emit("region-captured", preview);
                                        show_window(&handle, "main");
                                    }
                                    Ok(None) => {}
                                    Err(err) => {
                                        let _ = handle.emit("region-capture-error", err);
                                        show_window(&handle, "main");
                                    }
                                }
                            });
                            return;
                        }
                        Some(1) if pressed => {}
                        _ => return,
                    }
                    let _ = toggle_command_bar(app);

                })
                .build(),
        )
        .setup(move |app| {
            // A click on the bar bypasses the global shortcut. Remember the
            // last external window for both entry paths, without reading its text.
            std::thread::spawn(|| loop {
                dictate::remember_foreground();
                std::thread::sleep(Duration::from_millis(100));
            });
            let _ = settings::reset_appearance(app.handle(), false);
            if let Ok(prefs) = settings::load_preferences(app.handle().clone()) {
                let _ = history::purge_for_preferences(
                    app.handle(),
                    prefs.history_enabled,
                    prefs.history_days,
                );
                if let Err(e) = settings::set_process_priority(&prefs.process_priority) {
                    eprintln!("{e}");
                }
                if let Err(e) = settings::set_cpu_limit(prefs.cpu_limit) {
                    eprintln!("{e}");
                }
                if let Err(e) = settings::set_low_power_mode(prefs.low_power_mode) {
                    eprintln!("{e}");
                }
                if let Some(bar) = app.get_webview_window("command-bar") {
                    let _ = bar.set_always_on_top(prefs.always_on_top);
                    let _ = bar.set_size(tauri::LogicalSize::new(250, 46));
                }
                match bind_keys(app.handle(), &prefs) {
                    Ok(unavailable) if !unavailable.is_empty() => {
                        eprintln!("Atajos no disponibles en Windows: {}", unavailable.join(", "));
                    }
                    Err(e) => eprintln!("{e}"),
                    _ => {}
                }
            }
            for label in ["notice", "actions", "confirmation"] {
                if let Some(window) = app.get_webview_window(label) {
                if let Ok(hwnd) = window.hwnd() {
                    let _ = unsafe {
                        windows::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity(
                            hwnd,
                            windows::Win32::UI::WindowsAndMessaging::WDA_EXCLUDEFROMCAPTURE,
                        )
                    };
                }
                }
            }
            if let Some(layer) = app.get_webview_window("pointer-layer") {
                let _ = layer.set_ignore_cursor_events(true);
                let (vx, vy, vw, vh) = virtual_screen_bounds();
                let _ = layer.set_position(tauri::PhysicalPosition::new(vx, vy));
                let _ = layer.set_size(tauri::PhysicalSize::new(vw as u32, vh as u32));
                if let Ok(hwnd) = layer.hwnd() {
                    let _ = unsafe {
                        windows::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity(
                            hwnd,
                            windows::Win32::UI::WindowsAndMessaging::WDA_EXCLUDEFROMCAPTURE,
                        )
                    };
                }
            }
            let toggle = MenuItem::with_id(app, "toggle-bar", "Mostrar u ocultar barra", true, None::<&str>)?;
            let toggle_session = MenuItem::with_id(app, "toggle-session", "Iniciar o detener escucha continua", true, None::<&str>)?;
            let show = MenuItem::with_id(app, "show", "Abrir panel", true, None::<&str>)?;
            let command = MenuItem::with_id(app, "command", "Nueva tarea", true, None::<&str>)?;
            let settings_item = MenuItem::with_id(app, "settings", "Configuración", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle, &toggle_session, &command, &show, &settings_item, &separator, &quit])?;
            let brand_icon = app_icon_image();
            for label in ["main", "command-bar", "settings"] {
                if let Some(win) = app.get_webview_window(label) {
                    let _ = win.set_icon(brand_icon.clone());
                }
            }
            TrayIconBuilder::with_id("aresdive-tray")
                .icon(brand_icon)
                .tooltip("AresDive")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_tray_window(app, "show"),
                    "toggle-bar" => { let _ = toggle_command_bar(app); }
                    "toggle-session" => {
                        let _ = show_command_bar(app.clone());
                        if let Some(bar) = app.get_webview_window("command-bar") {
                            let _ = bar.emit("voice:session", "toggle");
                        }
                    }
                    "settings" => { let _ = settings::show_settings(app.clone(), None); }
                    "command" => { let _ = show_command_bar(app.clone()); }
                    "quit" => exit_from_tray(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        let app = tray.app_handle();
                        if settings::load_preferences(app.clone()).unwrap_or_default().tray_left_click == "open-panel" {
                            show_tray_window(app, "show");
                        } else {
                            let _ = toggle_command_bar(app);
                        }
                    }
                })
                .build(app)?;
            if settings::load_preferences(app.handle().clone())
                .map(|p| p.tray_monitor)
                .unwrap_or(false)
            {
                set_tray_monitor(app.handle().clone(), true);
            }
            {
                let (tx, rx) = std::sync::mpsc::sync_channel::<()>(2);
                stop_hook::set_session_stop_notifier(tx);
                let stop_handle = app.handle().clone();
                std::thread::spawn(move || {
                    while rx.recv().is_ok() {
                        if let Some(bar) = stop_handle.get_webview_window("command-bar") {
                            let _ = bar.emit("voice:session", "stop");
                        }
                    }
                });
            }
            // Stop an active listening session when the workstation desktop locks.
            {
                let lock_handle = app.handle().clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(Duration::from_secs(2));
                    if !SESSION_ACTIVE.load(Ordering::SeqCst) {
                        continue;
                    }
                    let locked = unsafe {
                        use windows::Win32::System::StationsAndDesktops::{
                            CloseDesktop, OpenInputDesktop, DESKTOP_ACCESS_FLAGS,
                            DESKTOP_CONTROL_FLAGS,
                        };
                        match OpenInputDesktop(
                            DESKTOP_CONTROL_FLAGS(0),
                            false,
                            DESKTOP_ACCESS_FLAGS(0x0001),
                        ) {
                            Ok(h) => {
                                let _ = CloseDesktop(h);
                                false
                            }
                            Err(_) => true,
                        }
                    };
                    if locked {
                        SESSION_ACTIVE.store(false, Ordering::SeqCst);
                        if let Some(bar) = lock_handle.get_webview_window("command-bar") {
                            let _ = bar.emit("voice:session", "lock");
                        }
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "command-bar" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                    for label in ["notice", "actions"] {
                        if let Some(aux) = window.app_handle().get_webview_window(label) { let _ = aux.hide(); }
                    }
                }
                if let WindowEvent::Destroyed = event {
                    let app = window.app_handle().clone();
                    let _ = window.run_on_main_thread(move || {
                        if app.get_webview_window("command-bar").is_none() {
                            if let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "command-bar") {
                                if let Ok(builder) = tauri::WebviewWindowBuilder::from_config(&app, cfg) {
                                    let _ = builder.build();
                                }
                            }
                        }
                    });
                }
                if let WindowEvent::Moved(position) = event {
                    align_notice(window.app_handle());
                    dock::remember_bar_position(position.x, position.y);
                }
            }
            if window.label() == "main" || window.label() == "settings" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    if window.label() == "settings" { let _ = settings::hide_settings(window.app_handle().clone()); }
                    else { let _ = window.hide(); }
                }
            }
        })
        .manage(Session::default())
        .manage(brain_ipc::BrainProcess::default())
        .manage(privacy::SessionEgress::default())
        .manage(telemetry::TelemetryState::default())
        .manage(install::InstallState::default())
        .invoke_handler(tauri::generate_handler![
            whisper::install_whisper,
            whisper::whisper_status,
            whisper::delete_whisper_model,
            install::install_status,
            install::cancel_install,
            local_agents::detect_local_agents,
            providers::open_provider_portal,
            providers::list_providers,
            providers::voice_ready,
            providers::transcribe_audio,
            providers::test_speech_connection,
            providers::has_provider_key,
            providers::save_provider_key,
            providers::delete_provider_key,
            providers::list_provider_models,
            providers::test_provider_connection,
            providers::synthesize_speech,
            privacy::privacy_summary,
            privacy::grant_provider_consent,
            privacy::revoke_provider_consent,
            history::load_history,
            history::clear_history,
            dictate::handle_dictation,
            app_context::active_app_context,
            desktop::install_ollama,
            edit_shortcut,
            shortcut_status,
            accelerators::accelerator_sample,
            desktop::audio_outputs,
            desktop::installed_voices,
            desktop::set_audio_ducking,
            desktop::open_app_link,
            desktop::check_updates,
            desktop::speak,
            desktop::stop_speech,
            settings::system_sample,
            settings::system_info,
            settings::process_sample,
            telemetry::telemetry_snapshot,
            telemetry::set_perf_streaming,
            settings::load_preferences,
            settings::save_preferences,
            settings::preview_appearance,
            settings::show_settings,
            settings::toggle_settings,
            settings::hide_settings,
            settings::resize_settings,
            toggle_pause,
            clear_annotations,
            report_phase,
            start_task,
            stop_task,
            confirm_action,
            inspect_foreground,
            capture_foreground,
            cancel_inspection,
            stop_shortcut_available,
            confirmation::confirmation_visibility,
            confirmation::confirmation_ready,
            actions::actions_update,
            actions::actions_ready,
            actions::actions_request,
            actions::actions_resize,
            actions::actions_take_requests,
            actions::actions_visibility,
            quit_app,
            notice::show_notice,
            notice::dismiss_notice,
            notice::notice_ready,
            notice::notice_action,
            hide_command_bar,
            show_dashboard,
            show_command_bar,
            command_bar_ready,
            resize_command_bar
        ])
        .build(tauri::generate_context!())
        .expect("error al iniciar AresDive")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                TRAY_MONITOR_ACTIVE.store(false, Ordering::SeqCst);
                desktop::restore_audio_ducking();
                app.state::<brain_ipc::BrainProcess>().shutdown();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_target_ignores_references_in_user_text() {
        assert_eq!(extract_element_index("type #31 \"hola\""), Some(31));
        assert_eq!(extract_element_index("type \"orden #42 de hoy\""), None);
        assert_eq!(extract_element_index("say \"pulsa #3 ahora\""), None);
        assert_eq!(extract_click_point("click -120 50 right"), Some((-120, 50)));
        assert_eq!(extract_click_point("press #1"), None);
    }

    #[test]
    fn command_bar_height_stays_compact_for_every_state() {
        for width in [0, 390, 480, 560, u32::MAX] {
            for listening in [false, true] {
                for bubble in [false, true] {
                    let (w, h) = command_bar_size(width, listening, bubble);
                    assert!(h <= 56 && w <= 560);
                }
            }
        }
    }

    #[test]
    fn tray_toggle_collapses_bar_and_restores_bubble_or_hidden_bar() {
        assert!(should_collapse_bar(true, false));
        assert!(!should_collapse_bar(true, true));
        assert!(!should_collapse_bar(false, false));
        assert!(!should_collapse_bar(false, true));
    }

    #[test]
    fn tray_actions_open_the_expected_windows() {
        assert_eq!(tray_window_label("show"), Some("main"));
        assert_eq!(tray_window_label("command"), Some("command-bar"));
        assert_eq!(tray_window_label("unknown"), None);
    }

    #[test]
    fn app_icon_uses_real_bundled_brand_png() {
        let (rgba, width, height) = app_icon_rgba();
        assert_eq!(width, 128);
        assert_eq!(height, 128);
        assert_eq!(rgba.len(), 128 * 128 * 4);
        // Must contain the AresDive red emblem, not the old blue placeholder square.
        assert!(rgba.chunks_exact(4).any(|px| px[0] > 160 && px[1] < 80 && px[2] < 80 && px[3] > 200));
        assert!(!rgba.chunks_exact(4).any(|px| px == [31, 98, 220, 255]));
    }

    #[test]
    fn confirmation_is_bound_to_the_current_request_and_single_use() {
        let mut pending = Some("current".to_string());
        assert!(confirmation_reply(&mut pending, "stale", true).is_none());
        assert_eq!(pending.as_deref(), Some("current"));
        let reply = confirmation_reply(&mut pending, "current", true).unwrap();
        assert_eq!(reply["request_id"], "current");
        assert_eq!(reply["accepted"], true);
        assert!(confirmation_reply(&mut pending, "current", true).is_none());
    }

    #[test]
    fn commands_must_match_the_active_target_and_observation() {
        let mut command =
            json!({"target":{"device":"local-win", "app":null, "window":null}, "frame_epoch":0});
        assert!(matches_task_target(&command, "local-win", 0));
        command["frame_epoch"] = json!(1);
        assert!(!matches_task_target(&command, "local-win", 0));
        command["frame_epoch"] = json!(0);
        command["target"]["window"] = json!("otro");
        assert!(!matches_task_target(&command, "local-win", 0));
        command["target"]["window"] = Value::Null;
        command["target"]["device"] = json!("otro");
        assert!(!matches_task_target(&command, "local-win", 0));
    }
    #[test]
    fn confirmation_matches_exact_command_and_is_not_transferable() {
        let target = json!({"device":"local-win", "app":null, "window":null});
        let approved = json!({"task":"t1", "target":target, "action":"click 1 2"});
        let mut command = json!({"task":"t1", "target":approved["target"], "line":"click 1 2"});
        assert!(matches_approval(&command, &approved));
        command["line"] = json!("click 1 3");
        assert!(!matches_approval(&command, &approved));
        command["line"] = json!("click 1 2");
        command["task"] = json!("other");
        assert!(!matches_approval(&command, &approved));
        assert!(is_informational("done \"ok\""));
        assert!(!is_informational("click 1 2"));
        assert!(!is_informational("run_program x"));
    }
    #[test]
    fn envelopes_are_versioned_and_distinct() {
        let first = envelope("hello");
        let second = envelope("hello");
        assert_eq!(first["v"], 1);
        assert_ne!(first["id"], second["id"]);
    }

    #[test]
    fn pointer_layer_capability_has_no_command_permissions() {
        let raw = include_str!("../capabilities/pointer-layer.json");
        let parsed: Value = serde_json::from_str(raw).expect("capability JSON válido");
        let perms = parsed["permissions"].as_array().expect("lista permissions");
        for perm in perms {
            let s = perm.as_str().unwrap_or_default();
            assert!(
                !s.starts_with("allow-"),
                "la capa visual no debe tener comandos de la app: {s}"
            );
        }
    }

    #[test]
    fn notice_capability_only_allows_notice_commands() {
        let parsed: Value = serde_json::from_str(include_str!("../capabilities/notice.json")).unwrap();
        let commands: Vec<_> = parsed["permissions"].as_array().unwrap().iter()
            .filter_map(Value::as_str).filter(|s| s.starts_with("allow-")).collect();
        assert_eq!(commands, ["allow-notice-ready", "allow-notice-action"]);
    }

    #[test]
    fn actions_capability_is_limited_to_the_bridge() {
        let parsed: Value = serde_json::from_str(include_str!("../capabilities/actions.json")).unwrap();
        let commands: Vec<_> = parsed["permissions"].as_array().unwrap().iter()
            .filter_map(Value::as_str).filter(|s| s.starts_with("allow-")).collect();
        assert_eq!(commands, ["allow-actions-ready", "allow-actions-request", "allow-actions-resize"]);
    }

    #[test]
    fn phase_hub_maps_all_lifecycle_events() {
        assert_eq!(
            phase_for_event(&json!({"type":"state","state":"thinking"})).map(|v| v.0),
            Some("interpreting")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"state","state":"listening"})).map(|v| v.0),
            Some("listening")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"command","line":"say \"hola\""})).map(|v| v.0),
            Some("proposing")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"confirm_request"})).map(|v| v.0),
            Some("awaiting_confirmation")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"action-start"})).map(|v| v.0),
            Some("acting")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"action-result","ok":true})).map(|v| v.0),
            Some("verifying")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"state","state":"done"})).map(|v| v.0),
            Some("done")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"stopped"})).map(|v| v.0),
            Some("stopped")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"client_error","message":"x"})).map(|v| v.0),
            Some("error")
        );
    }
}

static EDITING_KEY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[tauri::command]
fn edit_shortcut(active: bool) {
    EDITING_KEY.store(active, Ordering::Relaxed);
}
fn toggle_pause_inner<R: Runtime>(app: &tauri::AppHandle<R>) -> bool {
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
fn toggle_pause(app: tauri::AppHandle) -> bool {
    toggle_pause_inner(&app)
}

#[tauri::command]
fn shortcut_status(app: tauri::AppHandle) -> bool {
    app.state::<KeyBindings>()
        .0
        .lock()
        .is_ok_and(|v| v.0.len() == 8)
}
#[derive(Default)]
struct KeyBindings(std::sync::Mutex<(Vec<Shortcut>, bool)>);
fn parse_keys(p: &settings::Preferences) -> Result<Vec<Shortcut>, String> {
    let mut keys = vec![];
    for raw in [
        &p.talk_key,
        &p.bar_key,
        &p.settings_key,
        &p.confirm_key,
        &p.mode_key,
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
fn friendly_shortcut_label(raw: &str) -> String {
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

fn bind_keys(app: &tauri::AppHandle, p: &settings::Preferences) -> Result<Vec<String>, String> {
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
#[test]
fn desktop_keys() {
    let mut p = settings::Preferences::default();
    assert_eq!(parse_keys(&p).unwrap().len(), 8);
    p.bar_key = p.talk_key.clone();
    assert!(parse_keys(&p).is_err());
}
#[test]
fn desktop_tray_graph_dimensions() {
    let rgba = tray_graph_rgba(&[10.0, 45.0, 75.0, 95.0]);
    assert_eq!(rgba.len(), 16 * 16 * 4);
}
