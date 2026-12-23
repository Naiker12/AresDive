// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use super::*;

pub(super) fn normalize(raw: &str) -> String {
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
        "hola" | "hola que puedes hacer" | "que puedes hacer" | "ayuda" => Some(LocalCommand::Help),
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
        "oculta la barra" | "ocultar barra" | "oculta barra" | "cierra la barra"
        | "cerrar barra" | "hide bar" => Some(LocalCommand::HideBar),
        "abre aresdive" | "abrir aresdive" | "abre el panel" | "abrir panel"
        | "panel principal" | "mostrar panel" => Some(LocalCommand::ShowDashboard),
        "silencio" | "callate" | "deten la voz" | "detener voz" | "stop speaking" => {
            Some(LocalCommand::StopSpeech)
        }
        "pausa" | "pausar" | "reanuda" | "reanudar" | "pause" | "resume" => {
            Some(LocalCommand::TogglePause)
        }
        "borra el historial" | "borrar historial" | "limpiar historial" | "clear history" => {
            Some(LocalCommand::ClearHistory)
        }
        "muestra el puntero"
        | "muestra el mouse"
        | "muestra el raton"
        | "muestrame el puntero"
        | "senala el centro de la pantalla"
        | "marca el centro de la pantalla" => Some(LocalCommand::ShowPointer),
        "borra los dibujos" | "borrar dibujos" | "limpia la pantalla" | "limpiar pantalla"
        | "quitar dibujos" | "quita los dibujos" | "clear drawings" | "clear screen"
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
        "abre el navegador" | "abrir el navegador" | "abre navegador" | "abrir navegador"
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
        "abre youtube" | "abrir youtube" | "open youtube" => {
            Some(LocalCommand::OpenSite(SafeSite::YouTube))
        }
        "abre gmail" | "abrir gmail" | "abre el correo" | "abrir el correo" | "open gmail" => {
            Some(LocalCommand::OpenSite(SafeSite::Gmail))
        }
        "abre github" | "abrir github" | "open github" => {
            Some(LocalCommand::OpenSite(SafeSite::GitHub))
        }
        "abre whatsapp" | "abrir whatsapp" | "open whatsapp" => {
            Some(LocalCommand::OpenSite(SafeSite::WhatsApp))
        }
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
        "pestana anterior" | "previous tab" => Some(LocalCommand::PressSafeKey(SafeKey::PrevTab)),
        "recarga la pagina" | "recargar pagina" | "recarga" | "recargar" | "reload page"
        | "refresh" => Some(LocalCommand::PressSafeKey(SafeKey::ReloadPage)),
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
        "hola aresdive" | "buenos dias" | "buenas tardes" | "buenas noches" | "hello" | "hi" => {
            Some(LocalCommand::Greeting)
        }
        normalized => {
            let raw_clean = raw
                .trim()
                .trim_start_matches(|c: char| matches!(c, '¡' | '¿'))
                .trim_end_matches(|c: char| matches!(c, '.' | '!' | '?' | ','))
                .trim();
            for prefix in [
                "abre el bloc de notas escribe ",
                "abre bloc de notas escribe ",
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
                    let mut message = raw_clean;
                    for _ in prefix.split_whitespace() {
                        message = message.split_once(char::is_whitespace)?.1.trim_start();
                    }
                    for suffix in [
                        " y guárdalo",
                        " y guardalo",
                        " y guárdala",
                        " y guardala",
                        " and save it",
                    ] {
                        if message.to_lowercase().ends_with(suffix) {
                            let cutoff = message
                                .char_indices()
                                .rev()
                                .nth(suffix.chars().count() - 1)?
                                .0;
                            let content = message[..cutoff].trim_end_matches([',', ' ']);
                            if !content.is_empty()
                                && content.chars().count() <= 512
                                && !content.contains(['\r', '\n'])
                            {
                                return Some(LocalCommand::SaveNotepad(content.into()));
                            }
                            return None;
                        }
                    }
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
