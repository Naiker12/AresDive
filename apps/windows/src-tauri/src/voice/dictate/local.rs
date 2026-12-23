// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use super::*;

pub(super) fn open_https_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Solo se permiten enlaces HTTPS seguros.".into());
    }
    open_web_url(url)
}

pub(crate) fn open_web_url(url: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide_op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let wide_url: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(wide_op.as_ptr()),
            PCWSTR(wide_url.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err("No se pudo abrir el navegador predeterminado.".into());
    }
    Ok(())
}

pub(crate) fn launch_safe_app(app: SafeApp) -> Result<&'static str, String> {
    match app {
        SafeApp::Notepad => {
            std::process::Command::new("notepad.exe")
                .spawn()
                .map_err(|_| "No se pudo abrir el Bloc de notas.".to_string())?;
            Ok("Abriendo Bloc de notas")
        }
        SafeApp::Calculator => {
            std::process::Command::new("calc.exe")
                .spawn()
                .map_err(|_| "No se pudo abrir la Calculadora.".to_string())?;
            Ok("Abriendo Calculadora")
        }
        SafeApp::Explorer => {
            std::process::Command::new("explorer.exe")
                .spawn()
                .map_err(|_| "No se pudo abrir el Explorador.".to_string())?;
            Ok("Abriendo Explorador")
        }
        SafeApp::Browser => {
            open_https_url("https://www.google.com")?;
            Ok("Abriendo navegador")
        }
    }
}

pub(crate) fn is_notepad_foreground(hwnd: HWND) -> bool {
    crate::app_context::executable_for_hwnd(hwnd)
        .map(|exe| {
            let base = exe.rsplit(['\\', '/']).next().unwrap_or(&exe);
            base.eq_ignore_ascii_case("notepad.exe")
        })
        .unwrap_or(false)
}

pub(crate) fn title(hwnd: HWND) -> String {
    let mut buf = [0u16; 1024];
    let len = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..len as usize])
}

pub(super) fn pause() {
    std::thread::sleep(std::time::Duration::from_millis(50));
}

// Windows 11 Notepad hosts its document in a XAML island. Only inspect
// the focused editor in the target process. Bound the read and the wait.
pub(crate) fn editor_text(hwnd: HWND, limit: i32) -> Result<Option<String>, String> {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        use windows::Win32::{System::Com::*, UI::Accessibility::*};
        let read = || unsafe {
            let auto: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let edit = auto.GetFocusedElement().ok()?;
            if edit.CurrentProcessId().ok()? as u32 != pid
                || ![UIA_DocumentControlTypeId, UIA_EditControlTypeId]
                    .contains(&edit.CurrentControlType().ok()?)
            {
                return None;
            }
            let pattern: IUIAutomationTextPattern =
                edit.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
            let text = pattern
                .DocumentRange()
                .ok()?
                .GetText(limit)
                .ok()?
                .to_string();
            Some(text.trim_end_matches(['\r', '\n']).to_string())
        };
        unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() {
                let result = read();
                CoUninitialize();
                let _ = tx.send(result);
            }
        }
    });
    rx.recv_timeout(std::time::Duration::from_millis(900))
        .map_err(|_| "El editor no responde. No volveré a escribir.".to_string())
}

// Local commands bypass the model session, but must still yield to human input.
// The caller holds desktop_control::reserve until this guard is dropped.
pub(super) struct LocalTyping;

impl LocalTyping {
    pub(super) fn begin() -> Self {
        crate::stop_hook::clear();
        Self
    }

    pub(super) fn watch(&self, hwnd: HWND) -> Result<(), String> {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if pid == 0 || pid == std::process::id() {
            return Err("El destino de escritura ya no está disponible.".into());
        }
        crate::stop_hook::watch_process(pid);
        Ok(())
    }

    pub(super) fn check(&self) -> Result<(), String> {
        if crate::stop_hook::is_stopped() || crate::stop_hook::take_human_input() {
            return Err("Escritura detenida por el usuario.".into());
        }
        Ok(())
    }
}

impl Drop for LocalTyping {
    fn drop(&mut self) {
        crate::stop_hook::clear();
    }
}

