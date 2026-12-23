// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Zero-LLM pure dictation mode and deterministic local voice commands.
use serde::Serialize;
use std::sync::atomic::{AtomicIsize, Ordering};
use tauri::{Emitter, Manager};
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
        Ole::CF_UNICODETEXT,
        Threading::GetCurrentProcessId,
    },
    UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow},
};

const MAX_DICTATION_CHARS: usize = 4096;
static PREV_EXTERNAL_HWND: AtomicIsize = AtomicIsize::new(0);

/// Save the currently focused window if it belongs to another process, so pure dictation
/// can restore focus to the user's cursor after the command bar finishes recording.
pub fn remember_foreground() {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    let self_pid = unsafe { GetCurrentProcessId() };
    if pid != 0 && pid != self_pid {
        PREV_EXTERNAL_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
    }
}

pub fn previous_external_hwnd() -> Option<HWND> {
    let raw = PREV_EXTERNAL_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return None;
    }
    let hwnd = HWND(raw as *mut std::ffi::c_void);
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == unsafe { GetCurrentProcessId() } {
        PREV_EXTERNAL_HWND.store(0, Ordering::SeqCst);
        return None;
    }
    Some(hwnd)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafeApp {
    Notepad,
    Calculator,
    Explorer,
    Browser,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafeSite {
    YouTube,
    Gmail,
    GitHub,
    WhatsApp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafeKey {
    VolumeUp,
    VolumeDown,
    VolumeMute,
    PlayPause,
    NextTrack,
    PrevTrack,
    NextTab,
    PrevTab,
    ReloadPage,
    CloseTab,
    CloseWindow,
    ScrollDown,
    ScrollUp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalCommand {
    OpenSettings(Option<&'static str>),
    HideBar,
    ShowDashboard,
    StopSpeech,
    TogglePause,
    ClearHistory,
    ClearAnnotations,
    ShowPointer,
    OpenApp(SafeApp),
    OpenSite(SafeSite),
    PressSafeKey(SafeKey),
    OpenNotepadAndType(String),
    SaveNotepad(String),
    OpenIncognitoBrowser(Option<String>),
    WebSearch(String),
    WhatTime,
    WhatDate,
    Help,
    Greeting,
}

#[path = "dictate/parser.rs"]
mod parser;
#[path = "dictate/local.rs"]
mod local;
pub use parser::{clean_dictation, match_local_command};
pub(crate) use local::{launch_safe_app, open_web_url, reserve_note, editor_text, is_browser_exe_name, title, save_editor, is_notepad_foreground};
use parser::normalize;
use local::*;

fn copy_to_clipboard(text: &str) -> Result<(), String> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        OpenClipboard(None).map_err(|_| "No se pudo abrir el portapapeles de Windows.")?;
        let _ = EmptyClipboard();
        let mem: HGLOBAL = match GlobalAlloc(GMEM_MOVEABLE, byte_len) {
            Ok(m) => m,
            Err(_) => {
                let _ = CloseClipboard();
                return Err("No se pudo reservar memoria para el portapapeles.".into());
            }
        };
        let ptr = GlobalLock(mem) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(Some(mem));
            let _ = CloseClipboard();
            return Err("No se pudo escribir en el portapapeles.".into());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(mem);
        let res = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(mem.0)));
        if res.is_err() {
            let _ = GlobalFree(Some(mem));
        }
        let _ = CloseClipboard();
        res.map_err(|_| "No se pudo copiar el texto al portapapeles.".to_string())?;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct DictateOutcome {
    pub handled: bool,
    pub mode: &'static str, // "local_command" | "dictated" | "ignored" | "simulated"
    pub destination: Option<&'static str>, // "typed" | "clipboard"
    pub text: Option<String>,
    pub message: String,
}

#[tauri::command]
pub async fn handle_dictation(
    app: tauri::AppHandle,
    text: String,
    execution_mode: String,
) -> Result<DictateOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || handle_local(app, text, &execution_mode))
        .await.map_err(|_| "No se pudo terminar la orden local.".to_string())?
}

