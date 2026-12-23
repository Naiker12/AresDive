// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! UIA worker operations. The Tauri process invokes these in a short-lived child,
//! so a blocked UI Automation provider can be terminated by cancelling the child.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Write};
use std::os::windows::io::AsRawHandle;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::{
    core::BSTR,
    Win32::{
        Foundation::{CloseHandle, FILETIME, HWND},
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_MULTITHREADED,
        },
        System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        UI::{
            Accessibility::{
                CUIAutomation, IUIAutomation, IUIAutomationElement,
                IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern,
                IUIAutomationLegacyIAccessiblePattern, IUIAutomationSelectionItemPattern,
                IUIAutomationTogglePattern, IUIAutomationTreeWalker, IUIAutomationValuePattern,
                UIA_ExpandCollapsePatternId, UIA_InvokePatternId, UIA_LegacyIAccessiblePatternId,
                UIA_SelectionItemPatternId, UIA_TogglePatternId, UIA_ValuePatternId,
            },
            WindowsAndMessaging::GetWindowThreadProcessId,
        },
    },
};

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Target {
    pub hwnd: isize,
    pub process_id: u32,
    created: u64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Action {
    SetText { id: String, text: String },
    Invoke { id: String },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub(crate) enum WorkerRequest {
    Observe {
        hwnd: isize,
    },
    Inspect {
        hwnd: isize,
    },
    Capture {
        hwnd: isize,
        #[serde(default)]
        faces: bool,
        #[serde(default)]
        text: bool,
    },
    Execute {
        target: Target,
        index: u32,
        expected_id: String,
        action: Action,
    },
    Drive {
        target: Target,
        command: String,
        #[serde(default)]
        pointer_speed: u16,
    },
}

#[derive(Serialize, Deserialize)]
pub(crate) struct WorkerResponse {
    pub ok: bool,
    pub data: Option<Value>,
    pub error: Option<String>,
}

pub(crate) fn worker_main() {
    if !is_child_of_same_executable() {
        let _ = std::io::stdout()
            .write_all(br#"{"ok":false,"data":null,"error":"Trabajador UIA no autorizado."}"#);
        std::process::exit(2);
    }
    let mut input = String::new();
    let result = std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|_| "No se pudo leer la solicitud UIA.".to_string())
        .and_then(|_| {
            serde_json::from_str::<WorkerRequest>(&input)
                .map_err(|_| "Solicitud UIA inválida.".to_string())
        })
        .and_then(handle_worker_request);
    let response = match result {
        Ok(data) => WorkerResponse {
            ok: true,
            data,
            error: None,
        },
        Err(error) => WorkerResponse {
            ok: false,
            data: None,
            error: Some(error),
        },
    };
    if let Ok(encoded) = serde_json::to_vec(&response) {
        let _ = std::io::stdout().write_all(&encoded);
    }
}

fn is_child_of_same_executable() -> bool {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::GetCurrentProcessId;
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return false;
    };
    let mut entry = PROCESSENTRY32W::default();
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut found_parent = None;
    let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while ok {
        if entry.th32ProcessID == unsafe { GetCurrentProcessId() } {
            found_parent = Some(entry.th32ParentProcessID);
            break;
        }
        ok = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(snapshot) };
    let Some(parent_pid) = found_parent else {
        return false;
    };
    let current = match std::env::current_exe() {
        Ok(path) => path.to_string_lossy().to_lowercase(),
        Err(_) => return false,
    };
    let Ok(parent) = (unsafe {
        windows::Win32::System::Threading::OpenProcess(
            windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            parent_pid,
        )
    }) else {
        return false;
    };
    let mut buffer = vec![0u16; 32768];
    let mut length = buffer.len() as u32;
    let queried = unsafe {
        windows::Win32::System::Threading::QueryFullProcessImageNameW(
            parent,
            windows::Win32::System::Threading::PROCESS_NAME_WIN32,
            windows::core::PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
    }
    .is_ok();
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(parent) };
    queried
        && String::from_utf16(&buffer[..length as usize])
            .is_ok_and(|path| path.to_lowercase() == current)
}

pub(crate) fn handle_worker_request(request: WorkerRequest) -> Result<Option<Value>, String> {
    match request {
        WorkerRequest::Observe { hwnd } => {
            let hwnd = windows::Win32::Foundation::HWND(hwnd as *mut std::ffi::c_void);
            let (target, observation, mapping) = crate::observe::bind_observation(hwnd)?;
            let application = target.executable().map_err(str::to_string)?;
            Ok(Some(serde_json::json!({
                "target": target,
                "observation": observation,
                "mapping": mapping,
                "application": application
            })))
        }
        WorkerRequest::Inspect { hwnd } => {
            let hwnd = windows::Win32::Foundation::HWND(hwnd as *mut std::ffi::c_void);
            let observation = crate::observe::inspect_window(hwnd)?;
            Ok(Some(serde_json::to_value(observation).map_err(|_| {
                "No se pudo serializar la inspección.".to_string()
            })?))
        }
        WorkerRequest::Capture { hwnd, faces, text } => {
            let hwnd = windows::Win32::Foundation::HWND(hwnd as *mut std::ffi::c_void);
            let preview = crate::capture::capture_protected(hwnd, faces, text)?;
            Ok(Some(serde_json::to_value(preview).map_err(|_| {
                "No se pudo serializar la captura.".to_string()
            })?))
        }
        WorkerRequest::Execute {
            target,
            index,
            expected_id,
            action,
        } => {
            target.verify().map_err(str::to_string)?;
            let hwnd = windows::Win32::Foundation::HWND(target.hwnd as *mut std::ffi::c_void);
            let (_, _, mapping) = crate::observe::bind_observation(hwnd)?;
            if mapping.get(&index) != Some(&expected_id) {
                return Err("La observación cambió; vuelve a observar y confirmar.".into());
            }
            target.verify().map_err(str::to_string)?;
            execute(target, action, || false).map_err(str::to_string)?;
            Ok(None)
        }
        WorkerRequest::Drive {
            target,
            command,
            pointer_speed,
        } => {
            target.verify().map_err(str::to_string)?;
            crate::input::execute_cancellable(target.hwnd, &command, pointer_speed, || false)?;
            target.verify().map_err(str::to_string)?;
            Ok(None)
        }
    }
}

/// Run one bounded UIA operation in a child process. Killing that process
/// aborts a provider call that would otherwise block the Tauri session thread.
pub(crate) fn run_worker(
    request: WorkerRequest,
    cancelled: impl Fn() -> bool,
) -> Result<Option<Value>, String> {
    if cancelled() {
        return Err("Tarea detenida.".into());
    }
    let exe =
        std::env::current_exe().map_err(|_| "No se pudo iniciar el trabajador UIA.".to_string())?;
    let mut child = Command::new(exe)
        .arg("--aresdive-uia-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "No se pudo iniciar el trabajador UIA.".to_string())?;
    let job = match WorkerJob::attach(&child) {
        Ok(job) => job,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    };
    let stdout = child.stdout.take().ok_or("Respuesta UIA no disponible.")?;
    let (output_tx, output_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut output = Vec::new();
        let result = std::io::BufReader::new(stdout)
            .read_to_end(&mut output)
            .map(|_| output);
        let _ = output_tx.send(result);
    });
    let payload =
        serde_json::to_vec(&request).map_err(|_| "Solicitud UIA inválida.".to_string())?;
    child
        .stdin
        .take()
        .ok_or("Canal del trabajador UIA no disponible.")?
        .write_all(&payload)
        .map_err(|_| "No se pudo enviar la solicitud UIA.".to_string())?;
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if cancelled() {
            job.terminate();
            let _ = child.kill();
            let _ = child.wait();
            return Err("Tarea detenida; trabajador UIA finalizado.".into());
        }
        if Instant::now() >= deadline {
            job.terminate();
            let _ = child.kill();
            let _ = child.wait();
            return Err("UIA superó el límite de 15 segundos; trabajador finalizado.".into());
        }
        match child.try_wait() {
            Err(_) => {
                job.terminate();
                let _ = child.kill();
                let _ = child.wait();
                return Err("No se pudo consultar el trabajador UIA.".into());
            }
            Ok(Some(status)) => {
                let output = match output_rx.recv_timeout(Duration::from_millis(500)) {
                    Ok(Ok(output)) => output,
                    Ok(Err(_)) => return Err("No se pudo leer UIA.".into()),
                    Err(_) => {
                        job.terminate();
                        return Err("El trabajador UIA no cerró su canal de salida.".into());
                    }
                };
                if !status.success() {
                    return Err("El trabajador UIA terminó con error.".into());
                }
                let response: WorkerResponse = serde_json::from_slice(&output)
                    .map_err(|_| "Respuesta UIA inválida.".to_string())?;
                return if response.ok {
                    Ok(response.data)
                } else {
                    Err(response
                        .error
                        .unwrap_or_else(|| "Falló la operación UIA.".into()))
                };
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
        }
    }
}

struct WorkerJob(windows::Win32::Foundation::HANDLE);

impl WorkerJob {
    fn attach(child: &std::process::Child) -> Result<Self, String> {
        use windows::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_BASIC_LIMIT_INFORMATION,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        let job = unsafe { CreateJobObjectW(None, windows::core::PCWSTR::null()) }
            .map_err(|_| "No se pudo crear el aislamiento del trabajador UIA.".to_string())?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation = JOBOBJECT_BASIC_LIMIT_INFORMATION {
            LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            ..Default::default()
        };
        let configured = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if configured.is_err() {
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(job) };
            return Err("No se pudo configurar el aislamiento del trabajador UIA.".into());
        }
        let process = windows::Win32::Foundation::HANDLE(child.as_raw_handle().cast());
        if unsafe { AssignProcessToJobObject(job, process) }.is_err() {
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(job) };
            return Err("No se pudo aislar el trabajador UIA en un Job Object.".into());
        }
        Ok(Self(job))
    }

    fn terminate(&self) {
        let _ = unsafe { windows::Win32::System::JobObjects::TerminateJobObject(self.0, 1) };
    }
}

