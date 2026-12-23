// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Read-only inspection of the foreground window. No values or password names are read.
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTreeWalker,
    UIA_IsDialogPropertyId, UIA_WindowIsModalPropertyId, UIA_PROPERTY_ID,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

/// Classic Win32 dialog box class (`MessageBox`, common dialogs, `DialogBox`).
pub const DIALOG_CLASS: &str = "#32770";
pub const UIA_WINDOW_CONTROL_TYPE: i32 = 50032;

/// True when an accessibility node represents an active modal or alert dialog
/// (classic Win32 `#32770` window, `WindowPattern.IsModal`, or `UIA_IsDialog`).
pub fn is_dialog_node(
    control_type: i32,
    class_name: &str,
    is_dialog_prop: bool,
    is_modal_prop: bool,
) -> bool {
    is_dialog_prop
        || is_modal_prop
        || (control_type == UIA_WINDOW_CONTROL_TYPE && class_name == DIALOG_CLASS)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ElementRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Deserialize, Serialize)]
pub struct Element {
    pub id: u32,
    pub depth: u8,
    pub name: String,
    pub control_type: i32,
    pub password: bool,
    pub automation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<ElementRect>,
    #[serde(default)]
    pub dialog: bool,
}

/// Mask obvious sensitive patterns (emails, long digit runs, API tokens) before sending
/// control names to a model provider. Reduces exposure without replacing the policy gate.
pub fn sanitize_element_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed == "[protegido]" {
        return "[protegido]".into();
    }
    let mut out = String::with_capacity(trimmed.len().min(120));
    for word in trimmed.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        let cleaned = mask_token(word);
        out.push_str(&cleaned);
        if out.chars().count() >= 120 {
            break;
        }
    }
    out.chars().take(120).collect()
}

fn mask_token(word: &str) -> String {
    let core =
        word.trim_matches(|c: char| matches!(c, ',' | ';' | '(' | ')' | '[' | ']' | '"' | '\''));
    // Email pattern: local@domain.tld
    if let Some((local, domain)) = core.split_once('@') {
        if !local.is_empty() && domain.contains('.') && !domain.contains('@') {
            return "[correo]".into();
        }
    }
    // Common secret prefixes
    let lower = core.to_ascii_lowercase();
    if lower.starts_with("sk-")
        || lower.starts_with("pk_")
        || lower.starts_with("ghp_")
        || lower.starts_with("aiza")
        || lower.starts_with("xox")
        || (core.len() >= 24
            && core
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            && core.bytes().any(|b| b.is_ascii_digit())
            && core.bytes().any(|b| b.is_ascii_alphabetic()))
    {
        return "[token]".into();
    }
    // Long digit sequences (phones, cards, IDs)
    let digit_count = core.bytes().filter(|b| b.is_ascii_digit()).count();
    let only_num_punct = core
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'-' | b' ' | b'+' | b'.'));
    if digit_count >= 6 && only_num_punct {
        return "[número]".into();
    }
    word.to_string()
}
#[derive(Deserialize, Serialize)]
pub struct Observation {
    pub process_id: u32,
    pub elements: Vec<Element>,
    pub truncated: bool,
}

struct ComGuard;
impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

pub(crate) fn ensure_writable_focus(hwnd: HWND) -> Result<(), String> {
    let error = "No se pudo verificar que el campo activo admita texto sin protección.";
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|_| error)?;
        let _com = ComGuard;
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|_| error)?;
        let element = automation.GetFocusedElement().map_err(|_| error)?;
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0
            || element.CurrentProcessId().map_err(|_| error)? as u32 != pid
            || element.CurrentIsPassword().map_err(|_| error)?.as_bool()
        {
            return Err(error.into());
        }
    }
    Ok(())
}

