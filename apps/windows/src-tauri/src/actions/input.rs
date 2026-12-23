// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Narrow, foreground-only SendInput actions used by experimental Drive mode.
use std::collections::BTreeSet;
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::ClientToScreen,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
            KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_HWHEEL,
            MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
            MOUSEEVENTF_WHEEL, MOUSEINPUT, MOUSE_EVENT_FLAGS, VIRTUAL_KEY, VK_A, VK_BACK, VK_C,
            VK_CONTROL, VK_D, VK_DELETE, VK_DOWN, VK_E, VK_END, VK_ESCAPE, VK_F, VK_HOME, VK_L,
            VK_LEFT, VK_LWIN, VK_MENU, VK_N, VK_NEXT, VK_PRIOR, VK_R, VK_RETURN, VK_RIGHT, VK_RWIN,
            VK_S, VK_SHIFT, VK_T, VK_TAB, VK_UP, VK_V, VK_W, VK_X, VK_Z,
        },
        WindowsAndMessaging::{
            GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowRect, SetCursorPos,
            SetForegroundWindow,
        },
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

/// Fitts-like pointer travel duration in ms, bounded to `[160, 700]` (at speed_pct = 100).
/// `speed_pct == 0` disables smooth motion (instant jump).
pub fn duration_ms(dist: f64, speed_pct: u16) -> u64 {
    if speed_pct == 0 {
        return 0;
    }
    let base = (140.0 + 90.0 * (1.0 + dist.max(0.0) / 60.0).log2()).clamp(160.0, 700.0);
    let scaled = base * (100.0 / f64::from(speed_pct.max(25)));
    scaled.clamp(60.0, 700.0) as u64
}

fn ease_in_out(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Cubic Bézier curve with subtle deterministic curvature; starts at `a` and ends EXACT at `b`.
pub fn path(a: P, b: P, step_ms: u64, speed_pct: u16) -> Vec<P> {
    let dur = duration_ms(
        ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt(),
        speed_pct,
    );
    if dur == 0 {
        return vec![b];
    }
    let d = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
    let n = (dur / step_ms.max(1)).max(2) as usize;
    let (nx, ny) = if d > 0.0 {
        (-(b.y - a.y) / d, (b.x - a.x) / d)
    } else {
        (0.0, 0.0)
    };
    let bend = (d * 0.12).min(60.0);
    let c1 = P {
        x: a.x + (b.x - a.x) * 0.3 + nx * bend,
        y: a.y + (b.y - a.y) * 0.3 + ny * bend,
    };
    let c2 = P {
        x: a.x + (b.x - a.x) * 0.7 + nx * bend * 0.5,
        y: a.y + (b.y - a.y) * 0.7 + ny * bend * 0.5,
    };
    let mut pts: Vec<P> = (0..=n)
        .map(|i| {
            let t = ease_in_out(i as f64 / n as f64);
            let u = 1.0 - t;
            P {
                x: u * u * u * a.x
                    + 3.0 * u * u * t * c1.x
                    + 3.0 * u * t * t * c2.x
                    + t * t * t * b.x,
                y: u * u * u * a.y
                    + 3.0 * u * u * t * c1.y
                    + 3.0 * u * t * t * c2.y
                    + t * t * t * b.y,
            }
        })
        .collect();
    if let Some(last) = pts.last_mut() {
        *last = b;
    }
    pts
}

fn pointer_diverged(expected: P, actual: POINT) -> bool {
    (expected.x - f64::from(actual.x)).hypot(expected.y - f64::from(actual.y)) > 6.0
}

fn move_along_path(
    hwnd: HWND,
    points: &[P],
    step_ms: u64,
    cancelled: impl Fn() -> bool,
) -> Result<(), String> {
    for pt in points {
        if cancelled() {
            return Err("Movimiento cancelado antes del clic.".into());
        }
        verify_foreground(hwnd)?;
        unsafe { SetCursorPos(pt.x.round() as i32, pt.y.round() as i32) }
            .map_err(|_| "No se pudo mover el puntero.".to_string())?;
        if points.len() > 1 {
            std::thread::sleep(std::time::Duration::from_millis(step_ms));
        }
        let mut actual = POINT::default();
        unsafe { GetCursorPos(&mut actual) }.map_err(|_| "No pude verificar el puntero.")?;
        if pointer_diverged(*pt, actual) {
            return Err("El puntero cambió de posición. Clic cancelado.".into());
        }
    }
    Ok(())
}

/// Pause between typed characters in Drive mode (`15 ms`, ported from Freefall
/// `clients/windows/src/keys.rs` #939 so Windows 11 Notepad RichEditBox never drops chars).
pub const TYPE_GAP_MS: u64 = 15;

fn is_extended_vk(vk: VIRTUAL_KEY) -> bool {
    matches!(
        vk,
        VK_PRIOR | VK_NEXT | VK_END | VK_HOME | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN | VK_DELETE
    )
}

pub(crate) fn keyboard(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = if up {
        KEYEVENTF_KEYUP
    } else {
        Default::default()
    };
    if is_extended_vk(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                dwExtraInfo: crate::stop_hook::ARESDIVE_EXTRA_INFO,
                ..Default::default()
            },
        },
    }
}