// Visual feedback only. Never acquire focus or synthesize a mouse event.
pub(super) fn show_guide(app: &tauri::AppHandle) -> Result<(), String> {
    if !crate::settings::load_preferences(app.clone())?.visual_effects {
        return Err("Activa los efectos visuales en Configuración".into());
    }
    let bar = app
        .get_webview_window("command-bar")
        .ok_or("Barra no disponible")?;
    let layer = app
        .get_webview_window("pointer-layer")
        .ok_or("Guía no disponible")?;
    let pos = bar.outer_position().map_err(|e| e.to_string())?;
    let size = bar.outer_size().map_err(|e| e.to_string())?;
    let (x, y) = {
        let monitor = bar
            .current_monitor()
            .map_err(|e| e.to_string())?
            .ok_or("Sin pantalla activa")?;
        let p = monitor.position();
        (
            p.x + monitor.size().width as i32 / 2,
            p.y + monitor.size().height as i32 / 2,
        )
    };
    let origin = layer.outer_position().map_err(|e| e.to_string())?;
    let scale = layer.scale_factor().map_err(|e| e.to_string())?;
    crate::settings::emit_appearance(app);
    layer
        .set_ignore_cursor_events(true)
        .map_err(|e| e.to_string())?;
    crate::visual_windows::show_without_activation(&layer)?;
    layer
        .emit(
            "local-guide",
            serde_json::json!({
                "start": {"x": (pos.x + size.width as i32 / 2 - origin.x) as f64 / scale,
                          "y": (pos.y + size.height as i32 / 2 - origin.y) as f64 / scale},
                "end": {"x": (x - origin.x) as f64 / scale, "y": (y - origin.y) as f64 / scale}
            }),
        )
        .map_err(|e| e.to_string())
}

pub(super) fn launch_notepad_and_type(
    app: &tauri::AppHandle,
    text: String,
) -> Result<&'static str, String> {
    let typing = LocalTyping::begin();
    let mut editor_window = None;
    std::process::Command::new("notepad.exe")
        .spawn()
        .map_err(|_| "No se pudo abrir el Bloc de notas.".to_string())?;
    let mut new_requested = false;
    let start = std::time::Instant::now();
    while start.elapsed().as_secs() < 5 {
        pause();
        typing.check()?;
        let hwnd = unsafe { GetForegroundWindow() };
        if editor_window.is_some_and(|previous| previous != hwnd) {
            return Err("Bloc de notas perdió el foco. Escritura cancelada.".into());
        }
        if hwnd.0.is_null() || !is_notepad_foreground(hwnd) {
            continue;
        }
        if editor_window.is_none() {
            typing.watch(hwnd)?;
            editor_window = Some(hwnd);
        }
        crate::settings::verify_excluded(app, hwnd)?;
        let Some(content) = editor_text(hwnd, 3)? else {
            continue;
        };
        if !content.is_empty() {
            if !new_requested {
                typing.check()?;
                if unsafe { GetForegroundWindow() } != hwnd {
                    continue;
                }
                send_ctrl_n()?;
                new_requested = true;
                // Classic Notepad can open a new window instead of a tab.
                editor_window = None;
            }
            continue;
        }
        pause();
        if editor_text(hwnd, 3)?.as_deref() != Some("") {
            continue;
        }
        crate::input::type_unicode_text(hwnd, &text)?;
        for _ in 0..20 {
            pause();
            if editor_text(hwnd, 1026)?.as_deref() == Some(text.as_str()) {
                return Ok("Texto escrito en Bloc de notas");
            }
        }
        return Err("No pude verificar el texto. Revisa el Bloc de notas.".into());
    }
    Err("No encontré un editor vacío en Bloc de notas.".into())
}

pub(super) fn send_ctrl_n() -> Result<(), String> {
    use crate::input::keyboard;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_N};
    crate::input::send(&[
        keyboard(VK_CONTROL, false),
        keyboard(VK_N, false),
        keyboard(VK_N, true),
        keyboard(VK_CONTROL, true),
    ])
}

pub(super) fn open_safe_site(site: SafeSite) -> Result<&'static str, String> {
    let (url, label) = match site {
        SafeSite::YouTube => ("https://www.youtube.com", "Abriendo YouTube"),
        SafeSite::Gmail => ("https://mail.google.com", "Abriendo Gmail"),
        SafeSite::GitHub => ("https://github.com", "Abriendo GitHub"),
        SafeSite::WhatsApp => ("https://web.whatsapp.com", "Abriendo WhatsApp Web"),
    };
    open_https_url(url)?;
    Ok(label)
}

pub(super) fn requires_focus_for_local_key(safe_key: SafeKey) -> bool {
    matches!(
        safe_key,
        SafeKey::NextTab
            | SafeKey::PrevTab
            | SafeKey::ReloadPage
            | SafeKey::CloseTab
            | SafeKey::ScrollDown
            | SafeKey::ScrollUp
    )
}

