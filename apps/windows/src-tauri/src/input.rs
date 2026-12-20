//! Narrow, foreground-only SendInput actions used by experimental Drive mode.
use std::collections::BTreeSet;
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::ClientToScreen,
    UI::{
        Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
            KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN,
            MOUSEEVENTF_RIGHTUP, MOUSEINPUT, VIRTUAL_KEY, VK_A, VK_BACK, VK_C, VK_CONTROL,
            VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_NEXT, VK_RETURN, VK_RIGHT,
            VK_S, VK_SHIFT, VK_TAB, VK_UP, VK_V, VK_X, VK_Z,
        },
        WindowsAndMessaging::{
            GetClientRect, GetForegroundWindow, GetWindowRect, SetCursorPos, SetForegroundWindow,
        },
    },
};

fn keyboard(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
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
                ..Default::default()
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<(), String> {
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
    Some(match name {
        "ENTER" => VK_RETURN,
        "TAB" => VK_TAB,
        "ESC" | "ESCAPE" => VK_ESCAPE,
        "BACKSPACE" => VK_BACK,
        "DELETE" => VK_DELETE,
        "LEFT" => VK_LEFT,
        "RIGHT" => VK_RIGHT,
        "UP" => VK_UP,
        "DOWN" => VK_DOWN,
        "HOME" => VK_HOME,
        "END" => VK_END,
        "PAGEUP" => windows::Win32::UI::Input::KeyboardAndMouse::VK_PRIOR,
        "PAGEDOWN" => VK_NEXT,
        "A" => VK_A,
        "C" => VK_C,
        "S" => VK_S,
        "V" => VK_V,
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
        let keys: Vec<&str> = chord.split('+').collect();
        let key_name = *keys.last().ok_or("Tecla vacía.")?;
        if key_name.starts_with('#') || key(key_name).is_none() {
            return Err("Tecla no permitida en Drive.".into());
        }
        let modifiers = &keys[..keys.len() - 1];
        if modifiers.len() > 1
            || modifiers
                .iter()
                .any(|modifier| !matches!(*modifier, "CTRL" | "SHIFT"))
        {
            return Err("Drive solo permite combinaciones Ctrl o Shift aprobadas.".into());
        }
        if !modifiers.is_empty() && !matches!(key_name, "A" | "C" | "S" | "V" | "X" | "Z" | "TAB") {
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
    Err("Drive admite únicamente click, type y press permitidos.".into())
}

pub(crate) fn execute(hwnd_value: isize, line: &str) -> Result<(), String> {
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
        let mut inputs = Vec::with_capacity(text.encode_utf16().count() * 2);
        for unit in text.encode_utf16() {
            inputs.push(unicode(unit, false));
            inputs.push(unicode(unit, true));
        }
        verify_foreground(hwnd)?;
        return send(&inputs);
    }
    if let Some(chord) = line.strip_prefix("press ") {
        let keys: Vec<&str> = chord.split('+').collect();
        let key_name = *keys.last().ok_or("Tecla vacía.")?;
        let primary = key(key_name).ok_or("Tecla no permitida en Drive.")?;
        let modifiers = &keys[..keys.len() - 1];
        if modifiers.len() > 1
            || modifiers
                .iter()
                .any(|modifier| !matches!(*modifier, "CTRL" | "SHIFT"))
        {
            return Err("Drive solo permite combinaciones Ctrl o Shift aprobadas.".into());
        }
        if !modifiers.is_empty() && !matches!(key_name, "A" | "C" | "S" | "V" | "X" | "Z" | "TAB") {
            return Err("Combinación de teclas no permitida en Drive.".into());
        }
        let mut inputs = Vec::new();
        for modifier in modifiers {
            inputs.push(keyboard(
                if *modifier == "CTRL" {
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
                if *modifier == "CTRL" {
                    VK_CONTROL
                } else {
                    VK_SHIFT
                },
                true,
            ));
        }
        verify_foreground(hwnd)?;
        return send(&inputs);
    }
    if let Some(coordinates) = line.strip_prefix("click ") {
        let parts: Vec<&str> = coordinates.split_whitespace().collect();
        if !(parts.len() == 2 || parts.len() == 3) {
            return Err("Drive admite «click X Y [left|right]».".into());
        }
        let x = parts[0]
            .parse::<i32>()
            .map_err(|_| "Coordenada X inválida.")?;
        let y = parts[1]
            .parse::<i32>()
            .map_err(|_| "Coordenada Y inválida.")?;
        let button = if parts.len() == 2 { "left" } else { parts[2] };
        let (down, up) = match button {
            "left" => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
            _ => return Err("Drive solo admite clic izquierdo o derecho.".into()),
        };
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
        unsafe { SetCursorPos(x, y) }.map_err(|_| "No se pudo mover el puntero.".to_string())?;
        send(&[
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dwFlags: down,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dwFlags: up,
                        ..Default::default()
                    },
                },
            },
        ])
    } else {
        Err("Drive admite únicamente click X Y, type «texto» y press con teclas permitidas.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_keys_are_allowlisted() {
        assert_eq!(key("ENTER"), Some(VK_RETURN));
        assert_eq!(key("F4"), None);
        assert_eq!(key("DELETE"), Some(VK_DELETE));
        assert!(validate_command("type \"hello\"").is_ok());
        assert!(validate_command("press CTRL+S").is_ok());
        assert!(validate_command("press #2").is_err());
        assert!(validate_command("click 20 30 left").is_ok());
        assert!(validate_command("click 20 30 middle").is_err());
    }
}
