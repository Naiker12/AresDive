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
    if pid == 0 {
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
    OpenApp(SafeApp),
    OpenSite(SafeSite),
    PressSafeKey(SafeKey),
    OpenNotepadAndType(String),
    OpenIncognitoBrowser(Option<String>),
    WebSearch(String),
    WhatTime,
    WhatDate,
}

fn open_https_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Solo se permiten enlaces HTTPS seguros.".into());
    }
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide_op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let wide_url: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(wide_op.as_ptr()),
            PCWSTR(wide_url.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err("No se pudo abrir el navegador predeterminado.".into());
    }
    Ok(())
}

fn launch_safe_app(app: SafeApp) -> Result<&'static str, String> {
    match app {
        SafeApp::Notepad => {
            std::process::Command::new("notepad.exe")
                .spawn()
                .map_err(|_| "No se pudo abrir el Bloc de notas.".to_string())?;
            Ok("Abriendo Bloc de notas")
        }
        SafeApp::Calculator => {
            std::process::Command::new("calc.exe")
                .spawn()
                .map_err(|_| "No se pudo abrir la Calculadora.".to_string())?;
            Ok("Abriendo Calculadora")
        }
        SafeApp::Explorer => {
            std::process::Command::new("explorer.exe")
                .spawn()
                .map_err(|_| "No se pudo abrir el Explorador.".to_string())?;
            Ok("Abriendo Explorador")
        }
        SafeApp::Browser => {
            open_https_url("https://www.google.com")?;
            Ok("Abriendo navegador")
        }
    }
}

fn is_notepad_foreground(hwnd: HWND) -> bool {
    crate::app_context::executable_for_hwnd(hwnd)
        .map(|exe| {
            let base = exe.rsplit(['\\', '/']).next().unwrap_or(&exe);
            base.eq_ignore_ascii_case("notepad.exe")
        })
        .unwrap_or(false)
}

fn launch_notepad_and_type(text: String) -> Result<&'static str, String> {
    std::process::Command::new("notepad.exe")
        .spawn()
        .map_err(|_| "No se pudo abrir el Bloc de notas.".to_string())?;
    std::thread::spawn(move || {
        for _ in 0..35 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let hwnd = unsafe { GetForegroundWindow() };
            if hwnd.0.is_null() || !is_notepad_foreground(hwnd) {
                continue;
            }
            // Wait briefly for the edit control inside Notepad to take focus.
            std::thread::sleep(std::time::Duration::from_millis(180));
            if unsafe { GetForegroundWindow() } != hwnd {
                continue;
            }
            let _ = crate::input::type_unicode_text(hwnd, &text);
            break;
        }
    });
    Ok("Abriendo Bloc de notas y escribiendo")
}

fn open_safe_site(site: SafeSite) -> Result<&'static str, String> {
    let (url, label) = match site {
        SafeSite::YouTube => ("https://www.youtube.com", "Abriendo YouTube"),
        SafeSite::Gmail => ("https://mail.google.com", "Abriendo Gmail"),
        SafeSite::GitHub => ("https://github.com", "Abriendo GitHub"),
        SafeSite::WhatsApp => ("https://web.whatsapp.com", "Abriendo WhatsApp Web"),
    };
    open_https_url(url)?;
    Ok(label)
}