pub(super) fn send_safe_key(
    safe_key: SafeKey,
    browser_only: bool,
    execution_mode: &str,
    app: &tauri::AppHandle,
) -> Result<&'static str, String> {
    use crate::input::keyboard as k;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, VK_CONTROL, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_NEXT,
        VK_PRIOR, VK_R, VK_SHIFT, VK_TAB, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP, VK_W,
    };
    if execution_mode == "background" && requires_focus_for_local_key(safe_key) {
        return Err("Este atajo requiere cambiar el foco. Pasa a modo Drive para usarlo.".into());
    }
    let needs_prev_window =
        requires_focus_for_local_key(safe_key) || safe_key == SafeKey::CloseWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsWindow, IsWindowVisible, PostMessageW, WM_CLOSE,
    };
    let target = if needs_prev_window {
        let hwnd = previous_external_hwnd().ok_or("Activa primero la ventana de destino.")?;
        crate::settings::verify_excluded(app, hwnd)?;
        if !unsafe { IsWindowVisible(hwnd) }.as_bool()
            || ((browser_only || matches!(safe_key, SafeKey::CloseTab | SafeKey::ReloadPage))
                && !is_browser_foreground(hwnd))
        {
            return Err("Activa el navegador que quieres controlar.".into());
        }
        if safe_key == SafeKey::CloseWindow {
            unsafe { PostMessageW(Some(hwnd), WM_CLOSE, Default::default(), Default::default()) }
                .map_err(|_| "Windows rechazó el cierre.")?;
            for _ in 0..32 {
                pause();
                if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
                    return Ok("Ventana cerrada");
                }
            }
            return Err("La ventana sigue abierta. Revisa si pide confirmación.".into());
        }
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
        for _ in 0..8 {
            if unsafe { GetForegroundWindow() } == hwnd {
                break;
            }
            pause();
        }
        if unsafe { GetForegroundWindow() } != hwnd || previous_external_hwnd() != Some(hwnd) {
            return Err("Cambió la ventana activa. No envié el atajo.".into());
        }
        Some((hwnd, title(hwnd)))
    } else {
        None
    };
    let (inputs, label): (Vec<INPUT>, &'static str) = match safe_key {
        SafeKey::VolumeUp => (
            vec![k(VK_VOLUME_UP, false), k(VK_VOLUME_UP, true)],
            "Subiendo volumen",
        ),
        SafeKey::VolumeDown => (
            vec![k(VK_VOLUME_DOWN, false), k(VK_VOLUME_DOWN, true)],
            "Bajando volumen",
        ),
        SafeKey::VolumeMute => (
            vec![k(VK_VOLUME_MUTE, false), k(VK_VOLUME_MUTE, true)],
            "Volumen silenciado",
        ),
        SafeKey::PlayPause => (
            vec![k(VK_MEDIA_PLAY_PAUSE, false), k(VK_MEDIA_PLAY_PAUSE, true)],
            "Reproducción alternada",
        ),
        SafeKey::NextTrack => (
            vec![k(VK_MEDIA_NEXT_TRACK, false), k(VK_MEDIA_NEXT_TRACK, true)],
            "Siguiente canción",
        ),
        SafeKey::PrevTrack => (
            vec![k(VK_MEDIA_PREV_TRACK, false), k(VK_MEDIA_PREV_TRACK, true)],
            "Canción anterior",
        ),
        SafeKey::NextTab => (
            vec![
                k(VK_CONTROL, false),
                k(VK_TAB, false),
                k(VK_TAB, true),
                k(VK_CONTROL, true),
            ],
            "Siguiente pestaña",
        ),
        SafeKey::PrevTab => (
            vec![
                k(VK_CONTROL, false),
                k(VK_SHIFT, false),
                k(VK_TAB, false),
                k(VK_TAB, true),
                k(VK_SHIFT, true),
                k(VK_CONTROL, true),
            ],
            "Pestaña anterior",
        ),
        SafeKey::ReloadPage => (
            vec![
                k(VK_CONTROL, false),
                k(VK_R, false),
                k(VK_R, true),
                k(VK_CONTROL, true),
            ],
            "Recargando página",
        ),
        SafeKey::CloseTab => (
            vec![
                k(VK_CONTROL, false),
                k(VK_W, false),
                k(VK_W, true),
                k(VK_CONTROL, true),
            ],
            "Cerrando pestaña",
        ),
        SafeKey::CloseWindow => return Err("Falta ventana de destino.".into()),
        SafeKey::ScrollDown => (vec![k(VK_NEXT, false), k(VK_NEXT, true)], "Bajando"),
        SafeKey::ScrollUp => (vec![k(VK_PRIOR, false), k(VK_PRIOR, true)], "Subiendo"),
    };
    if let Some((hwnd, _)) = &target {
        if unsafe { GetForegroundWindow() } != *hwnd || previous_external_hwnd() != Some(*hwnd) {
            return Err("Cambió el foco. Atajo cancelado.".into());
        }
    }
    crate::input::ensure_no_physical_modifiers()?;
    crate::input::send(&inputs)?;
    if safe_key == SafeKey::CloseTab {
        let (hwnd, before) = target.ok_or("Sin pestaña activa.")?;
        for _ in 0..30 {
            pause();
            if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
                return Ok("Última pestaña cerrada");
            }
            let after = title(hwnd);
            if !after.is_empty() && after != before {
                return Ok("Cambió la pestaña activa");
            }
        }
        return Err("No pude comprobar el cierre de la pestaña.".into());
    }
    Ok(label)
}