fn unicode(character: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: character,
                dwFlags: KEYEVENTF_UNICODE
                    | if up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                dwExtraInfo: crate::stop_hook::ARESDIVE_EXTRA_INFO,
                ..Default::default()
            },
        },
    }
}

pub(crate) fn format_held_modifier_error(modifier: &str) -> String {
    format!("Suelta {modifier} antes de enviar el atajo o texto.")
}

/// Returns the first modifier key currently held down physically, if any.
pub(crate) fn held_modifier_name() -> Option<&'static str> {
    const CHECKS: &[(VIRTUAL_KEY, &str)] = &[
        (VK_CONTROL, "Ctrl"),
        (VK_MENU, "Alt"),
        (VK_SHIFT, "Shift"),
        (VK_LWIN, "Win"),
        (VK_RWIN, "Win"),
    ];
    for (vk, label) in CHECKS {
        if unsafe { GetAsyncKeyState(i32::from(vk.0)) } < 0 {
            return Some(label);
        }
    }
    None
}

/// Fail closed when the user is holding a physical modifier key so synthetic
/// input never mutates into an unintended shortcut (e.g. Ctrl+W -> Ctrl+Shift+W).
pub(crate) fn ensure_no_physical_modifiers() -> Result<(), String> {
    if let Some(name) = held_modifier_name() {
        return Err(format_held_modifier_error(name));
    }
    Ok(())
}

pub(crate) fn send(inputs: &[INPUT]) -> Result<(), String> {
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        return Ok(());
    }
    let mut keys_down = BTreeSet::<(u16, u16)>::new();
    let mut mouse_down = BTreeSet::<u32>::new();
    for input in inputs.iter().take(sent as usize) {
        unsafe {
            if input.r#type == INPUT_KEYBOARD {
                let key = input.Anonymous.ki;
                let identity = (key.wVk.0, key.wScan);
                if key.dwFlags.contains(KEYEVENTF_KEYUP) {
                    keys_down.remove(&identity);
                } else {
                    keys_down.insert(identity);
                }
            } else if input.r#type == INPUT_MOUSE {
                let event = input.Anonymous.mi.dwFlags.0;
                for (down, up) in [
                    (MOUSEEVENTF_LEFTDOWN.0, MOUSEEVENTF_LEFTUP.0),
                    (MOUSEEVENTF_RIGHTDOWN.0, MOUSEEVENTF_RIGHTUP.0),
                ] {
                    if event & up != 0 {
                        mouse_down.remove(&up);
                    }
                    if event & down != 0 {
                        mouse_down.insert(up);
                    }
                }
            }
        }
    }
    let mut releases = Vec::new();
    for (vk, scan) in keys_down {
        releases.push(if vk == 0 {
            unicode(scan, true)
        } else {
            keyboard(VIRTUAL_KEY(vk), true)
        });
    }
    for button_up in mouse_down {
        releases.push(INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::MOUSE_EVENT_FLAGS(
                        button_up,
                    ),
                    dwExtraInfo: crate::stop_hook::ARESDIVE_EXTRA_INFO,
                    ..Default::default()
                },
            },
        });
    }
    if !releases.is_empty() {
        let _ = unsafe { SendInput(&releases, std::mem::size_of::<INPUT>() as i32) };
    }
    Err("Windows no aceptó toda la entrada simulada.".into())
}