fn send_safe_key(safe_key: SafeKey) -> Result<&'static str, String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
        VK_CONTROL, VK_F4, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MENU,
        VK_NEXT, VK_PRIOR, VK_R, VK_SHIFT, VK_TAB, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
        VK_W,
    };
    let k = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                ..Default::default()
            },
        },
    };
    let needs_prev_window = matches!(
        safe_key,
        SafeKey::NextTab
            | SafeKey::PrevTab
            | SafeKey::ReloadPage
            | SafeKey::CloseTab
            | SafeKey::CloseWindow
            | SafeKey::ScrollDown
            | SafeKey::ScrollUp
    );
    if needs_prev_window {
        if let Some(hwnd) = previous_external_hwnd() {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    }
    let (inputs, label): (Vec<INPUT>, &'static str) = match safe_key {
        SafeKey::VolumeUp => (vec![k(VK_VOLUME_UP, false), k(VK_VOLUME_UP, true)], "Subiendo volumen"),
        SafeKey::VolumeDown => (vec![k(VK_VOLUME_DOWN, false), k(VK_VOLUME_DOWN, true)], "Bajando volumen"),
        SafeKey::VolumeMute => (vec![k(VK_VOLUME_MUTE, false), k(VK_VOLUME_MUTE, true)], "Volumen silenciado"),
        SafeKey::PlayPause => (vec![k(VK_MEDIA_PLAY_PAUSE, false), k(VK_MEDIA_PLAY_PAUSE, true)], "Reproducción alternada"),
        SafeKey::NextTrack => (vec![k(VK_MEDIA_NEXT_TRACK, false), k(VK_MEDIA_NEXT_TRACK, true)], "Siguiente canción"),
        SafeKey::PrevTrack => (vec![k(VK_MEDIA_PREV_TRACK, false), k(VK_MEDIA_PREV_TRACK, true)], "Canción anterior"),
        SafeKey::NextTab => (
            vec![k(VK_CONTROL, false), k(VK_TAB, false), k(VK_TAB, true), k(VK_CONTROL, true)],
            "Siguiente pestaña",
        ),
        SafeKey::PrevTab => (
            vec![k(VK_CONTROL, false), k(VK_SHIFT, false), k(VK_TAB, false), k(VK_TAB, true), k(VK_SHIFT, true), k(VK_CONTROL, true)],
            "Pestaña anterior",
        ),
        SafeKey::ReloadPage => (
            vec![k(VK_CONTROL, false), k(VK_R, false), k(VK_R, true), k(VK_CONTROL, true)],
            "Recargando página",
        ),
        SafeKey::CloseTab => (
            vec![k(VK_CONTROL, false), k(VK_W, false), k(VK_W, true), k(VK_CONTROL, true)],
            "Cerrando pestaña",
        ),
        SafeKey::CloseWindow => (
            vec![k(VK_MENU, false), k(VK_F4, false), k(VK_F4, true), k(VK_MENU, true)],
            "Cerrando ventana",
        ),
        SafeKey::ScrollDown => (vec![k(VK_NEXT, false), k(VK_NEXT, true)], "Bajando"),
        SafeKey::ScrollUp => (vec![k(VK_PRIOR, false), k(VK_PRIOR, true)], "Subiendo"),
    };
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err("Windows no aceptó el atajo.".into());
    }
    Ok(label)
}

fn is_browser_foreground(hwnd: HWND) -> bool {
    crate::app_context::executable_for_hwnd(hwnd)
        .map(|exe| {
            let base = exe.rsplit(['\\', '/']).next().unwrap_or(&exe);
            matches!(
                base.to_ascii_lowercase().as_str(),
                "chrome.exe" | "msedge.exe" | "brave.exe" | "firefox.exe"
            )
        })
        .unwrap_or(false)
}

fn spawn_visible_browser_search(query: String) {
    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
        VK_BACK, VK_CONTROL, VK_L, VK_RETURN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect, SetCursorPos};

    let vk_input = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                ..Default::default()
            },
        },
    };

    std::thread::spawn(move || {
        for _ in 0..45 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let hwnd = unsafe { GetForegroundWindow() };
            if hwnd.0.is_null() || !is_browser_foreground(hwnd) {
                continue;
            }
            // Wait briefly for the incognito window & address bar to settle.
            std::thread::sleep(std::time::Duration::from_millis(450));
            if unsafe { GetForegroundWindow() } != hwnd {
                continue;
            }

            // Smoothly glide the real mouse cursor to the browser address bar.
            let mut cur = POINT::default();
            let mut rect = RECT::default();
            let has_cur = unsafe { GetCursorPos(&mut cur) }.is_ok();
            let has_rect = unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok();
            if has_cur && has_rect && rect.right > rect.left + 120 && rect.bottom > rect.top + 120 {
                let target_x = f64::from(rect.left + (rect.right - rect.left) / 2);
                let target_y = f64::from(rect.top + 60);
                let pts = crate::input::path(
                    crate::input::P { x: f64::from(cur.x), y: f64::from(cur.y) },
                    crate::input::P { x: target_x, y: target_y },
                    12,
                    100,
                );
                for pt in pts {
                    let _ = unsafe { SetCursorPos(pt.x.round() as i32, pt.y.round() as i32) };
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }

            // Focus the address bar reliably via Ctrl+L, clear it, and type visibly.
            let focus_bar = [
                vk_input(VK_CONTROL, false),
                vk_input(VK_L, false),
                vk_input(VK_L, true),
                vk_input(VK_CONTROL, true),
                vk_input(VK_BACK, false),
                vk_input(VK_BACK, true),
            ];
            let _ = unsafe { SendInput(&focus_bar, std::mem::size_of::<INPUT>() as i32) };
            std::thread::sleep(std::time::Duration::from_millis(120));

            for ch in query.chars() {
                if unsafe { GetForegroundWindow() } != hwnd {
                    return;
                }
                let mut buf = [0u8; 4];
                let s = ch.encode_utf8(&mut buf);
                let _ = crate::input::type_unicode_text(hwnd, s);
                std::thread::sleep(std::time::Duration::from_millis(32));
            }

            std::thread::sleep(std::time::Duration::from_millis(80));
            if unsafe { GetForegroundWindow() } == hwnd {
                let enter = [vk_input(VK_RETURN, false), vk_input(VK_RETURN, true)];
                let _ = unsafe { SendInput(&enter, std::mem::size_of::<INPUT>() as i32) };
            }
            break;
        }
    });
}