pub(crate) fn inspect_window(hwnd: HWND) -> Result<Observation, String> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|_| "No se pudo iniciar UI Automation.")?;
    }
    let _com = ComGuard;
    let mut process_id = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut process_id));
    }
    if process_id == 0 {
        return Err("La ventana ya no está disponible.".into());
    }
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
            .map_err(|_| "No se pudo iniciar UI Automation.")?;
    let root = unsafe { automation.ElementFromHandle(hwnd) }
        .map_err(|_| "No se pudo observar la ventana.")?;
    let walker = unsafe { automation.ControlViewWalker() }
        .map_err(|_| "No se pudo leer el árbol de accesibilidad.")?;
    let mut elements = Vec::new();
    let mut truncated = false;
    walk(&walker, &root, 0, false, &mut elements, &mut truncated)?;
    let mut current_pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut current_pid));
    }
    if current_pid != process_id {
        return Err("La ventana cambió durante la observación.".into());
    }
    Ok(Observation {
        process_id,
        elements,
        truncated,
    })
}

pub(crate) fn optional_element(
    result: windows::core::Result<IUIAutomationElement>,
) -> Result<Option<IUIAutomationElement>, String> {
    match result {
        Ok(element) => Ok(Some(element)),
        // windows-rs represents S_OK with a null interface as an Error with S_OK.
        Err(error) if error.code() == windows::core::HRESULT(0) => Ok(None),
        Err(error) => Err(format!(
            "No se pudo completar la inspección de accesibilidad: {:?}",
            error.code()
        )),
    }
}
/// Create an immutable target binding from a complete native observation.
/// Never use identifiers from protected fields; discard ambiguous AutomationIds.
pub(crate) fn bind_observation(
    hwnd: HWND,
) -> Result<
    (
        crate::executor::Target,
        Observation,
        std::collections::HashMap<u32, String>,
    ),
    String,
> {
    let observation = inspect_window(hwnd)?;
    if observation.truncated {
        return Err("La observación está incompleta.".into());
    }
    let target = crate::executor::Target::bind(hwnd.0 as isize, observation.process_id)
        .map_err(str::to_string)?;
    let mut counts = std::collections::HashMap::<&str, usize>::new();
    for element in &observation.elements {
        if let Some(id) = element.automation_id.as_deref() {
            *counts.entry(id).or_default() += 1;
        }
    }
    let mapping = observation
        .elements
        .iter()
        .filter_map(|element| {
            let id = element.automation_id.as_ref()?;
            (counts.get(id.as_str()) == Some(&1)).then(|| (element.id, id.clone()))
        })
        .collect();
    target.verify().map_err(str::to_string)?;
    Ok((target, observation, mapping))
}

unsafe fn current_bool_property(element: &IUIAutomationElement, prop: UIA_PROPERTY_ID) -> bool {
    unsafe { element.GetCurrentPropertyValue(prop) }
        .ok()
        .and_then(|v| bool::try_from(&v).ok())
        .unwrap_or(false)
}

