// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Lightweight active-application context detection for smart dictation and safety hints.
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ActiveAppContext {
    pub executable: String,
    pub category: &'static str, // "code" | "editor" | "browser" | "messaging" | "general"
    pub excluded: bool,
    pub auto_punctuate_recommended: bool,
}

pub fn classify_exe(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "code.exe"
        | "code - insiders.exe"
        | "cursor.exe"
        | "windsurf.exe"
        | "devenv.exe"
        | "idea64.exe"
        | "pycharm64.exe"
        | "windowsterminal.exe"
        | "powershell.exe"
        | "pwsh.exe"
        | "cmd.exe"
        | "wezterm-gui.exe" => "code",
        "winword.exe" | "notepad.exe" | "notepad++.exe" | "notion.exe" | "obsidian.exe"
        | "wordpad.exe" | "typora.exe" => "editor",
        "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "arc.exe"
        | "vivaldi.exe" => "browser",
        "outlook.exe" | "olk.exe" | "teams.exe" | "ms-teams.exe" | "slack.exe" | "discord.exe"
        | "whatsapp.exe" | "telegram.exe" => "messaging",
        _ => "general",
    }
}

pub fn auto_punctuate_for_category(category: &str, user_pref: bool) -> bool {
    if category == "code" {
        false
    } else {
        user_pref
    }
}

pub fn executable_for_hwnd(hwnd: windows::Win32::Foundation::HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 {
        return None;
    }
    crate::executor::Target::bind(hwnd.0 as isize, pid)
        .ok()
        .and_then(|t| t.executable().ok())
}

#[tauri::command]
pub fn active_app_context(app: tauri::AppHandle) -> ActiveAppContext {
    let Some(hwnd) = crate::dictate::previous_external_hwnd() else {
        return ActiveAppContext {
            executable: String::new(),
            category: "general",
            excluded: false,
            auto_punctuate_recommended: true,
        };
    };
    let executable = executable_for_hwnd(hwnd).unwrap_or_default();
    let category = classify_exe(&executable);
    let excluded = crate::settings::verify_excluded(&app, hwnd).is_err();
    ActiveAppContext {
        executable,
        category,
        excluded,
        auto_punctuate_recommended: auto_punctuate_for_category(category, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_windows_apps() {
        assert_eq!(classify_exe("Code.exe"), "code");
        assert_eq!(classify_exe("WindowsTerminal.exe"), "code");
        assert_eq!(classify_exe("WINWORD.EXE"), "editor");
        assert_eq!(classify_exe("chrome.exe"), "browser");
        assert_eq!(classify_exe("Slack.exe"), "messaging");
        assert_eq!(classify_exe("calc.exe"), "general");
    }

    #[test]
    fn disables_auto_period_in_code_context() {
        assert!(!auto_punctuate_for_category("code", true));
        assert!(auto_punctuate_for_category("editor", true));
        assert!(!auto_punctuate_for_category("editor", false));
    }
}