fn open_incognito_browser(url: &str) -> Result<&'static str, String> {
    if !url.starts_with("https://") {
        return Err("Solo se permiten enlaces HTTPS seguros.".into());
    }
    let program_files = std::env::var_os("ProgramFiles").map(std::path::PathBuf::from);
    let program_files_x86 = std::env::var_os("ProgramFiles(x86)").map(std::path::PathBuf::from);
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);

    let candidates: &[(&str, &str, &[&str])] = &[
        ("Google\\Chrome\\Application\\chrome.exe", "--incognito", &["pf", "pfx86", "local"]),
        ("Microsoft\\Edge\\Application\\msedge.exe", "--inprivate", &["pfx86", "pf"]),
        ("BraveSoftware\\Brave-Browser\\Application\\brave.exe", "--incognito", &["pf", "pfx86", "local"]),
        ("Mozilla Firefox\\firefox.exe", "-private-window", &["pf", "pfx86"]),
    ];

    for (rel, flag, roots) in candidates {
        for root_key in *roots {
            let base = match *root_key {
                "pf" => program_files.as_ref(),
                "pfx86" => program_files_x86.as_ref(),
                "local" => local_app_data.as_ref(),
                _ => None,
            };
            let Some(base_dir) = base else { continue };
            let exe = base_dir.join(rel);
            if exe.is_file() {
                std::process::Command::new(exe)
                    .arg(*flag)
                    .arg(url)
                    .spawn()
                    .map_err(|_| "No se pudo abrir el navegador en modo incógnito.".to_string())?;
                return Ok("Abriendo navegador en modo incógnito");
            }
        }
    }

    open_https_url(url)?;
    Ok("No se detectó Chrome/Edge/Brave/Firefox; abriendo navegador predeterminado")
}

fn format_local_time() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let st = unsafe { GetLocalTime() };
    format!("Son las {:02}:{:02}", st.wHour, st.wMinute)
}

fn format_local_date() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let st = unsafe { GetLocalTime() };
    format!("Hoy es {:02}/{:02}/{}", st.wDay, st.wMonth, st.wYear)
}

fn normalize(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.trim().chars().flat_map(char::to_lowercase) {
        let mapped = match ch {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c if c.is_alphanumeric() || c.is_whitespace() => c,
            _ => ' ',
        };
        if mapped.is_whitespace() {
            if !out.ends_with(' ') && !out.is_empty() {
                out.push(' ');
            }
        } else {
            out.push(mapped);
        }
    }
    out.trim_end().to_string()
}