fn key(name: &str) -> Option<VIRTUAL_KEY> {
    Some(match name.to_ascii_uppercase().as_str() {
        "ENTER" | "RETURN" => VK_RETURN,
        "TAB" => VK_TAB,
        "ESC" | "ESCAPE" => VK_ESCAPE,
        "BACKSPACE" => VK_BACK,
        "DELETE" | "DEL" => VK_DELETE,
        "LEFT" => VK_LEFT,
        "RIGHT" => VK_RIGHT,
        "UP" => VK_UP,
        "DOWN" => VK_DOWN,
        "HOME" => VK_HOME,
        "END" => VK_END,
        "PAGEUP" => VK_PRIOR,
        "PAGEDOWN" => VK_NEXT,
        "A" => VK_A,
        "C" => VK_C,
        "D" => VK_D,
        "E" => VK_E,
        "F" => VK_F,
        "L" => VK_L,
        "N" => VK_N,
        "R" => VK_R,
        "S" => VK_S,
        "T" => VK_T,
        "V" => VK_V,
        "W" => VK_W,
        "X" => VK_X,
        "Z" => VK_Z,
        _ => return None,
    })
}

fn verify_foreground(hwnd: HWND) -> Result<(), String> {
    if unsafe { GetForegroundWindow() } != hwnd {
        return Err("La ventana de Drive perdió el foco; vuelve a seleccionarla.".into());
    }
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }
        .map_err(|_| "No se pudo comprobar el área de la ventana de Drive.".to_string())?;
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return Err("La ventana de Drive no tiene un área válida.".into());
    }
    Ok(())
}