fn preview_local(cmd: &LocalCommand) -> Option<&'static str> {
    use LocalCommand::*;
    Some(match cmd {
        OpenApp(_) => "Ensayo · Abriría la aplicación",
        OpenSite(_) | WebSearch(_) => "Ensayo · Abriría el navegador",
        OpenIncognitoBrowser(_) => "Ensayo · Abriría una ventana privada",
        SaveNotepad(_) => "Ensayo · Crearía una nota nueva y verificaría su contenido",
        OpenNotepadAndType(_) => "Ensayo · Escribiría en Bloc de notas",
        PressSafeKey(SafeKey::CloseTab) => "Ensayo · Cerraría la pestaña",
        PressSafeKey(SafeKey::CloseWindow) => "Ensayo · Cerraría la ventana",
        PressSafeKey(_) => "Ensayo · Enviaría el atajo",
        ClearHistory => "Ensayo · Borraría el historial",
        // Keep the assistant's own controls and local answers available.
        OpenSettings(_) | HideBar | ShowDashboard | StopSpeech | TogglePause
        | ShowPointer | ClearAnnotations | WhatTime | WhatDate | Help | Greeting => return None,
    })
}

fn handle_local(app: tauri::AppHandle, text: String, execution_mode: &str) -> Result<DictateOutcome, String> {
    if !matches!(execution_mode, "dry-run" | "dictate" | "drive" | "background" | "actuar" | "live") {
        return Err("Modo de ejecución desconocido.".into());
    }
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_DICTATION_CHARS {
        return Err("El texto debe contener entre 1 y 4096 caracteres.".into());
    }
    if let Some(cmd) = match_local_command(trimmed) {
        if execution_mode == "dry-run" {
            if let Some(message) = preview_local(&cmd) {
                return Ok(DictateOutcome {
                    handled: true,
                    mode: "simulated",
                    destination: None,
                    text: None,
                    message: message.into(),
                });
            }
        }
        let _desktop = preview_local(&cmd)
            .map(|_| crate::desktop_control::reserve(&app))
            .transpose()?;
        let message: String = match cmd {
            LocalCommand::OpenSettings(tab) => {
                crate::settings::show_settings(app.clone(), tab.map(str::to_string))?;
                match tab {
                    Some("voice") => "Comando local · Abriendo Voz y audio",
                    Some("models") => "Comando local · Abriendo Modelos",
                    Some("privacy") => "Comando local · Abriendo Privacidad",
                    Some("performance") => "Comando local · Abriendo Rendimiento",
                    Some("shortcuts") => "Comando local · Abriendo Atajos",
                    _ => "Comando local · Abriendo Configuración",
                }
                .to_string()
            }
            LocalCommand::HideBar => {
                if let Some(bar) = app.get_webview_window("command-bar") {
                    let _ = bar.emit("command-bar:hide", ());
                }
                "Comando local · Ocultando la barra".to_string()
            }
            LocalCommand::ShowDashboard => {
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.show();
                    let _ = main.set_focus();
                }
                "Comando local · Abriendo AresDive".to_string()
            }
            LocalCommand::StopSpeech => {
                crate::desktop::stop_speech();
                "Comando local · Voz detenida".to_string()
            }
            LocalCommand::TogglePause => {
                let paused = crate::toggle_pause(app.clone());
                if paused {
                    "Comando local · En pausa".to_string()
                } else {
                    "Comando local · Reanudado".to_string()
                }
            }
            LocalCommand::ClearHistory => {
                let _ = crate::history::clear_history(app.clone())?;
                "Comando local · Historial eliminado".to_string()
            }
            LocalCommand::ShowPointer => {
                show_guide(&app)?;
                "Guía visual · Centro de la pantalla".into()
            }
            LocalCommand::ClearAnnotations => {
                crate::annotations::emit_clear(&app);
                "Comando local · Anotaciones limpiadas".to_string()
            }
            LocalCommand::OpenApp(safe_app) => launch_safe_app(safe_app)?.to_string(),
            LocalCommand::OpenSite(site) => open_safe_site(site)?.to_string(),
            LocalCommand::PressSafeKey(safe_key) => send_safe_key(safe_key, matches!(normalize(trimmed).as_str(), "cierra el navegador" | "cerrar navegador" | "cierra chrome" | "cerrar chrome" | "close browser"), execution_mode, &app)?.to_string(),
            LocalCommand::SaveNotepad(text) => {
                let dir=app.path().document_dir().map_err(|_|"No encontré Documentos.")?.join("AresDive");
                let path=save_note(&dir,&text,|hwnd|crate::settings::verify_excluded(&app,hwnd))?;
                format!("Guardado y verificado en {}",path.display())
            }
            LocalCommand::OpenNotepadAndType(text) => launch_notepad_and_type(&app, text)?.to_string(),
            LocalCommand::OpenIncognitoBrowser(query) => {
                if let Some(q) = query {
                    open_incognito_browser(&search_url(&q))?;
                    verify_search(&q)?
                } else {
                    open_incognito_browser("https://www.google.com")?.to_string()
                }
            }
            LocalCommand::WebSearch(query) => {
                open_https_url(&search_url(&query))?;
                verify_search(&query)?
            }
            LocalCommand::WhatTime => format_local_time(),
            LocalCommand::Help => "¡Hola! Puedo abrir apps, buscar, escribir y guiarte.".into(),
            LocalCommand::WhatDate => format_local_date(),
            LocalCommand::Greeting => "Hola, estoy listo para ayudarte.".to_string(),
        };
        return Ok(DictateOutcome {
            handled: true,
            mode: "local_command",
            destination: None,
            text: None,
            message,
        });
    }

    if execution_mode != "dictate" {
        return Ok(DictateOutcome {
            handled: false,
            mode: "ignored",
            destination: None,
            text: None,
            message: String::new(),
        });
    }

    let _desktop = crate::desktop_control::reserve(&app)?;
    let typing = LocalTyping::begin();
    let prefs = crate::settings::load_preferences(app.clone())?;
    let prev_hwnd = previous_external_hwnd();
    let app_cat = prev_hwnd
        .and_then(crate::app_context::executable_for_hwnd)
        .map(|exe| crate::app_context::classify_exe(&exe))
        .unwrap_or("general");
    let use_punct = crate::app_context::auto_punctuate_for_category(app_cat, prefs.auto_punctuation);
    let cleaned = clean_dictation(trimmed, use_punct);
    let _ = crate::history::append_entry(&app, &cleaned, prefs.history_enabled, prefs.history_days);

    if let Some(hwnd) = prev_hwnd {
        if let Err(reason) = crate::settings::verify_excluded(&app, hwnd) {
            return Err(reason);
        }
        typing.watch(hwnd)?;
        let focused = unsafe {
            let _ = SetForegroundWindow(hwnd);
            std::thread::sleep(std::time::Duration::from_millis(60));
            GetForegroundWindow() == hwnd
        };
        typing.check()?;
        if focused {
            // A cancelled or partially typed dictation must not overwrite the clipboard.
            crate::input::type_unicode_text(hwnd, &cleaned)?;
            return Ok(DictateOutcome {
                handled: true,
                mode: "dictated",
                destination: Some("typed"),
                text: Some(cleaned),
                message: "Dictado insertado donde estaba el cursor (sin IA).".into(),
            });
        }
    }

    copy_to_clipboard(&cleaned)?;
    Ok(DictateOutcome {
        handled: true,
        mode: "dictated",
        destination: Some("clipboard"),
        text: Some(cleaned),
        message: "Dictado copiado al portapapeles (sin IA).".into(),
    })
}

#[cfg(test)]
#[path = "dictate/tests.rs"]
mod tests;
