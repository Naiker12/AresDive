// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT

use super::*;

#[test]
fn background_mode_identifies_shortcuts_that_require_focus() {
    assert!(requires_focus_for_local_key(SafeKey::CloseTab));
    assert!(requires_focus_for_local_key(SafeKey::NextTab));
    assert!(requires_focus_for_local_key(SafeKey::ReloadPage));
    assert!(requires_focus_for_local_key(SafeKey::ScrollDown));
    assert!(!requires_focus_for_local_key(SafeKey::CloseWindow));
    assert!(!requires_focus_for_local_key(SafeKey::VolumeUp));
    assert!(!requires_focus_for_local_key(SafeKey::PlayPause));
}

#[test]
fn rehearsal_previews_external_commands_but_keeps_local_answers() {
    for text in [
        "abre el bloc de notas y escribe hola",
        "cierra la pestaña",
        "cierra el navegador",
        "abre el navegador en incógnito y busca naiker code",
    ] {
        let cmd = match_local_command(text).unwrap();
        assert!(preview_local(&cmd).unwrap().starts_with("Ensayo"));
    }
    assert!(preview_local(&LocalCommand::ClearHistory).is_some());
    assert_eq!(preview_local(&LocalCommand::Help), None);
    assert_eq!(preview_local(&LocalCommand::StopSpeech), None);
}

#[test]
fn help_and_private_query_are_local() {
    assert_eq!(
        match_local_command("hola, ¿qué puedes hacer?"),
        Some(LocalCommand::Help)
    );
    assert_eq!(
        search_url("naiker code & +"),
        "https://www.google.com/search?q=naiker+code+%26+%2B"
    );
}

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
        match_local_command("Muestra el ratón."),
        Some(LocalCommand::ShowPointer)
    );
    assert_eq!(
        match_local_command("Señala el centro de la pantalla"),
        Some(LocalCommand::ShowPointer)
    );
    assert_eq!(match_local_command("Muestra el puntero y haz clic"), None);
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
        Some(LocalCommand::OpenIncognitoBrowser(Some(
            "naiker code".into()
        )))
    );
    assert_eq!(
        match_local_command("busca en incógnito tauri rust"),
        Some(LocalCommand::OpenIncognitoBrowser(Some(
            "tauri rust".into()
        )))
    );
    assert_eq!(
        match_local_command("cierra el navegador"),
        Some(LocalCommand::PressSafeKey(SafeKey::CloseWindow))
    );
    assert_eq!(
        match_local_command("cierra la pestaña"),
        Some(LocalCommand::PressSafeKey(SafeKey::CloseTab))
    );
    assert_eq!(match_local_command("hello"), Some(LocalCommand::Greeting));
    assert_eq!(
        match_local_command("buenos días"),
        Some(LocalCommand::Greeting)
    );
    assert!(is_browser_exe_name(
        r"C:\Program Files\Google\Chrome\Application\chrome.exe"
    ));
    assert!(is_browser_exe_name("vivaldi.exe"));
    assert!(is_browser_exe_name("Zen.exe"));
    assert!(!is_browser_exe_name("code.exe"));
    assert!(!is_browser_exe_name("notepad.exe"));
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

#[test]
fn notepad_save_intent_preserves_content() {
    for request in [
        "Abre el Bloc de notas, escribe hola y guárdalo",
        "Abre el bloc de notas y escribe hola y guardalo.",
    ] {
        assert_eq!(
            match_local_command(request),
            Some(LocalCommand::SaveNotepad("hola".into()))
        );
    }
}

#[test]
#[ignore = "opens Windows Notepad and saves a new test document"]
fn desktop_notepad_end_to_end() {
    let request = "Abre el Bloc de notas, escribe hola y guárdalo";
    let Some(LocalCommand::SaveNotepad(text)) = match_local_command(request) else {
        panic!("parser")
    };
    crate::stop_hook::start();
    let dir = std::env::var_os("ARES_TEST_NOTES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let path = save_note(&dir, &text, |_| Ok(())).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "hola");
    println!("Archivo verificado: {}", path.display());
}
