// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Visible window listing and guarded `focus_window` resolution.
use crate::executor::Target;
use crate::{dictate, observe};
use serde::Serialize;
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowThreadProcessId,
        IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GW_OWNER,
        SW_RESTORE, WS_EX_TOOLWINDOW,
    },
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct WindowSummary {
    pub app: String,
    pub title: String,
    #[serde(skip_serializing)]
    pub hwnd: isize,
    #[serde(skip_serializing)]
    pub process_id: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FocusResolution {
    Unique(WindowSummary),
    NotFound,
    Ambiguous(Vec<String>),
}

pub(crate) fn is_excluded(app_exe: &str, excluded_apps: &[String]) -> bool {
    excluded_apps
        .iter()
        .any(|entry| entry.trim().eq_ignore_ascii_case(app_exe))
}

fn matches_alias(query: &str, app_exe: &str) -> bool {
    let exe = app_exe.to_ascii_lowercase();
    match query {
        "navegador" | "browser" => dictate::is_browser_exe_name(&exe),
        "bloc de notas" | "notepad" => exe == "notepad.exe",
        "calculadora" | "calculator" | "calc" => {
            matches!(exe.as_str(), "calc.exe" | "calculatorapp.exe" | "calculator.exe")
        }
        "explorador" | "explorador de archivos" | "file explorer" | "explorer" => {
            exe == "explorer.exe"
        }
        _ => false,
    }
}

pub(crate) fn matches_window(query: &str, win: &WindowSummary) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return false;
    }
    if matches_alias(&q, &win.app) {
        return true;
    }
    let app_lower = win.app.to_lowercase();
    let app_stem = app_lower.strip_suffix(".exe").unwrap_or(&app_lower);
    app_lower == q
        || app_stem == q
        || app_stem.contains(&q)
        || win.title.to_lowercase().contains(&q)
}

pub(crate) fn resolve_window(windows: &[WindowSummary], query: &str) -> FocusResolution {
    let matches: Vec<&WindowSummary> = windows.iter().filter(|w| matches_window(query, w)).collect();
    match matches.len() {
        0 => FocusResolution::NotFound,
        1 => FocusResolution::Unique(matches[0].clone()),
        _ => {
            let candidates = matches
                .iter()
                .take(5)
                .map(|w| format!("{} — {}", w.app, w.title))
                .collect();
            FocusResolution::Ambiguous(candidates)
        }
    }
}

unsafe extern "system" fn collect_hwnd(hwnd: HWND, param: LPARAM) -> windows::core::BOOL {
    if IsWindowVisible(hwnd).as_bool() {
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let owner = GetWindow(hwnd, GW_OWNER).unwrap_or(HWND(std::ptr::null_mut()));
        if (ex_style & WS_EX_TOOLWINDOW.0) == 0 && owner.0.is_null() {
            (*(param.0 as *mut Vec<isize>)).push(hwnd.0 as isize);
        }
    }
    true.into()
}

pub(crate) fn list_visible(excluded_apps: &[String], limit: usize) -> Vec<WindowSummary> {
    let mut handles: Vec<isize> = Vec::new();
    if unsafe { EnumWindows(Some(collect_hwnd), LPARAM(&mut handles as *mut _ as isize)) }.is_err() {
        return Vec::new();
    }
    let self_pid = std::process::id();
    let mut out = Vec::new();
    for handle in handles {
        let hwnd = HWND(handle as *mut _);
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if pid == 0 || pid == self_pid {
            continue;
        }
        let raw_title = dictate::title(hwnd);
        if raw_title.trim().is_empty() {
            continue;
        }
        let Ok(target) = Target::bind(handle, pid) else {
            continue;
        };
        let Ok(app_exe) = target.executable() else {
            continue;
        };
        if is_excluded(&app_exe, excluded_apps) {
            continue;
        }
        let safe_title = observe::sanitize_element_name(&raw_title);
        out.push(WindowSummary {
            app: app_exe,
            title: safe_title,
            hwnd: handle,
            process_id: pid,
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

pub(crate) fn focus_match(
    query: &str,
    excluded_apps: &[String],
    current_hwnd: Option<isize>,
) -> Result<Option<Target>, String> {
    let windows = list_visible(excluded_apps, 64);
    let chosen = match resolve_window(&windows, query) {
        FocusResolution::Unique(win) => win,
        FocusResolution::NotFound => {
            return Err("No se encontró ninguna ventana abierta que coincida.".into());
        }
        FocusResolution::Ambiguous(candidates) => {
            return Err(format!(
                "Hay varias ventanas que coinciden ({}). Indica cuál: {}",
                candidates.len(),
                candidates.join("; ")
            ));
        }
    };
    if current_hwnd == Some(chosen.hwnd) {
        return Ok(None);
    }
    let hwnd = HWND(chosen.hwnd as *mut _);
    let target = Target::bind(chosen.hwnd, chosen.process_id).map_err(str::to_string)?;
    let exe = target.executable().map_err(str::to_string)?;
    if is_excluded(&exe, excluded_apps) {
        return Err("Esta aplicación está excluida de la captura y observación.".into());
    }
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1200);
    while std::time::Instant::now() < deadline {
        if unsafe { GetForegroundWindow() } == hwnd {
            target.verify().map_err(str::to_string)?;
            return Ok(Some(target));
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    Err("Windows no permitió traer esa ventana al frente.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(app: &str, title: &str, hwnd: isize) -> WindowSummary {
        WindowSummary {
            app: app.into(),
            title: title.into(),
            hwnd,
            process_id: 100 + hwnd as u32,
        }
    }

    #[test]
    fn resolves_unique_missing_and_ambiguous_windows() {
        let windows = vec![
            sample("chrome.exe", "GitHub - Naiker12/AresDive", 1),
            sample("notepad.exe", "Sin título - Bloc de notas", 2),
            sample("notepad.exe", "notas.txt - Bloc de notas", 3),
        ];
        assert_eq!(
            resolve_window(&windows, "navegador"),
            FocusResolution::Unique(windows[0].clone())
        );
        assert_eq!(resolve_window(&windows, "spotify"), FocusResolution::NotFound);
        match resolve_window(&windows, "notepad") {
            FocusResolution::Ambiguous(candidates) => assert_eq!(candidates.len(), 2),
            other => panic!("esperaba ambiguo, recibí {other:?}"),
        }
        assert!(is_excluded("KeePass.exe", &["keepass.exe".into()]));
        assert!(!is_excluded("notepad.exe", &["keepass.exe".into()]));
    }
}