pub(crate) fn validate_command(line: &str) -> Result<(), String> {
    if let Some(encoded) = line.strip_prefix("type ") {
        let text: String = serde_json::from_str(encoded)
            .map_err(|_| "Drive solo acepta texto entre comillas JSON.".to_string())?;
        return if !text.is_empty() && text.chars().count() <= 512 {
            Ok(())
        } else {
            Err("El texto de Drive debe contener entre 1 y 512 caracteres.".into())
        };
    }
    if let Some(chord) = line.strip_prefix("press ") {
        let upper = chord.to_ascii_uppercase();
        let keys: Vec<&str> = upper.split('+').collect();
        let key_name = *keys.last().ok_or("Tecla vacía.")?;
        if key_name.starts_with('#') || key(key_name).is_none() {
            return Err("Tecla no permitida en Drive.".into());
        }
        let modifiers = &keys[..keys.len() - 1];
        if modifiers.len() > 2
            || modifiers
                .iter()
                .any(|modifier| !matches!(*modifier, "CTRL" | "CONTROL" | "SHIFT" | "ALT" | "WIN"))
        {
            return Err(
                "Drive solo permite combinaciones Ctrl, Shift, Alt o Win aprobadas.".into(),
            );
        }
        // Block dangerous system lockouts regardless of combination.
        let has_win = modifiers.contains(&"WIN");
        let has_ctrl = modifiers.iter().any(|m| matches!(*m, "CTRL" | "CONTROL"));
        let has_alt = modifiers.contains(&"ALT");
        if (has_win && key_name == "L")
            || (has_ctrl && has_alt && matches!(key_name, "DEL" | "DELETE"))
        {
            return Err("Atajo del sistema bloqueado por seguridad.".into());
        }
        if !modifiers.is_empty()
            && !matches!(
                key_name,
                "A" | "C"
                    | "D"
                    | "E"
                    | "F"
                    | "L"
                    | "N"
                    | "R"
                    | "S"
                    | "T"
                    | "V"
                    | "W"
                    | "X"
                    | "Z"
                    | "TAB"
                    | "LEFT"
                    | "RIGHT"
                    | "UP"
                    | "DOWN"
                    | "ENTER"
            )
        {
            return Err("Combinación de teclas no permitida en Drive.".into());
        }
        return Ok(());
    }
    if let Some(coordinates) = line.strip_prefix("click ") {
        let parts: Vec<&str> = coordinates.split_whitespace().collect();
        if !(parts.len() == 2 || parts.len() == 3) {
            return Err("Drive admite «click X Y [left|right]».".into());
        }
        parts[0]
            .parse::<i32>()
            .map_err(|_| "Coordenada X inválida.")?;
        parts[1]
            .parse::<i32>()
            .map_err(|_| "Coordenada Y inválida.")?;
        if parts.len() == 3 && !matches!(parts[2], "left" | "right") {
            return Err("Drive solo admite clic izquierdo o derecho.".into());
        }
        return Ok(());
    }
    if let Some(coordinates) = line
        .strip_prefix("double ")
        .or_else(|| line.strip_prefix("move "))
    {
        let parts: Vec<&str> = coordinates.split_whitespace().collect();
        if parts.len() != 2 {
            return Err("Drive admite «double X Y» o «move X Y».".into());
        }
        parts[0]
            .parse::<i32>()
            .map_err(|_| "Coordenada X inválida.")?;
        parts[1]
            .parse::<i32>()
            .map_err(|_| "Coordenada Y inválida.")?;
        return Ok(());
    }
    if let Some(coordinates) = line
        .strip_prefix("drag ")
        .or_else(|| line.strip_prefix("scroll "))
    {
        let parts: Vec<&str> = coordinates.split_whitespace().collect();
        if parts.len() != 4 {
            return Err("Drive admite 4 enteros para drag o scroll.".into());
        }
        for p in parts {
            p.parse::<i32>().map_err(|_| "Valor numérico inválido.")?;
        }
        return Ok(());
    }
    Err(
        "Drive admite únicamente click, double, move, drag, scroll, type y press permitidos."
            .into(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TypedPiece {
    Key(VIRTUAL_KEY),
    Char([u16; 2], usize),
}

/// Ported from Freefall `keys::typed`: maps `\r\n` / `\n` to `VK_RETURN` and
/// `\t` to `VK_TAB` (most Windows controls ignore raw LF/TAB UTF-16 units) and
/// keeps UTF-16 surrogate pairs together as one character call.
pub(crate) fn typed_pieces(text: &str) -> Vec<TypedPiece> {
    let normalized = text.replace("\r\n", "\n");
    let mut out = Vec::with_capacity(normalized.chars().count());
    for ch in normalized.chars() {
        match ch {
            '\n' | '\r' => out.push(TypedPiece::Key(VK_RETURN)),
            '\t' => out.push(TypedPiece::Key(VK_TAB)),
            _ => {
                let mut buf = [0u16; 2];
                let len = ch.encode_utf16(&mut buf).len();
                out.push(TypedPiece::Char(buf, len));
            }
        }
    }
    out
}

pub(crate) fn type_unicode_text_cancellable(
    hwnd: HWND,
    text: &str,
    cancelled: impl Fn() -> bool,
) -> Result<(), String> {
    if text.is_empty() || text.chars().count() > 4096 {
        return Err("El texto debe contener entre 1 y 4096 caracteres.".into());
    }
    let pieces = typed_pieces(text);
    for (idx, piece) in pieces.into_iter().enumerate() {
        if idx > 0 {
            std::thread::sleep(std::time::Duration::from_millis(TYPE_GAP_MS));
        }
        if cancelled() {
            return Err("Escritura cancelada.".into());
        }
        verify_foreground(hwnd)?;
        match piece {
            TypedPiece::Key(vk) => send(&[keyboard(vk, false), keyboard(vk, true)])?,
            TypedPiece::Char(units, len) => {
                let mut inputs = Vec::with_capacity(len * 2);
                for &u in &units[..len] {
                    inputs.push(unicode(u, false));
                    inputs.push(unicode(u, true));
                }
                send(&inputs)?;
            }
        }
    }
    Ok(())
}

pub(crate) fn type_unicode_text(hwnd: HWND, text: &str) -> Result<(), String> {
    type_unicode_text_cancellable(hwnd, text, || {
        crate::stop_hook::is_stopped() || crate::stop_hook::take_human_input()
    })
}

#[allow(dead_code)]
#[cfg(test)]
pub(crate) fn execute(hwnd_value: isize, line: &str) -> Result<(), String> {
    execute_cancellable(hwnd_value, line, 0, || false)
}

pub(crate) fn execute_cancellable(
    hwnd_value: isize,
    line: &str,
    pointer_speed_pct: u16,
    cancelled: impl Fn() -> bool,
) -> Result<(), String> {
    let hwnd = HWND(hwnd_value as *mut std::ffi::c_void);
    validate_command(line)?;
    if unsafe { GetForegroundWindow() } != hwnd {
        let activated = unsafe { SetForegroundWindow(hwnd) }.as_bool();
        if !activated || unsafe { GetForegroundWindow() } != hwnd {
            return Err("No se pudo devolver el foco a la ventana de Drive.".into());
        }
    }
    verify_foreground(hwnd)?;
    if let Some(encoded) = line.strip_prefix("type ") {
        let text: String = serde_json::from_str(encoded)
            .map_err(|_| "Drive solo acepta texto entre comillas JSON.".to_string())?;
        if text.is_empty() || text.chars().count() > 512 {
            return Err("El texto de Drive debe contener entre 1 y 512 caracteres.".into());
        }
        crate::observe::ensure_writable_focus(hwnd)?;
        return type_unicode_text_cancellable(hwnd, &text, &cancelled);
    }
    if let Some(chord) = line.strip_prefix("press ") {
        if chord.eq_ignore_ascii_case("CTRL+S") && crate::dictate::is_notepad_foreground(hwnd) {
            crate::observe::ensure_writable_focus(hwnd)?;
            return crate::dictate::save_editor(hwnd,cancelled);
        }
        let upper = chord.to_ascii_uppercase();
        let keys: Vec<&str> = upper.split('+').collect();
        let key_name = *keys.last().ok_or("Tecla vacía.")?;
        let primary = key(key_name).ok_or("Tecla no permitida en Drive.")?;
        let modifiers = &keys[..keys.len() - 1];
        if modifiers.len() > 1
            || modifiers
                .iter()
                .any(|modifier| !matches!(*modifier, "CTRL" | "CONTROL" | "SHIFT"))
        {
            return Err("Drive solo permite combinaciones Ctrl o Shift aprobadas.".into());
        }
        if !modifiers.is_empty()
            && !matches!(
                key_name,
                "A" | "C" | "F" | "L" | "N" | "R" | "S" | "T" | "V" | "W" | "X" | "Z" | "TAB"
            )
        {
            return Err("Combinación de teclas no permitida en Drive.".into());
        }
        let mut inputs = Vec::new();
        for modifier in modifiers {
            inputs.push(keyboard(
                if matches!(*modifier, "CTRL" | "CONTROL") {
                    VK_CONTROL
                } else {
                    VK_SHIFT
                },
                false,
            ));
        }
        inputs.push(keyboard(primary, false));
        inputs.push(keyboard(primary, true));
        for modifier in modifiers.iter().rev() {
            inputs.push(keyboard(
                if matches!(*modifier, "CTRL" | "CONTROL") {
                    VK_CONTROL
                } else {
                    VK_SHIFT
                },
                true,
            ));
        }
        crate::observe::ensure_writable_focus(hwnd)?;
        verify_foreground(hwnd)?;
        ensure_no_physical_modifiers()?;
        return send(&inputs);
    }
    // validate_command has already checked the arity and integer ranges.
    if let Some((verb, coordinates)) = line.split_once(' ') {
        let parts: Vec<_> = coordinates.split_whitespace().collect();
        let number = |i: usize| {
            parts
                .get(i)
                .and_then(|v| v.parse::<i32>().ok())
                .ok_or("Coordenada inválida.")
        };
        let (x, y) = (number(0)?, number(1)?);
        let mut client = RECT::default();
        unsafe { GetClientRect(hwnd, &mut client) }.map_err(|_| "No se pudo leer la ventana.")?;
        let mut top_left = POINT {
            x: client.left,
            y: client.top,
        };
        let mut bottom_right = POINT {
            x: client.right,
            y: client.bottom,
        };
        let converted = unsafe {
            ClientToScreen(hwnd, &mut top_left).as_bool()
                && ClientToScreen(hwnd, &mut bottom_right).as_bool()
        };
        if !converted {
            return Err("No se pudo determinar el área de la ventana.".into());
        }
        if x < top_left.x || x >= bottom_right.x || y < top_left.y || y >= bottom_right.y {
            return Err(
                "El clic de Drive debe quedar dentro del área útil de la ventana seleccionada."
                    .into(),
            );
        }
        verify_foreground(hwnd)?;
        if pointer_speed_pct > 0 {
            let mut cur = POINT::default();
            if unsafe { GetCursorPos(&mut cur) }.is_ok() {
                let step_ms = 8u64;
                let pts = path(
                    P {
                        x: cur.x as f64,
                        y: cur.y as f64,
                    },
                    P {
                        x: x as f64,
                        y: y as f64,
                    },
                    step_ms,
                    pointer_speed_pct,
                );
                move_along_path(hwnd, &pts, step_ms, &cancelled)?;
            }
        }
        if cancelled() {
            return Err("Movimiento cancelado antes del clic.".into());
        }
        verify_foreground(hwnd)?;
        unsafe { SetCursorPos(x, y) }.map_err(|_| "No se pudo mover el puntero.".to_string())?;
        // A topmost popup can cover the target without taking keyboard focus.
        use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, WindowFromPoint, GA_ROOT};
        let mut actual = POINT::default();
        unsafe { GetCursorPos(&mut actual) }.map_err(|_| "No pude verificar el puntero.")?;
        let root = unsafe { GetAncestor(WindowFromPoint(actual), GA_ROOT) };
        if actual.x != x || actual.y != y || root != hwnd || cancelled() {
            return Err("El destino del clic cambió o está cubierto. Clic cancelado.".into());
        }
        verify_foreground(hwnd)?;
        ensure_no_physical_modifiers()?;
        match verb {
            "move" => Ok(()),
            "scroll" => wheel(number(2)?, number(3)?),
            "drag" => {
                let (end_x, end_y) = (number(2)?, number(3)?);
                if !(top_left.x..bottom_right.x).contains(&end_x)
                    || !(top_left.y..bottom_right.y).contains(&end_y)
                {
                    return Err("Arrastre fuera de la ventana.".into());
                }
                mouse(MOUSEEVENTF_LEFTDOWN, 0, 0, 0)?;
                let result = (|| {
                    for i in 1..=24 {
                        let interpolate = |a: i32, b: i32| {
                            (a as f64 + (b as f64 - a as f64) * i as f64 / 24.).round() as i32
                        };
                        let p = POINT {
                            x: interpolate(x, end_x),
                            y: interpolate(y, end_y),
                        };
                        verify_foreground(hwnd)?;
                        if cancelled()
                            || unsafe { GetAncestor(WindowFromPoint(p), GA_ROOT) } != hwnd
                        {
                            return Err("Arrastre interrumpido.".into());
                        }
                        unsafe { SetCursorPos(p.x, p.y) }.map_err(|_| "No se pudo arrastrar.")?;
                        std::thread::sleep(std::time::Duration::from_millis(8));
                    }
                    Ok(())
                })();
                result.and(
                    mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0)
                        .or_else(|_| mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0)),
                )
            }
            "double" => {
                mouse_click(false)?;
                verify_foreground(hwnd)?;
                unsafe { GetCursorPos(&mut actual) }
                    .map_err(|_| "No pude verificar el puntero.")?;
                if cancelled()
                    || actual.x != x
                    || actual.y != y
                    || unsafe { GetAncestor(WindowFromPoint(actual), GA_ROOT) } != hwnd
                {
                    return Err("Doble clic interrumpido.".into());
                }
                mouse_click(false)
            }
            "click" => mouse_click(parts.get(2) == Some(&"right")),
            _ => Err("Acción de ratón desconocida.".into()),
        }
    } else {
        Err("Faltan coordenadas.".into())
    }
}