/// Match safe, built-in local commands without invoking any LLM or shell.
pub fn match_local_command(raw: &str) -> Option<LocalCommand> {
    match normalize(raw).as_str() {
        "abre ajustes"
        | "abrir ajustes"
        | "abre configuracion"
        | "abrir configuracion"
        | "ajustes"
        | "configuracion"
        | "open settings"
        | "settings" => Some(LocalCommand::OpenSettings(None)),
        "abre voz" | "abrir voz" | "configura voz" | "configurar voz" | "voz y audio" => {
            Some(LocalCommand::OpenSettings(Some("voice")))
        }
        "abre modelos" | "abrir modelos" | "configura modelos" | "configurar modelos" => {
            Some(LocalCommand::OpenSettings(Some("models")))
        }
        "abre privacidad" | "abrir privacidad" | "privacidad" => {
            Some(LocalCommand::OpenSettings(Some("privacy")))
        }
        "abre rendimiento" | "abrir rendimiento" | "rendimiento" => {
            Some(LocalCommand::OpenSettings(Some("performance")))
        }
        "abre atajos" | "abrir atajos" | "atajos" => {
            Some(LocalCommand::OpenSettings(Some("shortcuts")))
        }
        "oculta la barra"
        | "ocultar barra"
        | "oculta barra"
        | "cierra la barra"
        | "cerrar barra"
        | "hide bar" => Some(LocalCommand::HideBar),
        "abre aresdive" | "abrir aresdive" | "abre el panel" | "abrir panel" | "panel principal"
        | "mostrar panel" => Some(LocalCommand::ShowDashboard),
        "silencio" | "callate" | "deten la voz" | "detener voz" | "stop speaking" => {
            Some(LocalCommand::StopSpeech)
        }
        "pausa" | "pausar" | "reanuda" | "reanudar" | "pause" | "resume" => {
            Some(LocalCommand::TogglePause)
        }
        "borra el historial" | "borrar historial" | "limpiar historial" | "clear history" => {
            Some(LocalCommand::ClearHistory)
        }
        "borra los dibujos"
        | "borrar dibujos"
        | "limpia la pantalla"
        | "limpiar pantalla"
        | "quitar dibujos"
        | "quita los dibujos"
        | "clear drawings"
        | "clear screen"
        | "clear annotations" => Some(LocalCommand::ClearAnnotations),
        "abre el bloc de notas"
        | "abrir el bloc de notas"
        | "abre bloc de notas"
        | "abrir bloc de notas"
        | "bloc de notas"
        | "open notepad"
        | "notepad" => Some(LocalCommand::OpenApp(SafeApp::Notepad)),
        "abre la calculadora"
        | "abrir la calculadora"
        | "abre calculadora"
        | "abrir calculadora"
        | "calculadora"
        | "open calculator"
        | "calculator" => Some(LocalCommand::OpenApp(SafeApp::Calculator)),
        "abre el explorador"
        | "abrir el explorador"
        | "abre explorador"
        | "abrir explorador"
        | "explorador de archivos"
        | "open explorer" => Some(LocalCommand::OpenApp(SafeApp::Explorer)),
        "abre el navegador"
        | "abrir el navegador"
        | "abre navegador"
        | "abrir navegador"
        | "open browser" => Some(LocalCommand::OpenApp(SafeApp::Browser)),
        "abre el navegador en incognito"
        | "abrir el navegador en incognito"
        | "abre navegador en incognito"
        | "abrir navegador en incognito"
        | "abre modo incognito"
        | "abrir modo incognito"
        | "modo incognito"
        | "navegador incognito"
        | "open incognito"
        | "open incognito browser"
        | "open browser in incognito" => Some(LocalCommand::OpenIncognitoBrowser(None)),
        "abre youtube" | "abrir youtube" | "open youtube" => Some(LocalCommand::OpenSite(SafeSite::YouTube)),
        "abre gmail" | "abrir gmail" | "abre el correo" | "abrir el correo" | "open gmail" => {
            Some(LocalCommand::OpenSite(SafeSite::Gmail))
        }
        "abre github" | "abrir github" | "open github" => Some(LocalCommand::OpenSite(SafeSite::GitHub)),
        "abre whatsapp" | "abrir whatsapp" | "open whatsapp" => Some(LocalCommand::OpenSite(SafeSite::WhatsApp)),
        "sube el volumen" | "subir volumen" | "sube volumen" | "volume up" => {
            Some(LocalCommand::PressSafeKey(SafeKey::VolumeUp))
        }
        "baja el volumen" | "bajar volumen" | "baja volumen" | "volume down" => {
            Some(LocalCommand::PressSafeKey(SafeKey::VolumeDown))
        }
        "silencia el volumen" | "silenciar volumen" | "silenciar" | "mute" | "unmute" => {
            Some(LocalCommand::PressSafeKey(SafeKey::VolumeMute))
        }
        "reproduce" | "reproducir" | "pausa la musica" | "pausar musica" | "play pause" => {
            Some(LocalCommand::PressSafeKey(SafeKey::PlayPause))
        }
        "siguiente cancion" | "proxima cancion" | "next track" | "next song" => {
            Some(LocalCommand::PressSafeKey(SafeKey::NextTrack))
        }
        "cancion anterior" | "previous track" | "previous song" => {
            Some(LocalCommand::PressSafeKey(SafeKey::PrevTrack))
        }
        "siguiente pestana" | "proxima pestana" | "next tab" => {
            Some(LocalCommand::PressSafeKey(SafeKey::NextTab))
        }
        "pestana anterior" | "previous tab" => {
            Some(LocalCommand::PressSafeKey(SafeKey::PrevTab))
        }
        "recarga la pagina" | "recargar pagina" | "recarga" | "recargar" | "reload page" | "refresh" => {
            Some(LocalCommand::PressSafeKey(SafeKey::ReloadPage))
        }
        "cierra la pestana" | "cerrar pestana" | "cierra pestana" | "close tab" => {
            Some(LocalCommand::PressSafeKey(SafeKey::CloseTab))
        }
        "cierra la ventana"
        | "cerrar ventana"
        | "cierra el navegador"
        | "cerrar navegador"
        | "cierra chrome"
        | "cerrar chrome"
        | "close window"
        | "close browser" => Some(LocalCommand::PressSafeKey(SafeKey::CloseWindow)),
        "baja" | "bajar" | "desplaza abajo" | "scroll down" => {
            Some(LocalCommand::PressSafeKey(SafeKey::ScrollDown))
        }
        "sube" | "subir" | "desplaza arriba" | "scroll up" => {
            Some(LocalCommand::PressSafeKey(SafeKey::ScrollUp))
        }
        "que hora es" | "dime la hora" | "hora actual" | "what time is it" => {
            Some(LocalCommand::WhatTime)
        }
        "que dia es" | "que fecha es" | "fecha de hoy" | "what date is it" => {
            Some(LocalCommand::WhatDate)
        }
        normalized => {
            let raw_clean = raw
                .trim()
                .trim_start_matches(|c: char| matches!(c, '¡' | '¿'))
                .trim_end_matches(|c: char| matches!(c, '.' | '!' | '?' | ','))
                .trim();
            for prefix in [
                "abre el bloc de notas y escribe ",
                "abre el bloc de notas y di ",
                "abrir el bloc de notas y escribe ",
                "abrir el bloc de notas y di ",
                "abre bloc de notas y escribe ",
                "abre bloc de notas y di ",
                "abrir bloc de notas y escribe ",
                "abrir bloc de notas y di ",
                "open notepad and type ",
                "open notepad and say ",
            ] {
                if normalized.starts_with(prefix) && raw_clean.len() > prefix.len() {
                    let message = raw_clean
                        .char_indices()
                        .skip(prefix.chars().count())
                        .next()
                        .map(|(idx, _)| raw_clean[idx..].trim())
                        .unwrap_or("");
                    if !message.is_empty() && message.chars().count() <= 512 {
                        return Some(LocalCommand::OpenNotepadAndType(message.to_string()));
                    }
                }
            }
            for prefix in [
                "abre el navegador en incognito y busca ",
                "abre navegador en incognito y busca ",
                "abrir el navegador en incognito y busca ",
                "abrir navegador en incognito y busca ",
                "busca en incognito ",
                "buscar en incognito ",
                "search in incognito ",
            ] {
                if normalized.starts_with(prefix) && raw_clean.len() > prefix.len() {
                    let query = raw_clean
                        .char_indices()
                        .skip(prefix.chars().count())
                        .next()
                        .map(|(idx, _)| raw_clean[idx..].trim())
                        .unwrap_or("");
                    if !query.is_empty() && query.chars().count() <= 200 {
                        return Some(LocalCommand::OpenIncognitoBrowser(Some(query.to_string())));
                    }
                }
            }
            for prefix in [
                "abre el navegador y busca ",
                "abre navegador y busca ",
                "abrir el navegador y busca ",
                "abrir navegador y busca ",
                "busca en google ",
                "buscar en google ",
                "busca ",
                "buscar ",
                "search ",
            ] {
                if normalized.starts_with(prefix) && raw_clean.len() > prefix.len() {
                    let query = raw_clean
                        .char_indices()
                        .skip(prefix.chars().count())
                        .next()
                        .map(|(idx, _)| raw_clean[idx..].trim())
                        .unwrap_or("");
                    if !query.is_empty() && query.chars().count() <= 200 {
                        return Some(LocalCommand::WebSearch(query.to_string()));
                    }
                }
            }
            None
        }
    }
}

