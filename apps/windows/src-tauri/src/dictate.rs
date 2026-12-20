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
    WebSearch(String),
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                out.push(char::from_digit((b >> 4) as u32, 16).unwrap_or('0').to_ascii_uppercase());
                out.push(char::from_digit((b & 0x0f) as u32, 16).unwrap_or('0').to_ascii_uppercase());
            }
        }
    }
    out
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
        normalized => {
            let raw_clean = raw
                .trim()
                .trim_end_matches(|c: char| matches!(c, '.' | '!' | '?' | ','))
                .trim();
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
        let message = match cmd {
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
            }
            LocalCommand::HideBar => {
                if let Some(bar) = app.get_webview_window("command-bar") {
                    let _ = bar.emit("command-bar:hide", ());
                }
                "Comando local · Ocultando la barra"
            }
            LocalCommand::ShowDashboard => {
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.show();
                    let _ = main.set_focus();
                }
                "Comando local · Abriendo AresDive"
            }
            LocalCommand::StopSpeech => {
                crate::desktop::stop_speech();
                "Comando local · Voz detenida"
            }
            LocalCommand::TogglePause => {
                let paused = crate::toggle_pause(app.clone());
                if paused {
                    "Comando local · En pausa"
                } else {
                    "Comando local · Reanudado"
                }
            }
            LocalCommand::ClearHistory => {
                let _ = crate::history::clear_history(app.clone())?;
                "Comando local · Historial eliminado"
            }
            LocalCommand::ClearAnnotations => {
                crate::annotations::emit_clear(&app);
                "Comando local · Anotaciones limpiadas"
            }
            LocalCommand::OpenApp(safe_app) => launch_safe_app(safe_app)?,
            LocalCommand::WebSearch(query) => {
                let url = format!(
                    "https://www.google.com/search?q={}",
                    percent_encode_query(&query)
                );
                open_https_url(&url)?;
                "Buscando en el navegador"
            }
        };
        return Ok(DictateOutcome {
            handled: true,
            mode: "local_command",
            destination: None,
            text: None,
            message: message.into(),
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
