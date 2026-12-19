//! Read-only inspection of the foreground window. No values or password names are read.
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTreeWalker,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

#[derive(Deserialize, Serialize)]
pub struct Element {
    pub id: u32,
    pub depth: u8,
    pub name: String,
    pub control_type: i32,
    pub password: bool,
    pub automation_id: Option<String>,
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
        return Err("La ventana ya no estÃƒÂ¡ disponible.".into());
    }
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
            .map_err(|_| "No se pudo iniciar UI Automation.")?;
    let root = unsafe { automation.ElementFromHandle(hwnd) }
        .map_err(|_| "No se pudo observar la ventana.")?;
    let walker = unsafe { automation.ControlViewWalker() }
        .map_err(|_| "No se pudo leer el ÃƒÂ¡rbol de accesibilidad.")?;
    let mut elements = Vec::new();
    let mut truncated = false;
    walk(&walker, &root, 0, &mut elements, &mut truncated)?;
    let mut current_pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut current_pid));
    }
    if current_pid != process_id {
        return Err("La ventana cambiÃƒÂ³ durante la observaciÃƒÂ³n.".into());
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
            "No se pudo completar la inspecciÃƒÂ³n de accesibilidad: {:?}",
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
        return Err("La observaciÃƒÂ³n estÃƒÂ¡ incompleta.".into());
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

fn walk(
    walker: &IUIAutomationTreeWalker,
    element: &IUIAutomationElement,
    depth: u8,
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
    let automation_id = if password {
        None
    } else {
        unsafe { element.CurrentAutomationId() }
            .ok()
            .map(|id| id.to_string())
            .filter(|id| !id.is_empty() && id.len() <= 256)
    };
    output.push(Element {
        id: output.len() as u32 + 1,
        depth,
        name,
        control_type,
        password,
        automation_id,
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
        walk(walker, &node, depth + 1, output, truncated)?;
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
        let name_id = *mapping
            .iter()
            .find(|(_, id)| id.as_str() == "name_input")
            .unwrap()
            .0;
        let save_id = *mapping
            .iter()
            .find(|(_, id)| id.as_str() == "save_button")
            .unwrap()
            .0;
        let brain = Command::new(python)
            .arg(brain_script)
            .arg(port.to_string())
            .env("ARESDIVE_TOKEN", "fixture-test-only")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(0x08000000)
            .spawn()
            .expect("start fixture brain");
        let _brain = Child(brain);
        use tungstenite::{client::IntoClientRequest, connect, Message};
        let limit = Instant::now() + Duration::from_secs(15);
        let mut socket = loop {
            let mut request = format!("ws://127.0.0.1:{port}/ws")
                .into_client_request()
                .unwrap();
            request
                .headers_mut()
                .insert("Authorization", "Bearer fixture-test-only".parse().unwrap());
            match connect(request) {
                Ok((socket, _)) => break socket,
                Err(_) if Instant::now() < limit => std::thread::sleep(Duration::from_millis(100)),
                Err(error) => panic!("brain connection failed: {error}"),
            }
        };
        if let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_mut() {
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
        }
        fn send_json(
            socket: &mut tungstenite::WebSocket<
                tungstenite::stream::MaybeTlsStream<std::net::TcpStream>,
            >,
            message: serde_json::Value,
        ) {
            socket
                .send(Message::Text(message.to_string().into()))
                .unwrap();
        }
        fn receive_json(
            socket: &mut tungstenite::WebSocket<
                tungstenite::stream::MaybeTlsStream<std::net::TcpStream>,
            >,
        ) -> serde_json::Value {
            let message = socket.read().unwrap();
            serde_json::from_str(message.to_text().unwrap()).unwrap()
        }
        let mut hello = crate::envelope("hello");
        hello["platform"] = serde_json::json!("windows");
        hello["capabilities"] = serde_json::json!(["background"]);
        send_json(&mut socket, hello);
        assert_eq!(receive_json(&mut socket)["state"], "idle");
        let mut task = crate::envelope("task_start");
        task["text"] = serde_json::json!("Escribe Ares en Nombre y guarda la prueba");
        task["mode"] = serde_json::json!("background");
        task["target"] = serde_json::json!({"device":"local-win", "app":"fixture", "window":_child.0.id().to_string()});
        task["frame_epoch"] = serde_json::json!(1);
        task["observation"] = serde_json::Value::Array(result.elements.iter()
            .filter(|element| mapping.contains_key(&element.id))
            .map(|element| serde_json::json!({"id": element.id, "name": element.name, "control_type": element.control_type}))
            .collect());
        send_json(&mut socket, task);
        let thinking = receive_json(&mut socket);
        assert_eq!(thinking["state"], "thinking");
        let snapshot = crate::binding::Snapshot {
            target: crate::executor::Target::bind(hwnd.0 as isize, _child.0.id()).unwrap(),
            task: thinking["task"].as_str().unwrap().to_owned(),
            app: "fixture".into(),
            window: _child.0.id().to_string(),
            epoch: 1,
            elements: mapping,
        };
        for (index, expected) in [
            format!("type #{name_id} \"Ares\""),
            format!("press #{save_id}"),
            "done \"Guardado\"".to_string(),
        ]
        .iter()
        .enumerate()
        {
            let mut approved = None;
            if index < 2 {
                let confirm = receive_json(&mut socket);
                assert_eq!(confirm["type"], "confirm_request");
                assert_eq!(confirm["risk"], "R3");
                assert_eq!(confirm["action"], expected.as_str());
                let mut response = crate::envelope("confirm_response");
                response["request_id"] = confirm["id"].clone();
                response["accepted"] = serde_json::json!(true);
                approved = Some(confirm);
                send_json(&mut socket, response);
            }
            let command = receive_json(&mut socket);
            assert_eq!(command["type"], "command");
            assert_eq!(command["line"], expected.as_str());
            assert_eq!(command["frame_epoch"], 1);
            assert_eq!(command["target"]["window"], _child.0.id().to_string());
            // These actions run exclusively inside this test against the fixture PID.
            if index < 2 {
                if index == 0 {
                    use crate::executor::{execute, Action, Target};
                    assert!(Target::bind(hwnd.0 as isize, _child.0.id().wrapping_add(1)).is_err());
                    assert!(execute(
                        snapshot.target.with_wrong_creation(),
                        Action::SetText {
                            id: "name_input".into(),
                            text: "Ares".into()
                        },
                        || false
                    )
                    .is_err());
                    assert!(execute(
                        snapshot.target,
                        Action::SetText {
                            id: "password_input".into(),
                            text: "x".into()
                        },
                        || false
                    )
                    .is_err());
                }
                let mut changed_snapshot = snapshot.clone();
                changed_snapshot.elements.insert(
                    if index == 0 { name_id } else { save_id },
                    "stale-control".into(),
                );
                let mut changed_approval = approved.clone();
                assert!(crate::binding::execute_approved(
                    &changed_snapshot,
                    &command,
                    &mut changed_approval,
                    false,
                    || false
                )
                .is_err());
                let mut stale = command.clone();
                stale["frame_epoch"] = serde_json::json!(2);
                let mut stale_approval = approved.clone();
                assert!(crate::binding::execute_approved(
                    &snapshot,
                    &stale,
                    &mut stale_approval,
                    false,
                    || false
                )
                .is_err());
                let mut cancelled_approval = approved.clone();
                assert!(crate::binding::execute_approved(
                    &snapshot,
                    &command,
                    &mut cancelled_approval,
                    false,
                    || true
                )
                .is_err());
                crate::binding::execute_approved(&snapshot, &command, &mut approved, false, || false)
                    .unwrap();
                assert!(crate::binding::execute_approved(
                    &snapshot,
                    &command,
                    &mut approved,
                    false,
                    || false
                )
                .is_err());
                if index == 0 {
                    assert_eq!(unsafe { value.CurrentValue() }.unwrap().to_string(), "Ares");
                }
            }
            let mut result = crate::envelope("command_result");
            result["cmd_id"] = command["id"].clone();
            result["ok"] = serde_json::json!(true);
            send_json(&mut socket, result);
        }
        assert_eq!(receive_json(&mut socket)["state"], "done");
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
