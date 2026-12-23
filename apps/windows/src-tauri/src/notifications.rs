// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use tauri::{Manager, Runtime};
use windows::core::HSTRING;
use windows::Win32::{
    Foundation::HWND,
    UI::{
        Shell::{
            ExtractIconW, Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_TIP, NIIF_LARGE_ICON,
            NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
        },
        WindowsAndMessaging::{DestroyIcon, LoadIconW, HICON, IDI_APPLICATION},
    },
};
static NEXT_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x41520000);
fn write_wide(dest: &mut [u16], text: &str) {
    let limit = dest.len().saturating_sub(1);
    for (slot, c) in dest.iter_mut().take(limit).zip(text.encode_utf16()) {
        *slot = c
    }
}
fn load_brand_hicon() -> Result<(HICON, bool), String> {
    if let Ok(exe) = std::env::current_exe() {
        let exe_path = HSTRING::from(exe.as_os_str());
        let extracted = unsafe { ExtractIconW(None, &exe_path, 0) };
        // ExtractIconW returns > 1 as a valid HICON handle on success.
        if extracted.0 as isize > 1 {
            return Ok((extracted, true));
        }
    }
    unsafe { LoadIconW(None, IDI_APPLICATION) }
        .map(|h| (h, false))
        .map_err(|_| "Icono no disponible".into())
}

fn icon(hwnd: HWND) -> Result<(NOTIFYICONDATAW, bool), String> {
    let mut data = NOTIFYICONDATAW::default();
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    data.uFlags = NIF_ICON | NIF_TIP;
    let (hicon, owned) = load_brand_hicon()?;
    data.hIcon = hicon;
    data.hBalloonIcon = hicon;
    write_wide(&mut data.szTip, "AresDive");
    Ok((data, owned))
}
pub fn show<R: Runtime>(app: &tauri::AppHandle<R>, text: &str) {
    let Some(window) = app.get_webview_window("command-bar") else {
        return;
    };
    let Ok(hwnd) = window.hwnd() else { return };
    let raw = hwnd.0 as isize;
    let body = text.to_string();
    std::thread::spawn(move || {
        let Ok((mut data, owned_icon)) = icon(HWND(raw as *mut _)) else {
            return;
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        }
        if !unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool() {
            if owned_icon {
                unsafe { let _ = DestroyIcon(data.hIcon); }
            }
            return;
        }
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        write_wide(&mut data.szInfoTitle, "AresDive");
        write_wide(&mut data.szInfo, &body);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
        std::thread::sleep(std::time::Duration::from_secs(15));
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            if owned_icon {
                let _ = DestroyIcon(data.hIcon);
            }
        }
    });
}
#[test]
fn desktop_notification_text() {
    let mut value = [0u16; 5];
    write_wide(&mut value, "abcdef");
    assert_eq!(value, [97, 98, 99, 100, 0]);
}

#[test]
fn desktop_notification_registers_with_shell() {
    use windows::{
        core::w,
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WINDOW_STYLE,
        },
    };
    unsafe {
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("AresDive notification test"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
        .expect("ventana temporal");
        let (data, owned) = icon(hwnd).expect("icono");
        let added = Shell_NotifyIconW(NIM_ADD, &data).as_bool();
        if added {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        }
        if owned {
            let _ = DestroyIcon(data.hIcon);
        }
        let _ = DestroyWindow(hwnd);
        assert!(added, "Windows no aceptó el icono de notificación");
    }
}
