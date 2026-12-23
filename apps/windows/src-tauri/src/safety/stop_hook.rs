// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Global emergency stop: observe only non-injected Escape transitions.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
    LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP,
    WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_SYSKEYUP,
    WM_XBUTTONDOWN,
};

/// Tag placed in `dwExtraInfo` of AresDive's own `SendInput` records (`"ARESDI"`),
/// ported from Freefall's `OUR_TAG` / `EXTRA_INFO` pattern so low-level hooks can
/// distinguish agent-injected input from human or assistive-tool input.
pub(crate) const ARESDIVE_EXTRA_INFO: usize = 0x4152_4553_4449;

static STOP: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
static WATCHED_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static HUMAN_INPUT: AtomicBool = AtomicBool::new(false);
static SESSION_STOP_TX: std::sync::OnceLock<std::sync::mpsc::SyncSender<()>> =
    std::sync::OnceLock::new();
static KEYS: Mutex<KeyState> = Mutex::new(KeyState {
    down: false,
    previous: None,
});

struct KeyState {
    down: bool,
    previous: Option<u32>,
}
impl KeyState {
    fn event(&mut self, key: u32, down: bool, injected: bool, at: u32) -> bool {
        if key != 27 || injected {
            return false;
        }
        if !down {
            self.down = false;
            return false;
        }
        if self.down {
            return false;
        }
        self.down = true;
        let double = self
            .previous
            .is_some_and(|last| at.wrapping_sub(last) <= 1000);
        self.previous = if double { None } else { Some(at) };
        double
    }
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP) {
            let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            let is_agent = event.dwExtraInfo == ARESDIVE_EXTRA_INFO;
            let is_injected = is_agent || (event.flags.0 & LLKHF_INJECTED.0 != 0);
            if !is_injected && target_is_foreground() {
                HUMAN_INPUT.store(true, Ordering::SeqCst);
            }
            if let Ok(mut keys) = KEYS.try_lock() {
                if keys.event(
                    event.vkCode,
                    matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN),
                    is_injected,
                    event.time,
                ) {
                    crate::desktop::stop_speech();
                    STOP.store(true, Ordering::SeqCst);
                    if let Some(tx) = SESSION_STOP_TX.get() {
                        let _ = tx.try_send(());
                    }
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if matches!(
            msg,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL
        ) {
            let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            let is_agent = event.dwExtraInfo == ARESDIVE_EXTRA_INFO;
            if !is_agent && event.flags & LLMHF_INJECTED == 0 && target_is_foreground() {
                HUMAN_INPUT.store(true, Ordering::SeqCst);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn target_is_foreground() -> bool {
    let target = WATCHED_PID.load(Ordering::SeqCst);
    if target == 0 || target == unsafe { GetCurrentProcessId() } {
        return false;
    }
    let hwnd = unsafe { GetForegroundWindow() };
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process)) };
    process == target
}

pub fn start() {
    std::thread::spawn(|| unsafe {
        let Ok(keyboard) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), None, 0) else {
            return;
        };
        let Ok(mouse) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0) else {
            let _ = UnhookWindowsHookEx(keyboard);
            return;
        };
        READY.store(true, Ordering::SeqCst);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        READY.store(false, Ordering::SeqCst);
        let _ = UnhookWindowsHookEx(keyboard);
        let _ = UnhookWindowsHookEx(mouse);
    });
}
pub fn set_session_stop_notifier(tx: std::sync::mpsc::SyncSender<()>) {
    let _ = SESSION_STOP_TX.set(tx);
}

pub fn available() -> bool {
    READY.load(Ordering::SeqCst)
}
pub fn clear() {
    STOP.store(false, Ordering::SeqCst);
    HUMAN_INPUT.store(false, Ordering::SeqCst);
    WATCHED_PID.store(0, Ordering::SeqCst);
}
pub fn watch_process(pid: u32) {
    HUMAN_INPUT.store(false, Ordering::SeqCst);
    WATCHED_PID.store(pid, Ordering::SeqCst);
}
pub fn take_human_input() -> bool {
    HUMAN_INPUT.load(Ordering::SeqCst)
}
pub fn is_stopped() -> bool {
    STOP.load(Ordering::SeqCst)
}
pub fn take_stop() -> bool {
    STOP.swap(false, Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn installs_global_hook() {
        start();
        for _ in 0..50 {
            if available() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("could not install global keyboard hook");
    }
    #[test]
    fn only_two_physical_escape_presses_trigger_stop() {
        let mut keys = KeyState {
            down: false,
            previous: None,
        };
        assert!(!keys.event(27, true, true, 10));
        assert!(!keys.event(27, true, false, 20));
        assert!(!keys.event(27, true, false, 30));
        assert!(!keys.event(27, false, false, 40));
        assert!(keys.event(27, true, false, 500));
        assert!(!keys.event(27, false, false, 510));
        assert!(!keys.event(27, true, false, 2000));
    }
}
