// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use super::*;

pub(super) fn run() {
    if std::env::args_os().any(|arg| arg == "--aresdive-uia-worker") {
        executor::worker_main();
        return;
    }
    stop_hook::start();
    gestures::watchdog();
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
                            let text = desktop::read_clipboard_text();
                            let _ = show_command_bar(app.clone());
                            if let Some(bar) = app.get_webview_window("command-bar") {
                                let _ = bar.emit("task:clipboard", text);
                            }
                            return;
                        }
                        Some(5) if pressed => {
                            toggle_pause_inner(app);
                            return;
                        }
                        Some(6) if pressed => {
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
            if window.label()=="gesture" && matches!(event,WindowEvent::CloseRequested{..}|WindowEvent::Destroyed) {
                gestures::disable();
            }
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
            if window.label() == "actions" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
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
            gestures::gesture_window,
            gestures::gesture_frame,
            live_client::live_pcm,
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
            context::files::clear_file_index,
            context::memory::load_memory,
            context::memory::delete_memory_entry,
            context::memory::clear_memory,
            dictate::handle_dictation,
            app_context::active_app_context,
            desktop::install_ollama,
            shortcuts::edit_shortcut,
            shortcuts::shortcut_status,
            accelerators::accelerator_sample,
            desktop::audio_outputs,
            desktop::installed_voices,
            desktop::set_audio_ducking,
            desktop::open_app_link,
            updater::check_updates,
            updater::install_update,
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
            shortcuts::toggle_pause,
            windows_ui::clear_annotations,
            windows_ui::report_phase,
            session::start_task,
            session::stop_task,
            session::confirm_action,
            windows_ui::inspect_foreground,
            windows_ui::capture_foreground,
            windows_ui::cancel_inspection,
            windows_ui::stop_shortcut_available,
            confirmation::confirmation_visibility,
            confirmation::confirmation_ready,
            actions::actions_update,
            actions::actions_ready,
            actions::actions_request,
            actions::actions_resize,
            actions::actions_take_requests,
            actions::actions_visibility,
            windows_ui::quit_app,
            notice::show_notice,
            notice::dismiss_notice,
            notice::notice_ready,
            notice::notice_action,
            windows_ui::hide_command_bar,
            windows_ui::show_dashboard,
            windows_ui::show_command_bar,
            windows_ui::command_bar_ready,
            windows_ui::resize_command_bar
        ])
        .build(tauri::generate_context!())
        .expect("error al iniciar AresDive")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                TRAY_MONITOR_ACTIVE.store(false, Ordering::SeqCst);
                gestures::disable();
                desktop::restore_audio_ducking();
                app.state::<brain_ipc::BrainProcess>().shutdown();
            }
        });
}