fn walk(
    walker: &IUIAutomationTreeWalker,
    element: &IUIAutomationElement,
    depth: u8,
    under_dialog: bool,
    output: &mut Vec<Element>,
    truncated: &mut bool,
) -> Result<(), String> {
    const MAX_ELEMENTS: usize = 100;
    const MAX_DEPTH: u8 = 5;
    if output.len() >= MAX_ELEMENTS {
        *truncated = true;
        return Ok(());
    }
    // A failure to identify password fields is treated as sensitive.
    let password = unsafe { element.CurrentIsPassword() }
        .map(|v| v.as_bool())
        .unwrap_or(true);
    let name = if password {
        "[protegido]".into()
    } else {
        unsafe { element.CurrentName() }
            .map(|v| v.to_string())
            .unwrap_or_default()
            .chars()
            .take(256)
            .collect()
    };
    let control_type = unsafe { element.CurrentControlType() }
        .map(|v| v.0)
        .unwrap_or(0);
    let dialog = if password {
        false
    } else {
        let class_name = unsafe { element.CurrentClassName() }
            .map(|v| v.to_string())
            .unwrap_or_default();
        let is_dialog_prop = unsafe { current_bool_property(element, UIA_IsDialogPropertyId) };
        let is_modal_prop = unsafe { current_bool_property(element, UIA_WindowIsModalPropertyId) };
        under_dialog || is_dialog_node(control_type, &class_name, is_dialog_prop, is_modal_prop)
    };
    let automation_id = if password {
        None
    } else {
        unsafe { element.CurrentAutomationId() }
            .ok()
            .map(|id| id.to_string())
            .filter(|id| !id.is_empty() && id.len() <= 256)
    };
    let rect = if password {
        None
    } else {
        unsafe { element.CurrentBoundingRectangle() }
            .ok()
            .and_then(|r| {
                let w = r.right - r.left;
                let h = r.bottom - r.top;
                if w > 0 && h > 0 && w <= 16_384 && h <= 16_384 {
                    Some(ElementRect {
                        x: r.left,
                        y: r.top,
                        w,
                        h,
                    })
                } else {
                    None
                }
            })
    };
    output.push(Element {
        id: output.len() as u32 + 1,
        depth,
        name,
        control_type,
        password,
        automation_id,
        rect,
        dialog,
    });
    let mut child = optional_element(unsafe { walker.GetFirstChildElement(element) })?;
    if depth >= MAX_DEPTH {
        if child.is_some() {
            *truncated = true;
        }
        return Ok(());
    }
    while let Some(node) = child {
        if output.len() >= MAX_ELEMENTS {
            *truncated = true;
            break;
        }
        walk(walker, &node, depth + 1, dialog, output, truncated)?;
        child = optional_element(unsafe { walker.GetNextSiblingElement(&node) })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        os::windows::process::CommandExt,
        process::Command,
        time::{Duration, Instant},
    };
    use windows::{
        core::w,
        Win32::UI::{
            Accessibility::{IUIAutomationValuePattern, UIA_ValuePatternId},
            WindowsAndMessaging::FindWindowW,
        },
    };

    fn find_control(
        walker: &IUIAutomationTreeWalker,
        root: &IUIAutomationElement,
        id: &str,
        depth: u8,
    ) -> Option<IUIAutomationElement> {
        if depth > 6 {
            return None;
        }
        if unsafe { root.CurrentAutomationId() }
            .ok()
            .is_some_and(|value| value.to_string() == id)
        {
            return Some(root.clone());
        }
        let mut next = unsafe { walker.GetFirstChildElement(root) }.ok();
        while let Some(child) = next {
            if let Some(found) = find_control(walker, &child, id, depth + 1) {
                return Some(found);
            }
            next = unsafe { walker.GetNextSiblingElement(&child) }.ok();
        }
        None
    }

    // Capture experiment restricted to the test fixture. Pixel data never leaves
    // the test process; production capture remains disabled until privacy and
    // protected-window handling are implemented.
    fn capture_fixture(hwnd: HWND, expected_pid: u32) -> Result<(u32, u32, Vec<u8>), String> {
        use windows::Win32::{
            Foundation::RECT,
            Graphics::Gdi::{
                CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
                GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
                DIB_RGB_COLORS, HGDIOBJ,
            },
            Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS},
            UI::WindowsAndMessaging::GetWindowRect,
        };
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if pid == 0 || pid != expected_pid {
            return Err("fixture target changed".into());
        }
        let mut rect = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut rect) }.map_err(|e| e.to_string())?;
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 || width > 2048 || height > 2048 {
            return Err("invalid fixture size".into());
        }
        unsafe {
            let dc = GetDC(None);
            if dc.0.is_null() {
                return Err("screen DC unavailable".into());
            }
            let mem = CreateCompatibleDC(Some(dc));
            if mem.0.is_null() {
                ReleaseDC(None, dc);
                return Err("memory DC unavailable".into());
            }
            let bitmap = CreateCompatibleBitmap(dc, width, height);
            if bitmap.0.is_null() {
                let _ = DeleteDC(mem);
                ReleaseDC(None, dc);
                return Err("bitmap unavailable".into());
            }
            let old = SelectObject(mem, HGDIOBJ(bitmap.0));
            let painted = PrintWindow(hwnd, mem, PRINT_WINDOW_FLAGS(2)).as_bool();
            SelectObject(mem, old);
            let mut info = BITMAPINFO::default();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let mut pixels = vec![0u8; width as usize * height as usize * 4];
            let rows = if painted {
                GetDIBits(
                    mem,
                    bitmap,
                    0,
                    height as u32,
                    Some(pixels.as_mut_ptr().cast()),
                    &mut info,
                    DIB_RGB_COLORS,
                )
            } else {
                0
            };
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            let _ = DeleteDC(mem);
            ReleaseDC(None, dc);
            let mut final_pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut final_pid));
            if final_pid != expected_pid || rows != height {
                return Err("fixture capture failed".into());
            }
            Ok((width as u32, height as u32, pixels))
        }
    }
    struct Child(std::process::Child);
    impl Drop for Child {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn sanitize_masks_emails_numbers_and_tokens() {
        assert_eq!(sanitize_element_name("[protegido]"), "[protegido]");
        assert_eq!(
            sanitize_element_name("Enviar a user@example.com ahora"),
            "Enviar a [correo] ahora"
        );
        assert_eq!(
            sanitize_element_name("Tarjeta 4111-1111-1111-1111"),
            "Tarjeta [número]"
        );
        assert_eq!(
            sanitize_element_name("Clave sk-proj1234567890abcdef"),
            "Clave [token]"
        );
        assert!(sanitize_element_name(&"a".repeat(200)).chars().count() <= 120);
        assert_eq!(sanitize_element_name("Guardar cambios"), "Guardar cambios");
    }

    #[test]
    fn uia_traversal_errors_fail_closed() {
        let no_element = Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            0,
        )));
        assert!(optional_element(no_element).unwrap().is_none());
        let unavailable = Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            0x80040201u32 as i32,
        )));
        assert!(optional_element(unavailable).is_err());
    }

    #[test]
    fn detects_classic_win32_and_modern_uia_dialogs() {
        assert!(is_dialog_node(
            UIA_WINDOW_CONTROL_TYPE,
            "#32770",
            false,
            false
        ));
        assert!(!is_dialog_node(50000, "#32770", false, false));
        assert!(is_dialog_node(50033, "Chrome_WidgetWin_1", true, false));
        assert!(is_dialog_node(
            UIA_WINDOW_CONTROL_TYPE,
            "CustomModal",
            false,
            true
        ));
        assert!(!is_dialog_node(
            UIA_WINDOW_CONTROL_TYPE,
            "Notepad",
            false,
            false
        ));
    }
    #[test]
    #[ignore = "requires interactive Windows desktop, temporarily moves pointer inside fixture"]
    fn pointer_fixture_window() {
        use windows::Win32::{
            Foundation::POINT,
            Graphics::Gdi::ClientToScreen,
            UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, SetCursorPos},
        };
        let child = Child(
            Command::new(std::env::var("ARES_FIXTURE_POWERSHELL").unwrap())
                .args(["-NoProfile", "-STA", "-File"])
                .arg(std::env::var("ARES_FIXTURE_SCRIPT").unwrap())
                .env("ARESDIVE_FIXTURE_NO_PASSWORD", "1")
                .creation_flags(0x08000000)
                .spawn()
                .unwrap(),
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        let hwnd = loop {
            if let Ok(h) = unsafe { FindWindowW(None, w!("AresDive UIA Capture Fixture")) } {
                if unsafe { GetForegroundWindow() } == h {
                    break h;
                }
            }
            assert!(Instant::now() < deadline, "fixture did not take focus");
            std::thread::sleep(Duration::from_millis(100));
        };
        let target = crate::executor::Target::bind(hwnd.0 as isize, child.0.id()).unwrap();
        let mut point = POINT { x: 370, y: 180 };
        let mut original = POINT::default();
        unsafe {
            assert!(ClientToScreen(hwnd, &mut point).as_bool());
            GetCursorPos(&mut original).unwrap();
        }
        struct Restore(POINT);
        impl Drop for Restore {
            fn drop(&mut self) {
                unsafe {
                    let _ = SetCursorPos(self.0.x, self.0.y);
                }
            }
        }
        let _restore = Restore(original);
        let (x, y) = (point.x, point.y);
        let end = x + 25;
        for line in [
            format!("move {x} {y}"),
            format!("scroll {x} {y} 0 -1"),
            format!("double {x} {y}"),
            format!("drag {x} {y} {end} {y}"),
        ] {
            target.verify().unwrap();
            assert_eq!(unsafe { GetForegroundWindow() }, hwnd);
            crate::input::execute(target.hwnd, &line).unwrap();
        }
        unsafe {
            GetCursorPos(&mut point).unwrap();
        }
        assert_eq!((point.x, point.y), (end, y));
        assert_eq!(unsafe { GetForegroundWindow() }, hwnd);
        crate::gestures::check_fixture_timeout();
        assert!(crate::input::execute(target.hwnd, "move -2147483648 0").is_err());
    }

    #[test]
    #[ignore = "requires a Windows desktop and fixture variables"]
    fn captures_fixture_without_protected_fields() {
        let powershell = std::env::var("ARES_FIXTURE_POWERSHELL").unwrap();
        let script = std::env::var("ARES_FIXTURE_SCRIPT").unwrap();
        let child = Command::new(powershell)
            .args(["-NoProfile", "-STA", "-File"])
            .arg(script)
            .env("ARESDIVE_FIXTURE_HIDDEN", "1")
            .env("ARESDIVE_FIXTURE_NO_PASSWORD", "1")
            .creation_flags(0x08000000)
            .spawn()
            .unwrap();
        let child = Child(child);
        let deadline = Instant::now() + Duration::from_secs(15);
        let hwnd = loop {
            if let Ok(hwnd) = unsafe { FindWindowW(None, w!("AresDive UIA Capture Fixture")) } {
                break hwnd;
            }
            assert!(Instant::now() < deadline, "fixture did not appear");
            std::thread::sleep(Duration::from_millis(100));
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        let preview = loop {
            match crate::capture::capture_window(hwnd) {
                Ok(preview) => break preview,
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(100))
                }
                Err(error) => panic!("guarded local capture: {error}"),
            }
        };
        assert_eq!(preview.process_id, child.0.id());
        assert!(preview.width > 0 && preview.height > 0);
        assert!(preview.data_url.starts_with("data:image/png;base64,"));
    }
    #[test]
    #[ignore = "requires desktop and ARES_FIXTURE_POWERSHELL, ARES_FIXTURE_SCRIPT, ARES_FIXTURE_PYTHON and ARES_FIXTURE_BRAIN"]
    fn inspects_fixture_window() {
        let powershell =
            std::env::var("ARES_FIXTURE_POWERSHELL").expect("set ARES_FIXTURE_POWERSHELL");
        let script = std::env::var("ARES_FIXTURE_SCRIPT").expect("set ARES_FIXTURE_SCRIPT");
        let child = Command::new(powershell)
            .args(["-NoProfile", "-STA", "-File"])
            .arg(script)
            .env("ARESDIVE_FIXTURE_HIDDEN", "1")
            .creation_flags(0x08000000)
            .spawn()
            .expect("start fixture");
        let _child = Child(child);
        let deadline = Instant::now() + Duration::from_secs(15);
        let hwnd = loop {
            if let Ok(hwnd) = unsafe { FindWindowW(None, w!("AresDive UIA Fixture")) } {
                break hwnd;
            }
            assert!(Instant::now() < deadline, "fixture window did not appear");
            std::thread::sleep(Duration::from_millis(100));
        };
        let (width, height, pixels) =
            capture_fixture(hwnd, _child.0.id()).expect("capture fixture");
        assert_eq!(pixels.len(), width as usize * height as usize * 4);
        let first = &pixels[..3];
        assert!(
            pixels.chunks_exact(4).any(|pixel| &pixel[..3] != first),
            "capture lacked visible detail"
        );
        assert!(capture_fixture(hwnd, _child.0.id().wrapping_add(1)).is_err());
        let refusal = crate::capture::capture_window(hwnd)
            .err()
            .expect("capture must reject password fields");
        assert!(
            refusal.contains("campo protegido"),
            "unexpected refusal: {refusal}"
        );
        let (_target, result, mapping) = bind_observation(hwnd).expect("bind fixture observation");
        assert!(_target.executable().unwrap().ends_with("pwsh.exe"));
        assert!(mapping.values().any(|id| id == "name_input"));
        assert!(mapping.values().any(|id| id == "save_button"));
        assert!(!mapping.values().any(|id| id == "password_input"));
        assert_eq!(result.process_id, _child.0.id());
        assert!(!result.elements.is_empty());
        assert!(result
            .elements
            .iter()
            .any(|element| element.name == "Guardar prueba"));
        assert!(result
            .elements
            .iter()
            .any(|element| element.password && element.name == "[protegido]")); // Test-only UIA actions, restricted to the freshly spawned fixture process.
                                                                                // This does not enable a production executor or bypass its policy gate.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        let _com = ComGuard;
        let automation: IUIAutomation =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.unwrap();
        let root = unsafe { automation.ElementFromHandle(hwnd) }.unwrap();
        let walker = unsafe { automation.ControlViewWalker() }.unwrap();
        let name = find_control(&walker, &root, "name_input", 0).expect("accessible name input");
        assert_eq!(
            unsafe { name.CurrentProcessId() }.unwrap() as u32,
            _child.0.id()
        );
        assert!(!unsafe { name.CurrentIsPassword() }.unwrap().as_bool());
        let value: IUIAutomationValuePattern =
            unsafe { name.GetCurrentPatternAs(UIA_ValuePatternId) }.unwrap();
        let save = find_control(&walker, &root, "save_button", 0).expect("accessible save button");
        assert_eq!(
            unsafe { save.CurrentProcessId() }.unwrap() as u32,
            _child.0.id()
        );

        // Run the disposable brain and submit a real user request through its WebSocket.
        let python = std::env::var("ARES_FIXTURE_PYTHON").expect("set ARES_FIXTURE_PYTHON");
        let brain_script = std::env::var("ARES_FIXTURE_BRAIN").expect("set ARES_FIXTURE_BRAIN");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let fixture_token = crate::brain_ipc::fixture_token();
        let brain = Command::new(python)
            .arg(brain_script)
            .arg(port.to_string())
            .env("ARESDIVE_TOKEN", &fixture_token)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::inherit())
            .creation_flags(0x08000000)
            .spawn()
            .expect("start fixture brain");
        let _brain = Child(brain);
        use tauri::Listener;
        use tauri::Manager;
        let app = tauri::test::mock_app();
        app.manage(crate::confirmation::ConfirmationAnchor::default());
        app.manage(crate::settings::AppearanceState::default());
        let handle = app.handle().clone();
        let (confirmation_tx, confirmation_rx) = std::sync::mpsc::channel();
        let observed_confirmations = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let observed_commands = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let confirmations_for_events = observed_confirmations.clone();
        let commands_for_events = observed_commands.clone();
        let listener = handle.listen("brain-event", move |event| {
            if let Ok(payload) = serde_json::from_str::<serde_json::Value>(event.payload()) {
                if payload["type"] == "confirm_request" {
                    if let Ok(mut events) = confirmations_for_events.lock() {
                        events.push(payload.clone());
                    }
                    let _ = confirmation_tx.send(crate::Control::Confirm(
                        payload["id"].as_str().unwrap_or_default().to_string(),
                        true,
                        false,
                    ));
                } else if payload["type"] == "command" {
                    if let Ok(mut events) = commands_for_events.lock() {
                        events.push(payload);
                    }
                }
            }
        });
        let target = crate::executor::Target::bind(hwnd.0 as isize, _child.0.id()).unwrap();
        assert!(
            crate::executor::Target::bind(hwnd.0 as isize, _child.0.id().wrapping_add(1)).is_err()
        );
        use crate::executor::{execute, Action};
        assert!(execute(
            target.with_wrong_creation(),
            Action::SetText {
                id: "name_input".into(),
                text: "Ares".into()
            },
            || false
        )
        .is_err());
        assert!(execute(
            target,
            Action::SetText {
                id: "password_input".into(),
                text: "x".into()
            },
            || false
        )
        .is_err());

        let app_name = target.executable().unwrap();
        let window = format!("{}:{}", target.process_id, target.hwnd);
        let observation = result.elements.iter()
            .filter(|element| mapping.contains_key(&element.id))
            .map(|element| serde_json::json!({"id": element.id, "name": element.name, "control_type": element.control_type}))
            .collect();
        let approved_elements = mapping.clone();
        crate::stop_hook::clear();
        crate::run_session(
            &handle,
            &fixture_token,
            "Escribe Ares en Nombre y guarda la prueba",
            confirmation_rx,
            Some((target, observation, 1, mapping, app_name, window, std::collections::HashMap::new())),
            true,
            false,
            0,
            serde_json::json!({"type":"provider_config", "provider":"Ollama", "model":"fixture", "endpoint":"http://127.0.0.1:11434", "key":"", "region":"", "project":"", "api_version":""}),
            &format!("ws://127.0.0.1:{port}/ws"),
        ).expect("Tauri task cycle should finish through the fixture brain");
        handle.unlisten(listener);
        if std::env::var_os("ARES_TEST_NOTEPAD").is_some() {
            use serde_json::json;
            let (tx, rx) = std::sync::mpsc::channel();
            let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let captured = seen.clone();
            let monitor = handle.listen("brain-event", move |event| {
                let v: serde_json::Value = serde_json::from_str(event.payload()).unwrap();
                if v["type"] == "confirm_request" {
                    let valid = v["target"]["app"] == "notepad.exe"
                        && matches!(v["action"].as_str(), Some("type \"hola\"" | "press CTRL+S"));
                    let _ = tx.send(crate::Control::Confirm(
                        v["id"].as_str().unwrap().into(),
                        valid,
                        false,
                    ));
                }
                if v["type"] == "command" {
                    captured.lock().unwrap().push(v);
                }
            });
            let app_name = target.executable().unwrap();
            let window = format!("{}:{}", target.process_id, target.hwnd);
            crate::run_session(&handle,&fixture_token,"Abre el Bloc de notas, escribe hola y guárdalo",rx,
                Some((target,vec![],1,Default::default(),app_name,window,Default::default())),true,true,0,
                json!({"type":"provider_config","provider":"Ollama","model":"fixture","endpoint":"http://127.0.0.1:11434","key":"","region":"","project":"","api_version":""}),
                &format!("ws://127.0.0.1:{port}/ws")).unwrap();
            handle.unlisten(monitor);
            let commands = seen.lock().unwrap();
            assert_eq!(commands.len(), 4, "{commands:?}");
            assert_eq!(commands[0]["target"]["app"], "pwsh.exe");
            assert!(commands[1..]
                .iter()
                .all(|v| v["target"]["app"] == "notepad.exe"));
            let title = crate::dictate::title(unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow()
            });
            let path = handle.path().document_dir().unwrap().join("AresDive");
            let note = std::fs::read_dir(path)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .find(|p| {
                    p.file_stem().is_some_and(|s| {
                        s.to_string_lossy().starts_with("Nota-")
                            && title.contains(s.to_string_lossy().as_ref())
                    })
                })
                .unwrap();
            assert_eq!(std::fs::read_to_string(&note).unwrap(), "hola");
            println!("Transferencia y archivo verificados: {}", note.display());
        }
        // Exercise the real authenticated /live endpoint with an in-memory image.
        // The fixture contains a password control, so never capture that window.
        use base64::Engine;
        let mut live = crate::brain_ipc::connect_and_auth(
            &format!("ws://127.0.0.1:{port}/live"),
            &fixture_token,
            Duration::from_secs(5),
        )
        .unwrap();
        let live_target = serde_json::json!({"device":"local-win","app":target.executable().unwrap(),
            "window":format!("{}:{}", target.process_id,target.hwnd)});
        let config =
            serde_json::json!({"provider":"OpenAI","model":"fixture","key":"","endpoint":"","live_voice":true});
        let intent = "Describe la prueba";
        let request = crate::live_client::start(&config, intent, &live_target, 1).unwrap();
        crate::send(&mut live, &request).unwrap();
        let receive = |socket: &mut crate::brain_ipc::BrainSocket| -> serde_json::Value {
            serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap()
        };
        assert_eq!(receive(&mut live)["type"], "live_ready");
        let mic = crate::live_client::Microphone::begin("fixture").unwrap();
        for _ in 0..5 {
            crate::live_client::live_pcm("fixture".into(), vec![0; 3200]).unwrap();
            mic.drain(&mut live, true).unwrap();
        }
        drop(mic);
        let data =
            base64::engine::general_purpose::STANDARD.encode(include_bytes!("../../icons/32x32.png"));
        crate::send(
            &mut live,
            &serde_json::json!({"type":"frame","data_url":format!("data:image/png;base64,{data}")}),
        )
        .unwrap();
        crate::send(
            &mut live,
            &serde_json::json!({"type":"intent","text":intent}),
        )
        .unwrap();
        let reply = receive(&mut live);
        assert_eq!(reply["type"], "live_transcript");
        assert_eq!(reply["text"], "Cuadro recibido");
        let audio = receive(&mut live);
        assert_eq!(audio["type"], "live_audio");
        assert_eq!(audio["sample_rate"], 24_000);
        crate::send(&mut live, &crate::envelope("stop")).unwrap();
        assert_eq!(receive(&mut live)["state"], "idle");
        let name_index = approved_elements
            .iter()
            .find(|(_, id)| id.as_str() == "name_input")
            .unwrap()
            .0;
        let save_index = approved_elements
            .iter()
            .find(|(_, id)| id.as_str() == "save_button")
            .unwrap()
            .0;
        let expected_actions = [
            format!("type #{name_index} \"Ares\""),
            format!("press #{save_index}"),
        ];
        let expected_commands = [
            expected_actions[0].clone(),
            expected_actions[1].clone(),
            "done \"Guardado\"".to_string(),
        ];
        let confirmations = observed_confirmations.lock().unwrap();
        assert_eq!(confirmations.len(), 2);
        assert_eq!(
            confirmations
                .iter()
                .map(|event| event["risk"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["R2", "R2"]
        );
        assert_eq!(
            confirmations
                .iter()
                .map(|event| event["action"].as_str().unwrap())
                .collect::<Vec<_>>(),
            expected_actions
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );
        drop(confirmations);
        let commands = observed_commands.lock().unwrap();
        assert_eq!(
            commands
                .iter()
                .map(|event| event["line"].as_str().unwrap())
                .collect::<Vec<_>>(),
            expected_commands
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );
        drop(commands);
        assert_eq!(unsafe { value.CurrentValue() }.unwrap().to_string(), "Ares");
        let limit = Instant::now() + Duration::from_secs(3);
        loop {
            let label = find_control(&walker, &root, "result_label", 0).expect("result label");
            if unsafe { label.CurrentName() }.unwrap().to_string() == "Guardado: Ares" {
                break;
            }
            assert!(
                Instant::now() < limit,
                "fixture did not confirm the saved value"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
