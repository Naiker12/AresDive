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
    open::is_launch(line) || crate::create_file::parse(line).is_ok() || input::validate_command(line).is_ok()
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

#[tauri::command]
pub(crate) fn start_task(
    app: tauri::AppHandle,
    state: tauri::State<'_, Session>,
    text: String,
    observe_window: Option<bool>,
    real_mode: Option<bool>,
    drive_mode: Option<bool>,
    live_consent: Option<bool>,
    live_voice: Option<bool>,
) -> Result<(), String> {
    if text.trim().is_empty() || text.chars().count() > 4096 {
        return Err("Escribe una tarea de hasta 4096 caracteres.".into());
    }
    let drive_mode = drive_mode.unwrap_or(false);
    let real_mode = real_mode.unwrap_or(false) || drive_mode;
    if real_mode && (!observe_window.unwrap_or(false) || !stop_hook::available()) {
        return Err("El modo real requiere una ventana y parada global disponible.".into());
    }
    let desktop = real_mode
        .then(|| desktop_control::reserve(&app))
        .transpose()?;
    let profile = settings::load_preferences(app.clone())?;
    privacy::ensure_consent(&app, &profile.provider, &profile.endpoint)?;
    let live = live_consent.unwrap_or(false);
    if live && (!drive_mode || !profile.send_screenshots) {
        return Err("En vivo requiere activar el envío de capturas en Privacidad.".into());
    }
    if live {
        live_client::provider(&profile.provider)?;
    }
    let path = if live { "live" } else { "ws" };
    let (endpoint, token) = app
        .state::<brain_ipc::BrainProcess>()
        .endpoint_and_token(path)?;
    let mut provider_config = if live {
        providers::configuration(&profile)?
    } else {
        providers::configuration_with_fallback(&app, &profile)?
    };
    if live {
        provider_config["live_voice"] = json!(live_voice.unwrap_or(false));
    }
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
    gestures::suspend();
    *slot = Some(tx);
    drop(slot);
    std::thread::spawn(move || {
        let _desktop = desktop;
        let observation = if observe_window.unwrap_or(false) {
            let external_fg = || {
                let candidate =
                    unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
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
            let hwnd = if let Some(active) = external_fg().or_else(dictate::previous_external_hwnd)
            {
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
                    notify(
                        &app,
                        json!({"type":"client_error", "message":"No se seleccionó una ventana externa. Activa la aplicación y reintenta."}),
                    );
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
                    let rects: std::collections::HashMap<
                        u32,
                        (observe::ElementRect, Option<String>),
                    > = observation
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
        app.state::<privacy::SessionEgress>().record_task(
            &provider_name,
            provider_is_local,
            control_count,
        );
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
    if preview.data_url.len() > 2_000_000 || !preview.data_url.starts_with("data:image/jpeg;base64,")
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

pub(crate) fn run_session<R: Runtime>(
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
    let mut created_files = std::collections::HashMap::<String, (std::path::PathBuf, String)>::new();
    let mut note: Option<std::path::PathBuf> = None;
    let live = endpoint.ends_with("/live");
    let voice = live && provider_config["live_voice"] == true;
    let mut microphone: Option<live_client::Microphone> = None;
    let mut socket = brain_ipc::connect_and_auth(
        endpoint,
        token,
        Duration::from_millis(if voice { 40 } else { 200 }),
    )?;
    let mut started = false;
    let mut pending: Option<String> = None;
    let mut pending_details: Option<Value> = None;
    let mut approval: Option<Value> = None;
    let mut approval_deadline: Option<Instant> = None;
    let mut snapshot: Option<binding::Snapshot> = None;
    let mut frame_map = observation.as_ref().map(|(t, _, _, _, _, _, _)| crate::frame_map::FrameMap::for_window(t.hwnd, 1280)).transpose()?;
    let mut last_frame_sig: Option<[u8; capture::THUMB_SIDE * capture::THUMB_SIDE]> = None;
    let mut expected_target = if real_mode {
        let (_, _, _, _, application, window, _) =
            observation.as_ref().ok_or("Falta observación.")?;
        json!({"device":"local-win", "app":application, "window":window})
    } else {
        json!({"device":"local-win", "app":null, "window":null})
    };
    let ready_deadline = Instant::now() + Duration::from_secs(30);
    let mut next_frame = Instant::now();
    let mut first_frame = true;
    if live {
        let epoch = observation.as_ref().ok_or("Falta ventana para En vivo.")?.2;
        let start = live_client::start(&provider_config, text, &expected_target, epoch)?;
        send(&mut socket, &start)?;
    } else {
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
    }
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
            if let Some(mic) = &microphone {
                mic.drain(&mut socket, false)?;
            }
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
        if live && !started && Instant::now() >= ready_deadline {
            return Err("El proveedor no inició En vivo en 30 segundos.".into());
        }
        if live
            && started
            && pending.is_none()
            && approval.is_none()
            && Instant::now() >= next_frame
        {
            let prefs = settings::load_preferences(app.clone())?;
            if !prefs.send_screenshots
                || prefs.provider != provider_config["provider"].as_str().unwrap_or_default()
                || prefs.endpoint != provider_config["endpoint"].as_str().unwrap_or_default()
                || !app
                    .get_webview_window("command-bar")
                    .is_some_and(|w| w.is_visible().unwrap_or(false))
            {
                return Err(
                    "En vivo se detuvo al cambiar el permiso, el proveedor o la barra.".into(),
                );
            }
            privacy::ensure_consent(app, &prefs.provider, &prefs.endpoint)?;
            let target = &observation.as_ref().ok_or("Falta ventana.")?.0;
            target.verify().map_err(str::to_string)?;
            if let Some(shot) = maybe_capture_screenshot(app, target, &mut last_frame_sig, &mut frame_map) {
                if CANCELLED.load(Ordering::SeqCst)
                    || stop_hook::is_stopped()
                    || stop_hook::take_human_input()
                    || PAUSED.load(Ordering::SeqCst)
                {
                    continue;
                }
                send(&mut socket, &json!({"type":"frame","data_url":shot}))?;
                if first_frame {
                    send(&mut socket, &json!({"type":"intent","text":text}))?;
                    first_frame = false;
                    if voice {
                        let task = &snapshot.as_ref().ok_or("No hay sesión activa.")?.task;
                        microphone = Some(live_client::Microphone::begin(task)?);
                        app.emit_to("command-bar", "live:ready", task)
                            .map_err(|_| "No se pudo iniciar el micrófono.")?;
                        if let Some(egress) = app.try_state::<privacy::SessionEgress>() {
                            egress.record_audio(&prefs.provider, false);
                        }
                    }
                }
            } else if first_frame {
                return Err(
                    "No se pudo compartir la ventana. Comprueba que admite capturas.".into(),
                );
            }
            next_frame = Instant::now() + Duration::from_secs(1);
        }
        if let Some(mic) = &microphone {
            let visible = app
                .get_webview_window("command-bar")
                .is_some_and(|w| w.is_visible().unwrap_or(false));
            if !visible {
                return Err("La barra se cerró. Audio detenido.".into());
            }
            mic.drain(&mut socket, pending.is_none() && approval.is_none())?;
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
        let mut value: Value =
            serde_json::from_str(message.to_text().map_err(|_| "Mensaje inválido")?)
                .map_err(|_| "Mensaje inválido")?;
        if live {
            match value["type"].as_str() {
                Some("live_ready") if !started => {
                    started = true;
                    value = json!({"v":1,"type":"state","state":"thinking","task":value["task"]});
                }
                Some("live_transcript" | "live_action_blocked") => {
                    notify(app, value);
                    continue;
                }
                Some("live_interrupted") if value["reason"] == "user_stop" => {
                    notify(app, json!({"type":"stopped"}));
                    return Ok(());
                }
                Some("live_audio") if voice => {
                    if let Some(snap) = &snapshot {
                        if pending.is_none() && value["sample_rate"] == 24000 {
                            let _ = app.emit_to(
                                "command-bar",
                                "live:play",
                                json!({"task":snap.task,"pcm":value["pcm_b64"]}),
                            );
                        }
                    }
                    continue;
                }
                Some("live_interrupted") => {
                    let _ = app.emit_to("command-bar", "live:interrupt", ());
                    continue;
                }
                _ => {}
            }
        }
        if value["v"] != 1 {
            return Err("Versión del protocolo incompatible.".into());
        }
        match value["type"].as_str() {
            Some("state") if !live && value["state"] == "idle" && !started => {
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
                        if let Some(shot) =
                            maybe_capture_screenshot(app, target, &mut last_frame_sig, &mut frame_map)
                        {
                            task["screenshot"] = json!(shot);
                        }
                    }
                }
                if let Some(map) = frame_map { map.observation(&mut task["observation"]); }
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
                } else if !is_informational(line) && !(drive_mode && binding::reversible(line)) {
                    return Err("Comando rechazado: falta aprobación local.".into());
                }
                notify(app, value.clone());
                let id = value["id"].as_str().ok_or("Comando sin identificador")?;
                let screen_line = if let Some(map) = frame_map {
                    if let Some((t, _, _, _, _, _, _)) = &observation {
                        if crate::frame_map::FrameMap::for_window(t.hwnd, 1280)? != map {
                            return Err("La ventana cambió de posición o tamaño. Solicita una nueva observación.".into());
                        }
                    }
                    map.command(line)?
                } else { line.to_string() };
                let line = screen_line.as_str();
                let target_rects = observation.as_ref().map(|(_, _, _, _, _, _, r)| r);
                let target_hwnd = observation.as_ref().map(|(t, _, _, _, _, _, _)| t.hwnd);
                // Preserve the pre-action bounds even if the click closes its window.
                let mut visual = if real_mode && !is_informational(line) {
                    emit_agent_target(app, id, "proposed", line, target_rects, target_hwnd)
                } else {
                    None
                };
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
                let execution = if real_mode && matches!(line.split_whitespace().next(),Some("create_file"|"open_file")) {
                    let binding = snapshot.as_ref().ok_or("Falta contexto de tarea.")?;
                    if value["task"].as_str()!=Some(binding.task.as_str()) { return Err("Tarea de archivo incorrecta.".into()); }
                    binding.target.verify().map_err(str::to_string)?;
                    if approval.take().is_none() { return Err("La creación y apertura de archivos exige confirmación.".into()); }
                    let (verb,name,content) = crate::create_file::parse(line)?;
                    let operation = if verb=="create_file" {
                        let content=content.ok_or("Falta contenido.")?;
                        let dir=app.path().document_dir().map_err(|_|"Documentos no disponible.")?.join("AresDive");
                        crate::create_file::create(&dir,&name,&content).map(|path| { created_files.insert(name,(path,content)); })
                    } else if let Some((path,content))=created_files.get(&name) {
                        crate::create_file::open(path,content)
                    } else { Err("Solo se pueden abrir archivos creados en esta tarea.".into()) };
                    operation.map(|_|None).map_err(|_|"No se pudo crear o abrir el archivo de forma segura.")
                } else if real_mode && !is_informational(line) {
                    let binding = snapshot.as_ref().ok_or("Falta contexto de tarea.")?;
                    let _trace =
                        if drive_mode && visual.as_ref().is_some_and(|v| v["click"] == true) {
                            trace_drive_click(app, id)
                        } else {
                            None
                        };
                    let _dodge = if drive_mode
                        && visual.as_ref().is_some_and(|v| v["click"] == true)
                        && pending.is_none()
                    {
                        dodge_bar_for_click(app, line, 36)
                    } else {
                        None
                    };
                    if open::is_launch(line) {
                        note = None;
                        if open::is_notepad(line)
                            && matches!(
                                dictate::match_local_command(text),
                                Some(dictate::LocalCommand::SaveNotepad(_))
                            )
                        {
                            let dir = app
                                .path()
                                .document_dir()
                                .map_err(|_| "Documentos no disponible.")?
                                .join("AresDive");
                            note = Some(dictate::reserve_note(&dir)?);
                        }
                    } else if let Some(path) = &note {
                        let hwnd = windows::Win32::Foundation::HWND(binding.target.hwnd as *mut _);
                        let id = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .ok_or("Nota inválida.")?;
                        if !dictate::title(hwnd).contains(id) {
                            return Err("Cambió el documento de destino.".into());
                        }
                    }
                    let mut screen_command = value.clone();
                    screen_command["line"] = json!(line);
                    let mut screen_approval = approval.take().map(|mut card| { card["action"] = json!(line); card });
                    binding::execute_approved(
                        binding,
                        &screen_command,
                        &mut screen_approval,
                        drive_mode,
                        pointer_speed,
                        note.as_deref(),
                        || {
                            CANCELLED.load(Ordering::SeqCst)
                                || stop_hook::is_stopped()
                                || stop_hook::take_human_input()
                        },
                    )
                } else {
                    approval.take();
                    Ok(None)
                };
                if execution.is_ok() && line.eq_ignore_ascii_case("press CTRL+S") {
                    if let (Some(path), Some(dictate::LocalCommand::SaveNotepad(content))) =
                        (&note, dictate::match_local_command(text))
                    {
                        let until = Instant::now() + Duration::from_secs(3);
                        while !std::fs::read_to_string(path)
                            .is_ok_and(|s| s.trim_start_matches('\u{feff}') == content)
                        {
                            if Instant::now() >= until
                                || CANCELLED.load(Ordering::SeqCst)
                                || stop_hook::is_stopped()
                            {
                                return Err("No se pudo verificar la nota guardada.".into());
                            }
                            std::thread::sleep(Duration::from_millis(50));
                        }
                    }
                }
                if line.starts_with("open_app ") && execution.is_err() {
                    return Err("No se pudo vincular la aplicación solicitada. No se enviarán acciones a la ventana anterior.".into());
                }
                let transfer = execution.as_ref().ok().copied().flatten();
                if let Some(next) = transfer {
                    next.verify().map_err(str::to_string)?;
                    let hwnd = windows::Win32::Foundation::HWND(next.hwnd as *mut _);
                    settings::verify_excluded(app, hwnd)?;
                    stop_hook::watch_process(next.process_id);
                    task_auto_approve = false;
                    next_frame = Instant::now();
                    last_frame_sig = None;
                    frame_map = None;
                }
                if let Some(event) = &mut visual {
                    event["phase"] = json!(if execution.is_ok() {
                        "done"
                    } else {
                        "rejected"
                    });
                    let _ = app.emit("agent-target", &*event);
                }
                let mut result = envelope("command_result");
                result["cmd_id"] = json!(id);
                result["ok"] = json!(execution.is_ok());
                result["app_response_ms"] = json!(started.elapsed().as_secs_f64() * 1000.0);
                // Re-observe target window after a real action succeeds so the brain can
                // run a true multi-step observe -> think -> act -> re-observe loop.
                if execution.is_ok() && real_mode && !is_informational(line) {
                    if let Some(hwnd_val) = transfer.map(|t| t.hwnd).or(target_hwnd) {
                        let request = executor::WorkerRequest::Observe { hwnd: hwnd_val };
                        #[cfg(test)]
                        let refreshed = executor::handle_worker_request(request);
                        #[cfg(not(test))]
                        let refreshed = executor::run_worker(request, || {
                            CANCELLED.load(Ordering::SeqCst) || stop_hook::is_stopped()
                        });
                        let refreshed = match (refreshed, transfer) {
                            (Err(reason), Some(next))
                                if drive_mode
                                    && reason.contains("observación está incompleta")
                                    && !CANCELLED.load(Ordering::SeqCst)
                                    && !stop_hook::is_stopped() =>
                            {
                                // Complex XAML trees can exceed UIA limits. Never reuse the old tree.
                                next.verify().map_err(str::to_string)?;
                                Ok(Some(
                                    json!({"target":next,"application":next.executable().map_err(str::to_string)?,
                                    "observation":{"process_id":next.process_id,"truncated":true,"elements":[]},"mapping":{}}),
                                ))
                            }
                            (other, _) => other,
                        };
                        if let Ok(Some(data)) = refreshed {
                            if let (Ok(new_target), Ok(new_obs), Ok(new_map)) = (
                                serde_json::from_value::<executor::Target>(data["target"].clone()),
                                serde_json::from_value::<observe::Observation>(
                                    data["observation"].clone(),
                                ),
                                serde_json::from_value::<std::collections::HashMap<u32, String>>(
                                    data["mapping"].clone(),
                                ),
                            ) {
                                if let Some(next) = transfer {
                                    next.verify().map_err(str::to_string)?;
                                    if next.hwnd!=new_target.hwnd || next.process_id!=new_target.process_id
                                        || unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }.0 as isize != next.hwnd {
                                        return Err("La ventana recién abierta cambió. Tarea detenida.".into());
                                    }
                                    let app_name = next.executable().map_err(str::to_string)?;
                                    let window = format!("{}:{}", next.process_id, next.hwnd);
                                    expected_target = json!({"device":"local-win","app":app_name,"window":window});
                                    result["new_target"] = expected_target.clone();
                                    let snap =
                                        snapshot.as_mut().ok_or("Falta contexto de tarea.")?;
                                    snap.target = next;
                                    snap.app = app_name;
                                    snap.window = window;
                                }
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
                                            item["rect"] =
                                                json!({"x": r.x, "y": r.y, "w": r.w, "h": r.h});
                                        }
                                        if e.dialog {
                                            item["dialog"] = json!(true);
                                        }
                                        item
                                    })
                                    .collect();
                                let new_rects: std::collections::HashMap<
                                    u32,
                                    (observe::ElementRect, Option<String>),
                                > = new_obs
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
                                let new_epoch = IDS.fetch_add(1, Ordering::Relaxed).max(epoch + 1);
                                result["frame_epoch"] = json!(new_epoch);
                                result["observation"] = json!(new_elements);
                                if !live {
                                    if let Some(shot) = maybe_capture_screenshot(
                                        app,
                                        &new_target,
                                        &mut last_frame_sig,
                                        &mut frame_map,
                                    ) {
                                        result["screenshot"] = json!(shot);
                                    }
                                }
                                if frame_map.is_none() { frame_map = Some(crate::frame_map::FrameMap::for_window(new_target.hwnd, 1280)?); }
                                if let Some(map) = frame_map { map.observation(&mut result["observation"]); }
                                if let Some(snap) = snapshot.as_mut() {
                                    snap.epoch = new_epoch;
                                    snap.elements = new_map.clone();
                                }
                                let app_name =
                                    data["application"].as_str().unwrap_or_default().to_string();
                                let window =
                                    format!("{}:{}", new_target.process_id, new_target.hwnd);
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
                if transfer.is_some() && result["new_target"].is_null() {
                    return Err("No pude observar la nueva ventana. La tarea se detuvo.".into());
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
                    let _ = emit_agent_target(
                        app,
                        &req_id,
                        "confirming",
                        action_line,
                        target_rects,
                        target_hwnd,
                    );
                }
                // If user explicitly opted in to approve safe actions for the remainder of this
                // exact (task, app, window), consume the confirmation immediately.
                if task_auto_approve
                    && value["risk"] == "R1"
                    && !CANCELLED.load(Ordering::SeqCst)
                    && !stop_hook::is_stopped()
                {
                    if let Some(mut reply) =
                        confirmation_reply(&mut Some(req_id.clone()), &req_id, true)
                    {
                        approval = Some(value.clone());
                        approval_deadline = Some(Instant::now() + Duration::from_secs(seconds));
                        reply["ts"] =
                            json!(START.get_or_init(Instant::now).elapsed().as_millis() as u64);
                        send(&mut socket, &reply)?;
                        continue;
                    }
                }
                let anchor = value["action"].as_str().and_then(|line| {
                    let rects = observation.as_ref().map(|(_, _, _, _, _, _, r)| r);
                    let hwnd = observation.as_ref().map(|(t, _, _, _, _, _, _)| t.hwnd);
                    hwnd.and_then(|handle| target_rect(line, rects, Some(handle)))
                        .map(|(rect, _, label)| (req_id.clone(), rect, label))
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
pub(crate) fn stop_task(state: tauri::State<'_, Session>) -> Result<(), String> {
    CANCELLED.store(true, Ordering::SeqCst);
    let guard = state.0.lock().map_err(|_| "Error de sesión")?;
    let sender = guard.as_ref().ok_or("No hay una tarea activa")?;
    sender
        .send(Control::Stop)
        .map_err(|_| "La sesión terminó".into())
}
#[tauri::command]
pub(crate) fn confirm_action(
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
