#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod accelerators;
mod binding;
mod capture;
mod desktop;
mod executor;
mod input;
mod notifications;
mod observe;
mod providers;
mod redact;
mod settings;
mod stop_hook;
mod whisper;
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
use tungstenite::{client::IntoClientRequest, connect, Message};

#[derive(Debug)]
enum Control {
    Stop,
    Confirm(String, bool),
}
#[derive(Default)]
struct Session(Mutex<Option<mpsc::Sender<Control>>>);
static START: OnceLock<Instant> = OnceLock::new();
static IDS: AtomicU64 = AtomicU64::new(1);
static CANCELLED: AtomicBool = AtomicBool::new(false);
static INSPECTING: AtomicBool = AtomicBool::new(false);
static INSPECT_CANCELLED: AtomicBool = AtomicBool::new(false);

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
    input::validate_command(line).is_ok()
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
fn notify<R: Runtime>(app: &tauri::AppHandle<R>, event: Value) {
    let _ = app.emit("brain-event", &event);
    let kind = event["type"].as_str().unwrap_or_default();
    if let Ok(prefs) = settings::load_preferences(app.clone()) {
        let done = kind == "state" && event["state"] == "done";
        let failed = kind == "client_error" || kind == "error";
        if prefs.notifications && ((done && prefs.notify_completion) || failed) {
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
    let active = kind == "select-window"
        || kind == "confirm_request"
        || (kind == "state" && event["state"] == "thinking");
    let terminal = kind == "stopped"
        || kind == "client_error"
        || kind == "error"
        || (kind == "state" && event["state"] == "done");
    if active {
        if let Some(overlay) = app.get_webview_window("overlay") {
            if overlay.is_visible().ok() == Some(false) {
                let _ = overlay.show();
            }
        }
    } else if terminal {
        if let Some(overlay) = app.get_webview_window("overlay") {
            let _ = overlay.hide();
        }
    }
}

fn tray_icon_rgba() -> Vec<u8> {
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for y in 0..16usize {
        for x in 0..16usize {
            let inset = y < 2 || y > 13 || x < 2 || x > 13;
            let blue = !inset;
            let pixel = (y * 16 + x) * 4;
            rgba[pixel..pixel + 4].copy_from_slice(if blue {
                &[31, 98, 220, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    rgba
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
    let token = std::env::var("ARESDIVE_TOKEN")
        .map_err(|_| "Configura ARESDIVE_TOKEN antes de abrir AresDive.".to_string())?;
    if token.is_empty() {
        return Err("ARESDIVE_TOKEN está vacío.".into());
    }
    let profile = settings::load_preferences(app.clone())?;
    let provider_config = providers::configuration(&profile)?;
    let (tx, rx) = mpsc::channel();
    let mut slot = state.0.lock().map_err(|_| "Error de sesión")?;
    if slot.is_some() {
        return Err("Ya hay una tarea activa.".into());
    }
    stop_hook::clear();
    CANCELLED.store(false, Ordering::SeqCst);
    *slot = Some(tx);
    drop(slot);
    std::thread::spawn(move || {
        let observation = if observe_window.unwrap_or(false) {
            notify(&app, json!({"type":"select-window","seconds":8}));
            let selection_deadline = Instant::now() + Duration::from_secs(8);
            while Instant::now() < selection_deadline {
                if CANCELLED.load(Ordering::SeqCst) || stop_hook::is_stopped() {
                    notify(&app, json!({"type":"stopped"}));
                    if let Ok(mut slot) = app.state::<Session>().0.lock() {
                        *slot = None;
                    }
                    return;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            let hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
            if let Err(reason) = settings::verify_excluded(&app, hwnd) {
                notify(&app, json!({"type":"client_error","message":reason}));
                if let Ok(mut slot) = app.state::<Session>().0.lock() {
                    *slot = None;
                }
                return;
            }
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
                        .map(
                            |e| json!({"id": e.id, "name": e.name, "control_type": e.control_type}),
                        )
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
        if let Err(reason) = run_session(
            &app,
            &token,
            &text,
            rx,
            observation,
            real_mode,
            drive_mode,
            provider_config,
            "ws://127.0.0.1:8765/ws",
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
    )>,
    real_mode: bool,
    drive_mode: bool,
    provider_config: Value,
    endpoint: &str,
) -> Result<(), String> {
    let mut request = endpoint
        .into_client_request()
        .map_err(|e| format!("Conexión: {e}"))?;
    request.headers_mut().insert(
        "Authorization",
        format!("Bearer {token}")
            .parse()
            .map_err(|_| "Token inválido")?,
    );
    let (mut socket, _) = connect(request).map_err(|_| "No se pudo conectar al cerebro local. Comprueba que esté iniciado y que el token coincida.".to_string())?;
    if let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_mut() {
        stream
            .set_read_timeout(Some(Duration::from_millis(200)))
            .map_err(|e| e.to_string())?;
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
    }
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
    let expected_target = if real_mode {
        let (_, _, _, _, application, window) = observation.as_ref().ok_or("Falta observación.")?;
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
            let _ = send(&mut socket, &envelope("stop"));
            let _ = socket.close(None);
            notify(app, json!({"type":"stopped"}));
            return Ok(());
        }
        while let Ok(control) = rx.try_recv() {
            match control {
                Control::Stop => {
                    let _ = send(&mut socket, &envelope("stop"));
                    let _ = socket.close(None);
                    notify(app, json!({"type":"stopped"}));
                    return Ok(());
                }
                Control::Confirm(request_id, accepted) => {
                    let valid = accepted
                        && approval_deadline.is_some_and(|deadline| Instant::now() < deadline);
                    if valid && drive_mode {
                        if let Some((target, _, _, _, _, _)) = observation.as_ref() {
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
                if let Some((target, elements, epoch, _, _, _)) = &observation {
                    target.verify().map_err(str::to_string)?;
                    task["frame_epoch"] = json!(epoch);
                    task["observation"] = json!(elements);
                }
                send(&mut socket, &task)?;
            }
            Some("command") => {
                let epoch = observation
                    .as_ref()
                    .map_or(0, |(_, _, epoch, _, _, _)| *epoch);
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
                } else if !is_informational(line) {
                    return Err("Comando rechazado: falta aprobación local.".into());
                }
                notify(app, value.clone());
                let id = value["id"].as_str().ok_or("Comando sin identificador")?;
                let started = Instant::now();
                if real_mode && !is_informational(line) {
                    notify(app, json!({"type":"action-start", "line":line}));
                }
                let execution = if real_mode && !is_informational(line) {
                    let binding = snapshot.as_ref().ok_or("Falta contexto de tarea.")?;
                    binding::execute_approved(binding, &value, &mut approval, drive_mode, || {
                        CANCELLED.load(Ordering::SeqCst)
                            || stop_hook::is_stopped()
                            || stop_hook::take_human_input()
                    })
                } else {
                    approval.take();
                    Ok(())
                };
                let mut result = envelope("command_result");
                result["cmd_id"] = json!(id);
                result["ok"] = json!(execution.is_ok());
                result["app_response_ms"] = json!(started.elapsed().as_secs_f64() * 1000.0);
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
                pending = Some(
                    value["id"]
                        .as_str()
                        .ok_or("Confirmación inválida")?
                        .to_string(),
                );
                notify(app, value);
            }
            Some("state") if value["state"] == "thinking" && real_mode => {
                if snapshot.is_some() {
                    return Err("Estado de tarea duplicado.".into());
                }
                let task_id = value["task"]
                    .as_str()
                    .ok_or("Falta identificador de tarea")?;
                let (target, _, epoch, elements, app_name, window) =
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
) -> Result<(), String> {
    let guard = state.0.lock().map_err(|_| "Error de sesión")?;
    let sender = guard.as_ref().ok_or("No hay una tarea activa")?;
    sender
        .send(Control::Confirm(request_id, accepted))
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
    let window = app
        .get_webview_window("command-bar")
        .ok_or_else(|| "No se encontró la barra de comandos.".to_string())?;
    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())?;
    window
        .emit("command-bar:show", ())
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn command_bar_ready(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("command-bar")
        .ok_or("Barra no disponible")?;
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let size = window.outer_size().map_err(|e| e.to_string())?;
        let x = monitor.position().x + (monitor.size().width as i32 - size.width as i32) / 2;
        let y = monitor.position().y + (32.0 * monitor.scale_factor()) as i32;
        window
            .set_position(tauri::PhysicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
    }
    if settings::load_preferences(app.clone())
        .unwrap_or_default()
        .tray_start
    {
        return Ok(());
    }
    show_command_bar(app)
}

#[tauri::command]
fn resize_command_bar(
    app: tauri::AppHandle,
    expanded: bool,
    listening: bool,
) -> Result<(), String> {
    let preferred = settings::load_preferences(app.clone())
        .unwrap_or_default()
        .bar_width;
    let width = if expanded {
        preferred.max(390)
    } else if listening {
        preferred
    } else {
        match preferred {
            480 => 300,
            560 => 350,
            _ => 240,
        }
    };
    let height = if expanded { 440 } else { 54 };
    app.get_webview_window("command-bar")
        .ok_or("Barra no disponible")?
        .set_size(tauri::LogicalSize::new(width, height))
        .map_err(|e| e.to_string())
}

fn main() {
    if std::env::args_os().any(|arg| arg == "--aresdive-uia-worker") {
        executor::worker_main();
        return;
    }
    stop_hook::start();
    tauri::Builder::default()
        .manage(KeyBindings::default())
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
                    match keys.0.iter().position(|k| k == shortcut) {
                        Some(0) => {
                            if pressed {
                                let _ = show_command_bar(app.clone());
                            }
                            if let Some(bar) = app.get_webview_window("command-bar") {
                                if keys.1 {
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
                        Some(1) if pressed => {}
                        _ => return,
                    }
                    if let Some(window) = app.get_webview_window("command-bar") {
                        if window.is_visible().unwrap_or(false) {
                            let _ = window.emit("command-bar:hide", ());
                        } else if window.show().is_ok() {
                            let _ = window.set_focus();
                            let _ = window.emit("command-bar:show", ());
                        }
                    }
                })
                .build(),
        )
        .setup(move |app| {
            if let Ok(prefs) = settings::load_preferences(app.handle().clone()) {
                if let Err(e) = settings::set_process_priority(&prefs.process_priority) {
                    eprintln!("{e}");
                }
                if let Some(bar) = app.get_webview_window("command-bar") {
                    let _ = bar.set_always_on_top(prefs.always_on_top);
                    let _ = bar.set_size(tauri::LogicalSize::new(240, 54));
                }
                if let Err(e) = bind_keys(app.handle(), &prefs) {
                    eprintln!("{e}");
                }
            }
            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.set_ignore_cursor_events(true);
                if let Ok(hwnd) = overlay.hwnd() {
                    let _ = unsafe {
                        windows::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity(
                            hwnd,
                            windows::Win32::UI::WindowsAndMessaging::WDA_EXCLUDEFROMCAPTURE,
                        )
                    };
                }
            }
            let show = MenuItem::with_id(app, "show", "Abrir AresDive", true, None::<&str>)?;
            let command = MenuItem::with_id(app, "command", "Nueva tarea", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &command, &separator, &quit])?;
            TrayIconBuilder::with_id("aresdive-tray")
                .icon(Image::new_owned(tray_icon_rgba(), 16, 16))
                .tooltip("AresDive")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_tray_window(app, "show"),
                    "command" => {
                        show_tray_window(app, "command");
                        let _ = app.emit("command-bar:show", ());
                    }
                    "quit" => app.exit(0),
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
                        show_tray_window(tray.app_handle(), "show");
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "settings" && matches!(event, WindowEvent::Focused(false)) {
                let settings = window.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    if settings.is_visible().unwrap_or(false)
                        && !settings.is_focused().unwrap_or(false)
                    {
                        let _ = settings.hide();
                    }
                });
            }
            if window.label() == "main" || window.label() == "settings" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .manage(Session::default())
        .invoke_handler(tauri::generate_handler![
            whisper::install_whisper,
            whisper::whisper_status,
            providers::open_provider_portal,
            providers::voice_ready,
            providers::transcribe_audio,
            providers::test_speech_connection,
            providers::has_provider_key,
            providers::save_provider_key,
            providers::delete_provider_key,
            providers::list_provider_models,
            providers::test_provider_connection,
            desktop::install_ollama,
            edit_shortcut,
            shortcut_status,
            accelerators::accelerator_sample,
            desktop::audio_outputs,
            desktop::installed_voices,
            desktop::speak,
            desktop::stop_speech,
            settings::system_sample,
            settings::process_sample,
            settings::load_preferences,
            settings::save_preferences,
            settings::show_settings,
            settings::toggle_settings,
            settings::hide_settings,
            start_task,
            stop_task,
            confirm_action,
            inspect_foreground,
            capture_foreground,
            cancel_inspection,
            stop_shortcut_available,
            hide_command_bar,
            show_dashboard,
            show_command_bar,
            command_bar_ready,
            resize_command_bar
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar AresDive");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_actions_open_the_expected_windows() {
        assert_eq!(tray_window_label("show"), Some("main"));
        assert_eq!(tray_window_label("command"), Some("command-bar"));
        assert_eq!(tray_window_label("unknown"), None);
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
}

static EDITING_KEY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[tauri::command]
fn edit_shortcut(active: bool) {
    EDITING_KEY.store(active, Ordering::Relaxed);
}
#[tauri::command]
fn shortcut_status(app: tauri::AppHandle) -> bool {
    app.state::<KeyBindings>()
        .0
        .lock()
        .is_ok_and(|v| v.0.len() == 5)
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
fn bind_keys(app: &tauri::AppHandle, p: &settings::Preferences) -> Result<(), String> {
    let next = parse_keys(p)?;
    let state = app.state::<KeyBindings>();
    let mut current = state.0.lock().map_err(|_| "Atajos bloqueados")?;
    let manager = app.global_shortcut();
    let mut added = vec![];
    for &key in next.iter().filter(|k| !current.0.contains(k)) {
        if manager.register(key).is_err() {
            for new in added {
                let _ = manager.unregister(new);
            }
            return Err(format!("Atajo no disponible en Windows: {key}"));
        }
        added.push(key);
    }
    for &old in current.0.iter().filter(|k| !next.contains(k)) {
        let _ = manager.unregister(old);
    }
    *current = (next, p.hold);
    Ok(())
}
#[test]
fn desktop_keys() {
    let mut p = settings::Preferences::default();
    assert_eq!(parse_keys(&p).unwrap().len(), 5);
    p.bar_key = p.talk_key.clone();
    assert!(parse_keys(&p).is_err());
}