pub(crate) fn is_browser_exe_name(exe: &str) -> bool {
    let base = exe.rsplit(['\\', '/']).next().unwrap_or(exe);
    matches!(
        base.to_ascii_lowercase().as_str(),
        "chrome.exe"
            | "msedge.exe"
            | "brave.exe"
            | "firefox.exe"
            | "vivaldi.exe"
            | "opera.exe"
            | "arc.exe"
            | "zen.exe"
            | "librewolf.exe"
            | "waterfox.exe"
            | "floorp.exe"
            | "duckduckgo.exe"
    )
}

pub(super) fn is_browser_foreground(hwnd: HWND) -> bool {
    crate::app_context::executable_for_hwnd(hwnd)
        .map(|exe| is_browser_exe_name(&exe))
        .unwrap_or(false)
}

pub(super) fn search_url(query: &str) -> String {
    let mut url = reqwest::Url::parse("https://www.google.com/search").unwrap();
    url.query_pairs_mut().append_pair("q", query);
    url.into()
}

pub(super) fn verify_search(query: &str) -> Result<String, String> {
    for _ in 0..120 {
        pause();
        let hwnd = unsafe { GetForegroundWindow() };
        if is_browser_foreground(hwnd) && title(hwnd).to_lowercase().contains(&query.to_lowercase())
        {
            remember_foreground();
            return Ok("Búsqueda abierta en el navegador".into());
        }
    }
    Err("No pude verificar los resultados en el navegador.".into())
}

pub(super) fn open_incognito_browser(url: &str) -> Result<&'static str, String> {
    if !url.starts_with("https://") {
        return Err("Solo se permiten enlaces HTTPS seguros.".into());
    }
    let program_files = std::env::var_os("ProgramFiles").map(std::path::PathBuf::from);
    let program_files_x86 = std::env::var_os("ProgramFiles(x86)").map(std::path::PathBuf::from);
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);

    let candidates: &[(&str, &str, &[&str])] = &[
        (
            "Google\\Chrome\\Application\\chrome.exe",
            "--incognito",
            &["pf", "pfx86", "local"],
        ),
        (
            "Microsoft\\Edge\\Application\\msedge.exe",
            "--inprivate",
            &["pfx86", "pf"],
        ),
        (
            "BraveSoftware\\Brave-Browser\\Application\\brave.exe",
            "--incognito",
            &["pf", "pfx86", "local"],
        ),
        (
            "Mozilla Firefox\\firefox.exe",
            "-private-window",
            &["pf", "pfx86"],
        ),
    ];

    for (rel, flag, roots) in candidates {
        for root_key in *roots {
            let base = match *root_key {
                "pf" => program_files.as_ref(),
                "pfx86" => program_files_x86.as_ref(),
                "local" => local_app_data.as_ref(),
                _ => None,
            };
            let Some(base_dir) = base else { continue };
            let exe = base_dir.join(rel);
            if exe.is_file() {
                std::process::Command::new(exe)
                    .arg(*flag)
                    .arg(url)
                    .spawn()
                    .map_err(|_| "No se pudo abrir el navegador en modo incógnito.".to_string())?;
                return Ok("Abriendo navegador en modo incógnito");
            }
        }
    }

    Err("No encontré un navegador con modo privado.".into())
}

pub(super) fn format_local_time() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let st = unsafe { GetLocalTime() };
    format!("Son las {:02}:{:02}", st.wHour, st.wMinute)
}

pub(super) fn format_local_date() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let st = unsafe { GetLocalTime() };
    format!("Hoy es {:02}/{:02}/{}", st.wDay, st.wMonth, st.wYear)
}