impl Drop for WorkerJob {
    fn drop(&mut self) {
        // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE ensures a worker cannot outlive AresDive.
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}
fn creation_time(pid: u32) -> Result<u64, &'static str> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .map_err(|_| "No se puede verificar el proceso.")?;
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    let result =
        unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) };
    let _ = unsafe { CloseHandle(process) };
    result.map_err(|_| "No se puede verificar el proceso.")?;
    Ok(((creation.dwHighDateTime as u64) << 32) | creation.dwLowDateTime as u64)
}

impl Target {
    #[cfg(test)]
    pub(crate) fn with_wrong_creation(self) -> Self {
        Self {
            created: self.created ^ 1,
            ..self
        }
    }
    pub(crate) fn executable(self) -> Result<String, &'static str> {
        use windows::{
            core::PWSTR,
            Win32::System::Threading::{QueryFullProcessImageNameW, PROCESS_NAME_WIN32},
        };
        self.verify()?;
        let handle =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, self.process_id) }
                .map_err(|_| "No se pudo identificar la aplicación.")?;
        let mut buf = vec![0u16; 32768];
        let mut len = buf.len() as u32;
        let result = unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
        };
        let _ = unsafe { CloseHandle(handle) };
        result.map_err(|_| "No se pudo identificar la aplicación.")?;
        self.verify()?;
        let path = String::from_utf16(&buf[..len as usize])
            .map_err(|_| "Nombre de aplicación inválido.")?;
        let name = path
            .rsplit(['\\', '/'])
            .next()
            .filter(|v| !v.is_empty())
            .ok_or("Nombre de aplicación inválido.")?;
        Ok(name.to_lowercase())
    }

    pub(crate) fn verify(self) -> Result<(), &'static str> {
        check_target(self).map(|_| ())
    }
    pub(crate) fn bind(hwnd: isize, process_id: u32) -> Result<Self, &'static str> {
        let created = creation_time(process_id)?;
        let target = Self {
            hwnd,
            process_id,
            created,
        };
        check_target(target)?;
        Ok(target)
    }
}
struct ComGuard;
impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

