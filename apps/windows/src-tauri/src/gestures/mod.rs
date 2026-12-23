// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Local hand-gesture input adapter (disabled by default; no frames stored or sent).
//! Marks injected mouse events with `ARESDIVE_EXTRA_INFO` so `stop_hook.rs` does not
//! confuse them with physical user movement, and releases buttons on heartbeat timeout.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const HEARTBEAT_TIMEOUT_MS: u64 = 500;

static BUTTON_HELD: AtomicBool = AtomicBool::new(false);
static LAST_HEARTBEAT_MS: AtomicU64 = AtomicU64::new(0);

pub fn record_heartbeat(now_ms: u64) {
    LAST_HEARTBEAT_MS.store(now_ms, Ordering::SeqCst);
}

pub fn should_auto_release(now_ms: u64) -> bool {
    if !BUTTON_HELD.load(Ordering::SeqCst) {
        return false;
    }
    let last = LAST_HEARTBEAT_MS.load(Ordering::SeqCst);
    now_ms.saturating_sub(last) >= HEARTBEAT_TIMEOUT_MS
}

pub fn set_button_held(held: bool) {
    BUTTON_HELD.store(held, Ordering::SeqCst);
}

use crate::{input, Session};
use std::sync::Mutex;
use tauri::{Emitter, Manager};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

static INPUT: Mutex<()> = Mutex::new(());
static ENABLED: AtomicBool = AtomicBool::new(false);

fn now() -> u64 {
    crate::START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

fn drag_start() -> Result<(), String> {
    input::mouse(MOUSEEVENTF_LEFTDOWN, 0, 0, 0)?;
    set_button_held(true);
    Ok(())
}

fn release() -> Result<(), String> {
    if BUTTON_HELD.load(Ordering::SeqCst) {
        input::mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0)?;
        set_button_held(false);
    }
    Ok(())
}

pub fn suspend() {
    if let Ok(_guard) = INPUT.lock() {
        let _ = release();
    }
}

pub fn disable() {
    ENABLED.store(false, Ordering::SeqCst);
    if let Ok(_guard) = INPUT.lock() {
        let _ = release();
    }
}

pub fn watchdog() {
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(20));
        if let Ok(_guard) = INPUT.lock() {
            if should_auto_release(now()) || !ENABLED.load(Ordering::SeqCst) {
                let _ = release();
            }
        }
    });
}

#[tauri::command]
pub async fn gesture_window(app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("gesture") {
        if enabled {
            return win.set_focus().map_err(|e| e.to_string());
        }
        disable();
        return win.destroy().map_err(|e| e.to_string());
    }
    if enabled {
        tauri::WebviewWindowBuilder::new(
            &app,
            "gesture",
            tauri::WebviewUrl::App("index.html?surface=gesture".into()),
        )
        .title("AresDive · Cámara local")
        .inner_size(300., 260.)
        .always_on_top(true)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .build()
        .map_err(|e| e.to_string())?;
        ENABLED.store(true, Ordering::SeqCst);
    }
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Move { x: f64, y: f64 },
    Scroll { delta: i32 },
    Click,
    DoubleClick,
    RightClick,
    DragStart,
    DragEnd,
    ReleaseAll,
    Stop,
    ConfirmNonSensitive,
    Reject,
    StartListening,
}

#[tauri::command]
pub fn gesture_frame(app: tauri::AppHandle, actions: Vec<Action>) -> Result<bool, String> {
    let state = app.state::<Session>();
    let session = state.0.lock().map_err(|_| "Sesión bloqueada")?;
    let _guard = INPUT.lock().map_err(|_| "Control no disponible")?;
    if !ENABLED.load(Ordering::SeqCst) || actions.len() > 8 {
        return Err("Gestos desactivados.".into());
    }
    record_heartbeat(now());
    let busy = session.is_some();
    if busy {
        release()?;
    }
    for action in actions {
        match action {
            Action::Stop => {
                if let Some(tx) = session.as_ref() {
                    crate::CANCELLED.store(true, Ordering::SeqCst);
                    let _ = tx.send(crate::Control::Stop);
                }
                release()?;
                break;
            }
            Action::ReleaseAll | Action::DragEnd => release()?,
            Action::ConfirmNonSensitive | Action::Reject if busy => {
                let _ = app.emit_to(
                    "command-bar",
                    "gesture:decision",
                    matches!(action, Action::ConfirmNonSensitive),
                );
            }
            _ if busy => continue,
            Action::Move { x, y } if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) => {
                input::mouse(
                    MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                    0,
                    (x * 65535.).round() as i32,
                    (y * 65535.).round() as i32,
                )?;
            }
            Action::DragStart if !BUTTON_HELD.load(Ordering::SeqCst) => {
                drag_start()?;
            }
            _ if BUTTON_HELD.load(Ordering::SeqCst) => continue,
            // The first pinch already sent one click. Windows groups the second.
            Action::Click | Action::DoubleClick => input::mouse_click(false)?,
            Action::RightClick => input::mouse_click(true)?,
            Action::Scroll { delta } => input::wheel(0, delta.clamp(-3, 3))?,
            Action::StartListening => {
                let _ = app.emit_to("command-bar", "voice:toggle", ());
            }
            _ => {}
        }
    }
    Ok(busy)
}

#[cfg(test)]
pub(crate) fn check_fixture_timeout() {
    use std::time::{Duration, Instant};
    struct Cleanup;
    impl Drop for Cleanup {
        fn drop(&mut self) {
            disable();
        }
    }
    let _cleanup = Cleanup;
    assert!(unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } >= 0);
    ENABLED.store(true, Ordering::SeqCst);
    watchdog();
    let start = Instant::now();
    record_heartbeat(now());
    drag_start().unwrap();
    std::thread::sleep(Duration::from_millis(70));
    assert!(unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0);
    while BUTTON_HELD.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(start.elapsed() >= Duration::from_millis(499));
    assert!(!BUTTON_HELD.load(Ordering::SeqCst));
    assert!(unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } >= 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releases_held_button_after_heartbeat_timeout() {
        record_heartbeat(1_000);
        set_button_held(true);
        assert!(!should_auto_release(1_200));
        assert!(should_auto_release(1_500));
        set_button_held(false);
        assert!(!should_auto_release(2_000));
    }
}