/// Normalize whitespace and optionally capitalize and append terminal punctuation.
pub fn clean_dictation(raw: &str, auto_punctuate: bool) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return String::new();
    }
    if !auto_punctuate {
        return collapsed;
    }
    let mut chars = collapsed.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(collapsed.len() + 1);
    for upper in first.to_uppercase() {
        out.push(upper);
    }
    out.push_str(chars.as_str());
    if !matches!(
        out.chars().last(),
        Some('.' | '!' | '?' | ':' | ';' | ',' | '…')
    ) {
        out.push('.');
    }
    out
}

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
    pub mode: &'static str, // "local_command" | "dictated" | "ignored"
    pub destination: Option<&'static str>, // "typed" | "clipboard"
    pub text: Option<String>,
    pub message: String,
}

#[tauri::command]
pub fn handle_dictation(
    app: tauri::AppHandle,
    text: String,
    only_local_command: Option<bool>,
) -> Result<DictateOutcome, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_DICTATION_CHARS {
        return Err("El texto debe contener entre 1 y 4096 caracteres.".into());
    }
    if let Some(cmd) = match_local_command(trimmed) {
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
            LocalCommand::ClearAnnotations => {
                crate::annotations::emit_clear(&app);
                "Comando local · Anotaciones limpiadas".to_string()
            }
            LocalCommand::OpenApp(safe_app) => launch_safe_app(safe_app)?.to_string(),
            LocalCommand::OpenSite(site) => open_safe_site(site)?.to_string(),
            LocalCommand::PressSafeKey(safe_key) => send_safe_key(safe_key)?.to_string(),
            LocalCommand::OpenNotepadAndType(text) => launch_notepad_and_type(text)?.to_string(),
            LocalCommand::OpenIncognitoBrowser(query) => {
                let msg = open_incognito_browser("https://www.google.com")?;
                if let Some(q) = query {
                    spawn_visible_browser_search(q);
                    "Abriendo navegador en incógnito y escribiendo búsqueda".to_string()
                } else {
                    msg.to_string()
                }
            }
            LocalCommand::WebSearch(query) => {
                open_https_url("https://www.google.com")?;
                spawn_visible_browser_search(query);
                "Abriendo navegador y escribiendo búsqueda".to_string()
            }
            LocalCommand::WhatTime => format_local_time(),
            LocalCommand::WhatDate => format_local_date(),
        };
        return Ok(DictateOutcome {
            handled: true,
            mode: "local_command",
            destination: None,
            text: None,
            message,
        });
    }

    if only_local_command.unwrap_or(false) {
        return Ok(DictateOutcome {
            handled: false,
            mode: "ignored",
            destination: None,
            text: None,
            message: String::new(),
        });
    }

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
        let focused = unsafe {
            let _ = SetForegroundWindow(hwnd);
            std::thread::sleep(std::time::Duration::from_millis(60));
            GetForegroundWindow() == hwnd
        };
        if focused && crate::input::type_unicode_text(hwnd, &cleaned).is_ok() {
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
mod tests {
    use super::*;

    #[test]
    fn local_commands_match_spanish_and_english() {
        assert_eq!(
            match_local_command("¡Abre configuración!"),
            Some(LocalCommand::OpenSettings(None))
        );
        assert_eq!(
            match_local_command("abre voz."),
            Some(LocalCommand::OpenSettings(Some("voice")))
        );
        assert_eq!(
            match_local_command("OPEN SETTINGS"),
            Some(LocalCommand::OpenSettings(None))
        );
        assert_eq!(
            match_local_command("CÁLLATE"),
            Some(LocalCommand::StopSpeech)
        );
        assert_eq!(
            match_local_command("Cállate"),
            Some(LocalCommand::StopSpeech)
        );
        assert_eq!(
            match_local_command("Borra el historial."),
            Some(LocalCommand::ClearHistory)
        );
        assert_eq!(
            match_local_command("Borra los dibujos"),
            Some(LocalCommand::ClearAnnotations)
        );
        assert_eq!(
            match_local_command("oculta la barra"),
            Some(LocalCommand::HideBar)
        );
        assert_eq!(
            match_local_command("abre el bloc de notas"),
            Some(LocalCommand::OpenApp(SafeApp::Notepad))
        );
        assert_eq!(
            match_local_command("abre la calculadora"),
            Some(LocalCommand::OpenApp(SafeApp::Calculator))
        );
        assert_eq!(
            match_local_command("abre el navegador y busca naiker.codes"),
            Some(LocalCommand::WebSearch("naiker.codes".into()))
        );
        assert_eq!(
            match_local_command("busca rust tauri"),
            Some(LocalCommand::WebSearch("rust tauri".into()))
        );
        assert_eq!(
            match_local_command("abre el bloc de notas y di hola"),
            Some(LocalCommand::OpenNotepadAndType("hola".into()))
        );
        assert_eq!(
            match_local_command("Abre el bloc de notas y escribe buenos días."),
            Some(LocalCommand::OpenNotepadAndType("buenos días".into()))
        );
        assert_eq!(
            match_local_command("open notepad and type hello world"),
            Some(LocalCommand::OpenNotepadAndType("hello world".into()))
        );
        assert_eq!(
            match_local_command("abre youtube"),
            Some(LocalCommand::OpenSite(SafeSite::YouTube))
        );
        assert_eq!(
            match_local_command("sube el volumen"),
            Some(LocalCommand::PressSafeKey(SafeKey::VolumeUp))
        );
        assert_eq!(
            match_local_command("siguiente pestaña"),
            Some(LocalCommand::PressSafeKey(SafeKey::NextTab))
        );
        assert_eq!(
            match_local_command("¿qué hora es?"),
            Some(LocalCommand::WhatTime)
        );
        assert_eq!(
            match_local_command("¿qué fecha es?"),
            Some(LocalCommand::WhatDate)
        );
        assert_eq!(
            match_local_command("abre el navegador en incógnito"),
            Some(LocalCommand::OpenIncognitoBrowser(None))
        );
        assert_eq!(
            match_local_command("abre el navegador en incógnito y busca naiker code"),
            Some(LocalCommand::OpenIncognitoBrowser(Some("naiker code".into())))
        );
        assert_eq!(
            match_local_command("busca en incógnito tauri rust"),
            Some(LocalCommand::OpenIncognitoBrowser(Some("tauri rust".into())))
        );
        assert_eq!(
            match_local_command("cierra el navegador"),
            Some(LocalCommand::PressSafeKey(SafeKey::CloseWindow))
        );
        assert_eq!(
            match_local_command("cierra la pestaña"),
            Some(LocalCommand::PressSafeKey(SafeKey::CloseTab))
        );
        assert_eq!(match_local_command("abre cmd y escribe dir"), None);
        assert_eq!(match_local_command("abre cmd"), None);
        assert_eq!(match_local_command("ejecuta powershell"), None);
    }

    #[test]
    fn normal_dictation_does_not_trigger_local_commands() {
        assert_eq!(
            match_local_command("hola, recuerda abrir configuración mañana"),
            None
        );
        assert_eq!(match_local_command("escribe un correo al equipo"), None);
    }

    #[test]
    fn clean_dictation_formats_properly() {
        assert_eq!(clean_dictation("  hola   mundo  ", true), "Hola mundo.");
        assert_eq!(clean_dictation("¿cómo estás?", true), "¿cómo estás?");
        assert_eq!(clean_dictation("hola mundo!", true), "Hola mundo!");
        assert_eq!(clean_dictation("  hola   mundo  ", false), "hola mundo");
        assert_eq!(clean_dictation("   ", true), "");
    }
}