fn check_target(target: Target) -> Result<HWND, &'static str> {
    let hwnd = HWND(target.hwnd as *mut std::ffi::c_void);
    let mut actual = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut actual));
    }
    if hwnd.0.is_null()
        || actual == 0
        || actual != target.process_id
        || actual == std::process::id()
    {
        return Err("La ventana o el proceso ya no coinciden.");
    }
    if creation_time(actual)? != target.created {
        return Err("El proceso de destino cambió.");
    }
    Ok(hwnd)
}

fn collect(
    walker: &IUIAutomationTreeWalker,
    node: &IUIAutomationElement,
    id: &str,
    depth: u8,
    visited: &mut usize,
    matches: &mut Vec<IUIAutomationElement>,
) -> Result<(), &'static str> {
    *visited += 1;
    if *visited > 500 || depth > 12 {
        return Err("Árbol de accesibilidad demasiado grande.");
    }
    let automation_id =
        unsafe { node.CurrentAutomationId() }.map_err(|_| "No se pudo identificar un control.")?;
    if automation_id.to_string() == id {
        matches.push(node.clone());
    }
    let mut child = crate::observe::optional_element(unsafe { walker.GetFirstChildElement(node) })
        .map_err(|_| "No se pudo recorrer el árbol de accesibilidad.")?;
    while let Some(element) = child {
        collect(walker, &element, id, depth + 1, visited, matches)?;
        child = crate::observe::optional_element(unsafe { walker.GetNextSiblingElement(&element) })
            .map_err(|_| "No se pudo recorrer el árbol de accesibilidad.")?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ElementPatterns {
    pub invoke: bool,
    pub toggle: bool,
    pub selection_item: bool,
    pub expand_collapse: bool,
    pub legacy_default_action: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PressPattern {
    Invoke,
    Toggle,
    Select,
    Expand,
    LegacyDefaultAction,
}

/// Deterministically chooses one UIA press pattern without blind fall-through.
/// Ported from Freefall `clients/windows/src/uia.rs` (`plan_act`).
pub(crate) fn choose_press_pattern(p: ElementPatterns) -> Result<PressPattern, &'static str> {
    if p.invoke {
        Ok(PressPattern::Invoke)
    } else if p.toggle {
        Ok(PressPattern::Toggle)
    } else if p.selection_item {
        Ok(PressPattern::Select)
    } else if p.expand_collapse {
        Ok(PressPattern::Expand)
    } else if p.legacy_default_action {
        Ok(PressPattern::LegacyDefaultAction)
    } else {
        Err("El control no se puede pulsar.")
    }
}

fn query_element_patterns(element: &IUIAutomationElement) -> ElementPatterns {
    unsafe {
        ElementPatterns {
            invoke: element
                .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                .is_ok(),
            toggle: element
                .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                .is_ok(),
            selection_item: element
                .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
                .is_ok(),
            expand_collapse: element
                .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(
                    UIA_ExpandCollapsePatternId,
                )
                .is_ok(),
            legacy_default_action: element
                .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                    UIA_LegacyIAccessiblePatternId,
                )
                .and_then(|p| p.CurrentDefaultAction())
                .is_ok_and(|a| !a.is_empty()),
        }
    }
}