fn mouse_event(flags: MOUSE_EVENT_FLAGS, data: i32, dx: i32, dy: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                mouseData: data as u32,
                dx,
                dy,
                dwExtraInfo: crate::stop_hook::ARESDIVE_EXTRA_INFO,
                ..Default::default()
            },
        },
    }
}

pub(crate) fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32, dx: i32, dy: i32) -> Result<(), String> {
    send(&[mouse_event(flags, data, dx, dy)])
}

pub(crate) fn mouse_click(right: bool) -> Result<(), String> {
    let (down, up) = if right {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    } else {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    };
    send(&[mouse_event(down, 0, 0, 0), mouse_event(up, 0, 0, 0)])
}

pub(crate) fn wheel(dx: i32, dy: i32) -> Result<(), String> {
    for (delta, flag) in [(dx, MOUSEEVENTF_HWHEEL), (dy, MOUSEEVENTF_WHEEL)] {
        if delta != 0 {
            mouse(flag, delta.clamp(-20, 20) * 120, 0, 0)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_pointer_motion_cancels_but_rounding_does_not() {
        let target = P { x: -200.4, y: 70.5 };
        assert!(!pointer_diverged(target, POINT { x: -200, y: 71 }));
        assert!(pointer_diverged(target, POINT { x: -193, y: 71 }));
        assert!(pointer_diverged(target, POINT { x: -205, y: 65 }));
    }

    #[test]
    fn modifier_error_message_names_held_key() {
        assert_eq!(
            format_held_modifier_error("Ctrl"),
            "Suelta Ctrl antes de enviar el atajo o texto."
        );
    }

    #[test]
    fn bezier_path_starts_at_origin_and_ends_exact_at_destination() {
        let a = P { x: 100.0, y: 120.0 };
        let b = P {
            x: 1000.0,
            y: 120.0,
        };
        let pts = path(a, b, 8, 100);
        assert!(pts.len() >= 10);
        assert_eq!(pts[0], a);
        assert_eq!(*pts.last().unwrap(), b);
        for p in &pts {
            assert!((p.y - 120.0).abs() <= 60.0 + 1e-6);
        }
        let d = duration_ms(900.0, 100);
        assert!((160..=700).contains(&d));
        assert_eq!(duration_ms(900.0, 0), 0);
        assert_eq!(path(a, b, 8, 0), vec![b]);
    }

    #[test]
    fn drive_keys_are_allowlisted() {
        assert_eq!(key("ENTER"), Some(VK_RETURN));
        assert_eq!(key("return"), Some(VK_RETURN));
        assert_eq!(key("F4"), None);
        assert_eq!(key("DELETE"), Some(VK_DELETE));
        assert!(validate_command("type \"hello\"").is_ok());
        assert!(validate_command("press CTRL+S").is_ok());
        assert!(validate_command("press ctrl+l").is_ok());
        assert!(validate_command("press CTRL+T").is_ok());
        assert!(validate_command("press #2").is_err());
        assert!(validate_command("click 20 30 left").is_ok());
        assert!(validate_command("click 20 30 middle").is_err());

        // Extended navigation keys carry KEYEVENTF_EXTENDEDKEY & ARESDIVE_EXTRA_INFO
        let left_in = keyboard(VK_LEFT, false);
        unsafe {
            assert!(left_in.Anonymous.ki.dwFlags.contains(KEYEVENTF_EXTENDEDKEY));
            assert_eq!(
                left_in.Anonymous.ki.dwExtraInfo,
                crate::stop_hook::ARESDIVE_EXTRA_INFO
            );
        }

        // Typed pieces map CRLF/LF -> VK_RETURN, TAB -> VK_TAB, and keep surrogate pairs intact
        let pieces = typed_pieces("A\r\n\t😀");
        assert_eq!(pieces.len(), 4);
        assert_eq!(pieces[1], TypedPiece::Key(VK_RETURN));
        assert_eq!(pieces[2], TypedPiece::Key(VK_TAB));
        assert!(matches!(pieces[3], TypedPiece::Char(_, 2)));
    }
}