/// Reserve a new file exclusively. The editor performs the write via Ctrl+S.
/// A saved result is only reported after reading the expected bytes from disk.
pub(super) fn save_note(
    dir: &std::path::Path,
    text: &str,
    allowed: impl Fn(HWND) -> Result<(), String>,
) -> Result<std::path::PathBuf, String> {
    let typing = LocalTyping::begin();
    let path = reserve_note(dir)?;
    let id = path.file_stem().unwrap().to_string_lossy().into_owned();
    let target = crate::open::open_app(SafeApp::Notepad, Some(&path), || typing.check().is_err())?;
    let hwnd = HWND(target.hwnd as *mut _);
    allowed(hwnd)?;
    typing.watch(hwnd)?;
    let check = || -> Result<(), String> {
        typing.check()?;
        target.verify()?;
        if unsafe { GetForegroundWindow() } != hwnd || !title(hwnd).contains(&id) {
            return Err("Cambió la nota activa. Escritura cancelada.".into());
        }
        Ok(())
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        check()?;
        if editor_text(hwnd, 3)?.as_deref() == Some("") {
            break;
        }
        if std::time::Instant::now() > deadline {
            return Err("No se pudo verificar el documento vacío.".into());
        }
        pause();
    }
    crate::observe::ensure_writable_focus(hwnd)?;
    crate::input::ensure_no_physical_modifiers()?;
    crate::input::type_unicode_text_cancellable(hwnd, text, || check().is_err())?;
    for _ in 0..30 {
        pause();
        check()?;
        if editor_text(hwnd, 1026)?.as_deref() == Some(text) {
            check()?;
            save_editor(hwnd, || check().is_err())?;
            for _ in 0..60 {
                pause();
                if std::fs::read(&path).is_ok_and(|bytes| {
                    bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes) == text.as_bytes()
                }) {
                    return Ok(path);
                }
                typing.check()?;
            }
            return Err(format!(
                "No se pudo verificar el guardado de {}",
                path.display()
            ));
        }
    }
    Err("El texto del editor no coincide. No se guardó.".into())
}

// Spanish Notepad uses Ctrl+G. Invoke the exact menu item, never Save As or Save All.
pub(crate) fn save_editor(hwnd: HWND, cancelled: impl Fn() -> bool) -> Result<(), String> {
    use windows::Win32::{System::Com::*, UI::Accessibility::*};
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    let error = "No se pudo activar Guardar en el Bloc de notas.";
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|_| error)?;
        let _com = Com;
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|_| error)?;
        let root = automation.ElementFromHandle(hwnd).map_err(|_| error)?;
        let condition = automation.CreateTrueCondition().map_err(|_| error)?;
        let pid = root.CurrentProcessId().map_err(|_| error)?;
        let find = |file: bool| -> Option<IUIAutomationElement> {
            let nodes = root.FindAll(TreeScope_Descendants, &condition).ok()?;
            for n in 0..nodes.Length().ok()?.min(300) {
                let Ok(item) = nodes.GetElement(n) else {
                    continue;
                };
                if item.CurrentControlType().ok() != Some(UIA_MenuItemControlTypeId)
                    || item.CurrentProcessId().ok() != Some(pid)
                {
                    continue;
                }
                let name = item.CurrentName().unwrap_or_default().to_string();
                if (file
                    && (item.CurrentAutomationId().unwrap_or_default().to_string() == "File"
                        || matches!(name.as_str(), "Archivo" | "File")))
                    || (!file && matches!(name.as_str(), "Guardar" | "Save"))
                {
                    return Some(item);
                }
            }
            None
        };
        let menu = find(true)
            .ok_or(error)?
            .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
            .map_err(|_| error)?;
        if cancelled() || GetForegroundWindow() != hwnd {
            return Err("Guardado cancelado.".into());
        }
        menu.Expand().map_err(|_| error)?;
        for _ in 0..12 {
            pause();
            if cancelled() || GetForegroundWindow() != hwnd {
                break;
            }
            if let Some(save) = find(false) {
                let invoke = save
                    .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                    .map_err(|_| error)?;
                if cancelled() || GetForegroundWindow() != hwnd {
                    break;
                }
                return invoke.Invoke().map_err(|_| error.to_string());
            }
        }
        let _ = menu.Collapse();
    }
    Err(error.into())
}

pub(crate) fn reserve_note(dir: &std::path::Path) -> Result<std::path::PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|_| "No se pudo crear la carpeta de notas.")?;
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).map_err(|_| "No se pudo crear un nombre único.")?;
    let id = format!("Nota-{:016x}", u64::from_le_bytes(random));
    let path = dir.join(format!("{id}.txt"));
    std::fs::File::create_new(&path).map_err(|_| "No se pudo reservar una nota nueva.")?;
    Ok(path)
}