pub(crate) fn execute(
    target: Target,
    action: Action,
    cancelled: impl Fn() -> bool,
) -> Result<(), &'static str> {
    if cancelled() {
        return Err("Tarea detenida.");
    }
    let (id, text) = match action {
        Action::SetText { id, text } => (id, Some(text)),
        Action::Invoke { id } => (id, None),
    };
    if id.is_empty() || id.len() > 256 || text.as_ref().is_some_and(|value| value.len() > 4096) {
        return Err("Acción inválida.");
    }
    let hwnd = check_target(target)?;
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|_| "No se pudo iniciar UIA.")?;
    }
    let _com = ComGuard;
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
            .map_err(|_| "UIA no disponible.")?;
    let root =
        unsafe { automation.ElementFromHandle(hwnd) }.map_err(|_| "Ventana no accesible.")?;
    let walker =
        unsafe { automation.ControlViewWalker() }.map_err(|_| "Árbol UIA no disponible.")?;
    let mut found = Vec::new();
    let mut visited = 0;
    collect(&walker, &root, &id, 0, &mut visited, &mut found)?;
    if found.len() != 1 {
        return Err("El control no existe o es ambiguo.");
    }
    let element = &found[0];
    if unsafe { element.CurrentProcessId() }.map_err(|_| "Proceso de control desconocido.")? as u32
        != target.process_id
    {
        return Err("Control de otro proceso.");
    }
    if unsafe { element.CurrentIsPassword() }
        .map_err(|_| "No se puede comprobar si es contraseña.")?
        .as_bool()
    {
        return Err("Campo protegido.");
    }
    if !unsafe { element.CurrentIsEnabled() }
        .map_err(|_| "No se pudo comprobar el control.")?
        .as_bool()
    {
        return Err("Control deshabilitado.");
    }
    check_target(target)?;
    if cancelled() {
        return Err("Tarea detenida.");
    }
    match text {
        Some(text) => {
            if let Ok(pattern) =
                unsafe { element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) }
            {
                if unsafe { pattern.CurrentIsReadOnly() }
                    .map(|b| b.as_bool())
                    .unwrap_or(true)
                {
                    return Err("El control es de solo lectura.");
                }
                unsafe { pattern.SetValue(&BSTR::from(text.as_str())) }
                    .map_err(|_| "No se pudo escribir.")?;
                let observed = unsafe { pattern.CurrentValue() }
                    .map_err(|_| "No se pudo verificar el texto.")?;
                if observed.to_string() != text {
                    return Err("El texto no se pudo verificar.");
                }
            } else if let Ok(legacy) = unsafe {
                element.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                    UIA_LegacyIAccessiblePatternId,
                )
            } {
                unsafe { legacy.SetValue(&BSTR::from(text.as_str())) }
                    .map_err(|_| "El control no acepta texto.")?;
                let observed = unsafe { legacy.CurrentValue() }
                    .map_err(|_| "No se pudo verificar el texto.")?;
                if observed.to_string() != text {
                    return Err("El texto no se pudo verificar.");
                }
            } else {
                return Err("El control no acepta texto.");
            }
        }
        None => {
            let chosen = choose_press_pattern(query_element_patterns(element))?;
            unsafe {
                match chosen {
                    PressPattern::Invoke => element
                        .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                        .and_then(|p| p.Invoke()),
                    PressPattern::Toggle => element
                        .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                        .and_then(|p| p.Toggle()),
                    PressPattern::Select => element
                        .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                            UIA_SelectionItemPatternId,
                        )
                        .and_then(|p| p.Select()),
                    PressPattern::Expand => element
                        .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(
                            UIA_ExpandCollapsePatternId,
                        )
                        .and_then(|p| p.Expand()),
                    PressPattern::LegacyDefaultAction => element
                        .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                            UIA_LegacyIAccessiblePatternId,
                        )
                        .and_then(|p| p.DoDefaultAction()),
                }
            }
            .map_err(|_| "No se pudo pulsar el control.")?;
            // Press patterns have no generic success oracle; callers must reobserve the UI.
        }
    }
    Ok(())
}

