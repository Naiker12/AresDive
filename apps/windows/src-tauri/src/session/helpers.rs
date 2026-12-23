// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use super::*;

pub(crate) fn envelope(kind: &str) -> Value {
    json!({"v": 1, "type": kind, "id": format!("win-{}", IDS.fetch_add(1, Ordering::Relaxed)),
        "ts": START.get_or_init(Instant::now).elapsed().as_millis() as u64})
}
#[cfg(test)]
pub(crate) fn matches_task_target(command: &Value, device: &str, epoch: u64) -> bool {
    command.get("target").is_some_and(|target| {
        target.get("device").and_then(Value::as_str) == Some(device)
            && target.get("app").is_none_or(Value::is_null)
            && target.get("window").is_none_or(Value::is_null)
    }) && command.get("frame_epoch").and_then(Value::as_u64) == Some(epoch)
}
pub(crate) fn confirmation_reply(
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
pub(crate) fn is_informational(line: &str) -> bool {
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

pub(crate) fn is_drive_allowed(line: &str) -> bool {
    open::is_launch(line)
        || crate::create_file::parse(line).is_ok()
        || input::validate_command(line).is_ok()
        || crate::context::is_context_command(line)
}

pub(crate) fn matches_approval(command: &Value, approval: &Value) -> bool {
    command.get("line").and_then(Value::as_str).is_some()
        && command.get("line") == approval.get("action")
        && command.get("task").and_then(Value::as_str).is_some()
        && command.get("task") == approval.get("task")
        && command.get("target") == approval.get("target")
}
pub(crate) fn send(
    socket: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    value: &Value,
) -> Result<(), String> {
    socket
        .send(Message::Text(value.to_string().into()))
        .map_err(|e| e.to_string())
}
pub(crate) static SESSION_ACTIVE: AtomicBool = AtomicBool::new(false);

pub(crate) fn emit_phase<R: Runtime>(app: &tauri::AppHandle<R>, phase: &str, detail: Option<&str>) {
    let payload = json!({
        "phase": phase,
        "detail": detail,
        "ts": START.get_or_init(Instant::now).elapsed().as_millis() as u64,
    });
    let _ = app.emit("agent-phase", &payload);
    if let Some(state) = ui_state::from_phase(phase, PAUSED.load(Ordering::SeqCst)) {
        let _ = app.emit(
            "ui:event",
            json!({ "state": state, "phase": phase, "detail": detail, "ts": payload["ts"] }),
        );
    }
}

pub(crate) fn phase_for_event(event: &Value) -> Option<(&'static str, Option<String>)> {
    let kind = event["type"].as_str().unwrap_or_default();
    match kind {
        "select-window" => {
            let secs = event["seconds"].as_u64().unwrap_or(0);
            Some((
                "proposing",
                Some(format!("Selecciona una ventana ({secs} s)")),
            ))
        }
        "confirm_request" => Some(("awaiting_confirmation", None)),
        "command" => Some(("proposing", None)),
        "action-start" => Some(("acting", None)),
        "action-result" => {
            let ok = event["ok"].as_bool().unwrap_or(false);
            Some((
                "verifying",
                Some(if ok { "OK".into() } else { "Falló".into() }),
            ))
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
        "error" | "client_error" => {
            Some(("error", event["message"].as_str().map(|s| s.to_string())))
        }
        _ => None,
    }
}

pub(crate) fn notify<R: Runtime>(app: &tauri::AppHandle<R>, event: Value) {
    let _ = app.emit("brain-event", &event);
    let kind = event["type"].as_str().unwrap_or_default();
    if let Ok(prefs) = settings::load_preferences(app.clone()) {
        let done = kind == "state" && event["state"] == "done";
        let failed = kind == "client_error" || kind == "error";
        let bar_visible = app
            .get_webview_window("command-bar")
            .is_some_and(|bar| bar.is_visible().unwrap_or(false));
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

pub(crate) fn maybe_capture_screenshot<R: Runtime>(
    app: &tauri::AppHandle<R>,
    target: &executor::Target,
    last_sig: &mut Option<[u8; capture::THUMB_SIDE * capture::THUMB_SIDE]>,
    frame_map: &mut Option<crate::frame_map::FrameMap>,
) -> Option<String> {
    let prefs = settings::load_preferences(app.clone()).ok()?;
    if !prefs.send_screenshots {
        return None;
    }
    let hwnd = windows::Win32::Foundation::HWND(target.hwnd as *mut std::ffi::c_void);
    let (preview, sig, map) = match capture::capture_for_model(hwnd, prefs.redact_faces, prefs.redact_text, 1280) {
        Ok(frame) => frame,
        Err(message) => { notify(app, json!({"type":"capture_warning","message":message})); return None; }
    };
    if preview.data_url.len() > 2_000_000 || !(preview.data_url.starts_with("data:image/jpeg;base64,")
        || preview.data_url.starts_with("data:image/png;base64,"))
    {
        notify(app, json!({"type":"capture_warning","message":"Se descartó la captura: supera el tamaño permitido o usa un formato incompatible."}));
        return None;
    }
    if let Some(prev) = last_sig.as_ref() {
        if *frame_map == Some(map) && !capture::frames_differ(prev, &sig, 2) {
            return None;
        }
    }
    *last_sig = Some(sig);
    *frame_map = Some(map);
    emit_capture_indicator(app);
    Some(preview.data_url)
}

