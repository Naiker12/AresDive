// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use tauri::{Runtime, WebviewWindow};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongW, SetWindowLongW, ShowWindow, GWL_EXSTYLE, SW_SHOWNOACTIVATE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW};

fn visual_style(current: i32, accepts_focus: bool) -> i32 {
    let tool = WS_EX_TOOLWINDOW.0 as i32;
    let no_activate = WS_EX_NOACTIVATE.0 as i32;
    if accepts_focus { (current | tool) & !no_activate } else { current | tool | no_activate }
}

pub fn set_visual_window_focus<R: Runtime>(window: &WebviewWindow<R>, accepts_focus: bool) -> Result<(), String> {
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    unsafe {
        let current = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let updated = visual_style(current, accepts_focus);
        if updated != current { SetWindowLongW(hwnd, GWL_EXSTYLE, updated); }
    }
    Ok(())
}

pub fn show_without_activation<R: Runtime>(window: &WebviewWindow<R>) -> Result<(), String> {
    set_visual_window_focus(window, false)?;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_no_activate_changes_when_decision_needs_keyboard() {
        let no = WS_EX_NOACTIVATE.0 as i32;
        let tool = WS_EX_TOOLWINDOW.0 as i32;
        let other = 0x20;
        let passive = visual_style(other, false);
        assert_eq!(passive & (no | tool | other), no | tool | other);
        let active = visual_style(passive, true);
        assert_eq!(active & no, 0);
        assert_eq!(active & (tool | other), tool | other);
        assert_eq!(visual_style(active, false), passive);
    }
}