#[cfg(test)]
mod worker_tests {
    use super::{choose_press_pattern, ElementPatterns, PressPattern, WorkerJob};
    use std::{
        os::windows::process::CommandExt,
        process::Command,
        time::{Duration, Instant},
    };

    #[test]
    fn terminating_worker_job_unblocks_child_process() {
        let mut child = Command::new("cmd.exe")
            .args(["/d", "/c", "timeout /t 30 /nobreak >nul"])
            .creation_flags(0x08000000)
            .spawn()
            .expect("start disposable worker process");
        let job = WorkerJob::attach(&child).expect("isolate disposable worker");
        job.terminate();

        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    assert!(!status.success(), "terminated worker exited successfully");
                    break;
                }
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                result => {
                    job.terminate();
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("worker did not terminate promptly: {result:?}");
                }
            }
        }
    }

    #[test]
    fn choose_press_pattern_prefers_modern_patterns_and_falls_back_to_legacy_msaa() {
        assert_eq!(
            choose_press_pattern(ElementPatterns {
                invoke: true,
                legacy_default_action: true,
                ..Default::default()
            }),
            Ok(PressPattern::Invoke)
        );
        assert_eq!(
            choose_press_pattern(ElementPatterns {
                toggle: true,
                legacy_default_action: true,
                ..Default::default()
            }),
            Ok(PressPattern::Toggle)
        );
        assert_eq!(
            choose_press_pattern(ElementPatterns {
                selection_item: true,
                ..Default::default()
            }),
            Ok(PressPattern::Select)
        );
        assert_eq!(
            choose_press_pattern(ElementPatterns {
                expand_collapse: true,
                ..Default::default()
            }),
            Ok(PressPattern::Expand)
        );
        assert_eq!(
            choose_press_pattern(ElementPatterns {
                legacy_default_action: true,
                ..Default::default()
            }),
            Ok(PressPattern::LegacyDefaultAction)
        );
        assert!(choose_press_pattern(ElementPatterns::default()).is_err());
    }
}
