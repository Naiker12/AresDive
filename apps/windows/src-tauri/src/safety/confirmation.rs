// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use crate::{dock::Rect, observe::ElementRect};
use std::sync::Mutex;
use tauri::{Emitter, Manager};

#[derive(Default)]
struct Inner { anchor: Option<(String, ElementRect, Option<String>)>, shown: Option<String>, previous_foreground: Option<isize> }
#[derive(Default)]
pub struct ConfirmationAnchor(Mutex<Inner>);
impl ConfirmationAnchor {
    pub fn set(&self, anchor: Option<(String, ElementRect, Option<String>)>) {
        if let Ok(mut inner) = self.0.lock() { inner.anchor = anchor; }
    }
}

fn place_confirmation(work: Rect, target: ElementRect, size: (u32, u32), gap: i32) -> Option<(i32, i32)> {
    let (left, top) = (i64::from(work.x), i64::from(work.y));
    let right = left + i64::from(work.width);
    let bottom = top + i64::from(work.height);
    let (width, height) = (i64::from(size.0), i64::from(size.1));
    if width > i64::from(work.width) || height > i64::from(work.height) { return None; }
    let center = i64::from(target.x) + i64::from(target.w) / 2;
    let x = (center - width / 2).clamp(left, right - width);
    let below = i64::from(target.y) + i64::from(target.h) + i64::from(gap.max(0));
    let above = i64::from(target.y) - height - i64::from(gap.max(0));
    let y = if below >= top && below + height <= bottom { below }
        else if above >= top && above + height <= bottom { above }
        else { return None; };
    Some((x as i32, y as i32))
}

#[tauri::command]
pub fn confirmation_ready(state: tauri::State<'_, ConfirmationAnchor>) -> Result<Option<serde_json::Value>, String> {
    let inner = state.0.lock().map_err(|e| e.to_string())?;
    Ok(inner.shown.as_ref().and_then(|shown| inner.anchor.as_ref()
        .filter(|(id, _, _)| id == shown)
        .map(|(id, _, label)| serde_json::json!({"id": id, "label": label}))))
}

fn hide_window(window: &tauri::WebviewWindow, inner: &mut Inner) -> Result<(), String> {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow, SetForegroundWindow}};
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    let was_focused = unsafe { GetForegroundWindow() == hwnd };
    let previous = inner.previous_foreground.take();
    inner.shown = None;
    let _ = window.emit("confirmation:clear", ());
    window.hide().map_err(|e| e.to_string())?;
    if was_focused {
        if let Some(value) = previous {
            let target = HWND(value as *mut std::ffi::c_void);
            unsafe { if IsWindow(Some(target)).as_bool() { let _ = SetForegroundWindow(target); } }
        }
    }
    Ok(())
}

#[tauri::command]
pub fn confirmation_visibility(app: tauri::AppHandle, state: tauri::State<'_, ConfirmationAnchor>, request_id: Option<String>, previous_id: Option<String>) -> Result<bool, String> {
    let window = app.get_webview_window("confirmation").ok_or("Confirmación no disponible")?;
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    let Some(id) = request_id else {
        if previous_id.is_some() && inner.shown == previous_id {
            hide_window(&window, &mut inner)?;
        }
        return Ok(false);
    };
    if inner.shown.as_ref().is_some_and(|shown| Some(shown) == previous_id.as_ref() && shown != &id) {
        hide_window(&window, &mut inner)?;
    }
    let Some((anchor_id, rect, label)) = inner.anchor.as_ref() else { return Ok(false); };
    if anchor_id != &id { return Ok(false); }
    if inner.shown.as_ref() == Some(&id) && window.is_visible().unwrap_or(false) { return Ok(true); }
    let rect = *rect;
    let label = label.clone();
    let x = i64::from(rect.x) + i64::from(rect.w) / 2;
    let y = i64::from(rect.y) + i64::from(rect.h) / 2;
    let monitor = window.available_monitors().map_err(|e| e.to_string())?.into_iter().find(|m| {
        let p = m.position(); let size = m.size();
        x >= i64::from(p.x) && x < i64::from(p.x) + i64::from(size.width)
            && y >= i64::from(p.y) && y < i64::from(p.y) + i64::from(size.height)
    });
    let Some(monitor) = monitor else { return Ok(false); };
    let work = monitor.work_area();
    let work = Rect { x: work.position.x, y: work.position.y, width: work.size.width, height: work.size.height };
    let size = window.outer_size().map_err(|e| e.to_string())?;
    let Some((x, y)) = place_confirmation(work, rect, (size.width, size.height), (8.0 * monitor.scale_factor()).round() as i32) else { return Ok(false); };
    window.set_position(tauri::PhysicalPosition::new(x, y)).map_err(|e| e.to_string())?;
    crate::settings::emit_appearance(&app);
    let previous = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    inner.previous_foreground = (!previous.0.is_null()).then_some(previous.0 as isize);
    inner.shown = Some(id.clone());
    let result = (|| -> Result<(), String> {
        window.emit("confirmation:show", serde_json::json!({"id": id, "label": label})).map_err(|e| e.to_string())?;
        crate::visual_windows::set_visual_window_focus(&window, true)?;
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = hide_window(&window, &mut inner);
        return Err(error);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capability_only_exposes_snapshot_and_decision_bridge() {
        let cap: serde_json::Value = serde_json::from_str(include_str!("../../capabilities/confirmation.json")).unwrap();
        let commands: Vec<_> = cap["permissions"].as_array().unwrap().iter().filter_map(|p| p.as_str()).filter(|p| p.starts_with("allow-")).collect();
        assert_eq!(commands, ["allow-actions-ready", "allow-actions-request", "allow-confirmation-ready"]);
    }
    #[test]
    fn follows_target_and_flips_at_edges() {
        let work = Rect { x: -1920, y: 0, width: 1920, height: 1040 };
        let target = ElementRect { x: -1000, y: 200, w: 120, h: 40 };
        assert_eq!(place_confirmation(work, target, (370, 112), 8), Some((-1125, 248)));
        let bottom = ElementRect { y: 990, ..target };
        assert_eq!(place_confirmation(work, bottom, (370, 112), 8), Some((-1125, 870)));
        assert_eq!(place_confirmation(work, target, (2000, 112), 8), None);
    }
    #[test]
    fn refuses_to_cover_a_target_when_no_side_fits() {
        let work = Rect { x: 0, y: 0, width: 400, height: 180 };
        let target = ElementRect { x: 100, y: 40, w: 80, h: 100 };
        assert_eq!(place_confirmation(work, target, (370, 112), 8), None);
    }
}
