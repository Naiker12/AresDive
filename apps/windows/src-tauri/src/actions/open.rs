// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use crate::dictate::{self, SafeApp};

enum Destination {
    App(SafeApp),
    Indexed(std::path::PathBuf),
    Web(tauri::Url),
}

fn parse(line: &str) -> Option<Destination> {
    let (verb, raw) = line.split_once(' ')?;
    let name: String = serde_json::from_str(raw).ok()?;
    match verb {
        "open_app" => Some(Destination::App(
            match name.trim().to_lowercase().as_str() {
                "bloc de notas" | "notepad" => SafeApp::Notepad,
                "calculadora" | "calculator" => SafeApp::Calculator,
                "explorador" | "explorador de archivos" | "file explorer" => SafeApp::Explorer,
                "navegador" | "browser" => SafeApp::Browser,
                _ => return crate::start_menu::lookup(&name).map(Destination::Indexed),
            },
        )),
        "open_url"
            if !name.contains(['\\', '"'])
                && !name.chars().any(char::is_whitespace)
                && !name.chars().any(char::is_control) =>
        {
            let url = tauri::Url::parse(&name).ok()?;
            (matches!(url.scheme(), "https" | "http")
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
                && name.contains("://"))
            .then_some(Destination::Web(url))
        }
        _ => None,
    }
}

pub fn is_launch(line: &str) -> bool {
    parse(line).is_some()
}

use crate::executor::Target;
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible,
    },
};

fn matches_app(app: SafeApp, exe: &str) -> bool {
    match app {
        SafeApp::Notepad => exe == "notepad.exe",
        SafeApp::Calculator => matches!(exe, "calc.exe" | "calculatorapp.exe" | "calculator.exe"),
        SafeApp::Explorer => exe == "explorer.exe",
        SafeApp::Browser => dictate::is_browser_exe_name(exe),
    }
}

unsafe extern "system" fn remember(hwnd: HWND, param: LPARAM) -> windows::core::BOOL {
    if IsWindowVisible(hwnd).as_bool() {
        (*(param.0 as *mut Vec<isize>)).push(hwnd.0 as isize);
    }
    true.into()
}

/// A process launch can be redirected to a packaged Windows app. Only accept
/// a new visible top-level window of the expected executable, or a unique
/// document we just created in a new Notepad tab.
pub(crate) fn open_app(
    app: SafeApp,
    document: Option<&std::path::Path>,
    cancelled: impl Fn() -> bool,
) -> Result<Target, &'static str> {
    let mut previous: Vec<isize> = Vec::new();
    unsafe { EnumWindows(Some(remember), LPARAM(&mut previous as *mut _ as isize)) }
        .map_err(|_| "No se pudo comprobar qué ventanas estaban abiertas.")?;
    let mut old_titles = std::collections::HashMap::new();
    if matches!(app, SafeApp::Notepad) && document.is_none() {
        for &handle in &previous {
            let hwnd = HWND(handle as *mut _);
            if dictate::is_notepad_foreground(hwnd) {
                old_titles.insert(handle, dictate::title(hwnd));
            }
        }
    }
    if cancelled() {
        return Err("Apertura cancelada.");
    }
    let document_id = document
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str());
    if let Some(path) = document {
        std::process::Command::new("notepad.exe")
            .arg(path)
            .spawn()
            .map_err(|_| "No se pudo abrir la nota.")?;
    } else {
        dictate::launch_safe_app(app).map_err(|_| "No se pudo abrir la aplicación.")?;
    }
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if cancelled() {
            return Err("Apertura cancelada.");
        }
        std::thread::sleep(Duration::from_millis(60));
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() || !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            continue;
        }
        if document_id.is_none() && previous.contains(&(hwnd.0 as isize)) {
            // Windows 11 often creates a tab in the existing Notepad process.
            let Some(old) = old_titles.get(&(hwnd.0 as isize)) else {
                continue;
            };
            if &dictate::title(hwnd) == old
                || dictate::editor_text(hwnd, 3).ok().flatten().as_deref() != Some("")
            {
                continue;
            }
        }
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        let Ok(target) = Target::bind(hwnd.0 as isize, pid) else {
            continue;
        };
        if !target.executable().is_ok_and(|exe| matches_app(app, &exe)) {
            continue;
        }
        if document_id.is_some_and(|id| !dictate::title(hwnd).contains(id)) {
            continue;
        }
        std::thread::sleep(Duration::from_millis(180));
        if unsafe { GetForegroundWindow() } == hwnd && !cancelled() {
            target.verify()?;
            return Ok(target);
        }
    }
    Err("No se identificó una ventana nueva de la aplicación. Tarea detenida.")
}

pub fn is_notepad(line: &str) -> bool {
    matches!(parse(line), Some(Destination::App(SafeApp::Notepad)))
}

pub fn launch(
    line: &str,
    document: Option<&std::path::Path>,
    cancelled: impl Fn() -> bool,
) -> Result<Option<Target>, &'static str> {
    match parse(line).ok_or("Destino no permitido.")? {
        Destination::App(app) => open_app(app, document, cancelled).map(Some),
        Destination::Indexed(path) => crate::start_menu::launch(&path,cancelled).map(Some),
        Destination::Web(url) => dictate::open_web_url(url.as_str())
            .map(|_| None)
            .map_err(|_| "Windows no pudo abrir el destino."),
    }
}

#[test]
fn desktop_launch_policy() {
    assert!(is_launch(r#"open_app "Bloc de notas""#));
    assert!(is_launch(r#"open_url "https://www.youtube.com""#));
    for bad in [
        r#"open_app "cmd.exe""#,
        r#"open_url "file:///C:/temp""#,
        r#"open_url "https://x@y.com""#,
        r#"open_app "notepad" foo"#,
    ] {
        assert!(!is_launch(bad));
    }
}
