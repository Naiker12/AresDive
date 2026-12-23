// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use std::sync::Mutex;
use tauri::{Manager, PhysicalPosition, Runtime, WebviewWindow};

static LAST_BAR_POSITION: Mutex<Option<(i32, i32)>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

fn place_bar(work: Rect, width: u32, height: u32, top: bool, margin: i32) -> (i32, i32) {
    let margin = margin.max(0);
    let x = work.x + ((work.width as i64 - width as i64).max(0) / 2) as i32;
    let available = (work.height as i64 - height as i64).max(0) as i32;
    let y = work.y
        + if top {
            margin.min(available)
        } else {
            (available - margin).max(0)
        };
    (x, y)
}

fn clamp_bar_position(work: Rect, position: (i32, i32), size: (u32, u32)) -> (i32, i32) {
    let min_x = i64::from(work.x);
    let min_y = i64::from(work.y);
    let max_x = (min_x + i64::from(work.width) - i64::from(size.0)).max(min_x);
    let max_y = (min_y + i64::from(work.height) - i64::from(size.1)).max(min_y);
    (
        i64::from(position.0).clamp(min_x, max_x) as i32,
        i64::from(position.1).clamp(min_y, max_y) as i32,
    )
}

pub fn remember_bar_position(x: i32, y: i32) {
    if let Ok(mut position) = LAST_BAR_POSITION.lock() {
        *position = Some((x, y));
    }
}

pub fn clear_bar_position() {
    if let Ok(mut position) = LAST_BAR_POSITION.lock() {
        *position = None;
    }
}

fn last_bar_position() -> Option<(i32, i32)> {
    LAST_BAR_POSITION.lock().ok().and_then(|position| *position)
}

/// Positions an auxiliary window (`notice` or `actions`) directly below the bar
/// when `bar_top` is true (default), or above the bar when `bar_top` is false,
/// falling back to the opposite side only when it does not fit in the work area.
pub fn place_auxiliary(
    work: Rect,
    bar_pos: (i32, i32),
    bar_size: (u32, u32),
    aux_size: (u32, u32),
    bar_top: bool,
    gap: i32,
) -> (i32, i32) {
    let left = i64::from(work.x);
    let top = i64::from(work.y);
    let right = left + i64::from(work.width);
    let bottom = top + i64::from(work.height);
    let aux_w = i64::from(aux_size.0);
    let aux_h = i64::from(aux_size.1);
    let gap = i64::from(gap.max(0));

    let x = (i64::from(bar_pos.0) + i64::from(bar_size.0) / 2 - aux_w / 2)
        .clamp(left, (right - aux_w).max(left));

    let above = i64::from(bar_pos.1) - aux_h - gap;
    let below = i64::from(bar_pos.1) + i64::from(bar_size.1) + gap;
    let max_y = (bottom - aux_h).max(top);

    let y = if bar_top {
        if below + aux_h <= bottom {
            below
        } else if above >= top {
            above
        } else {
            below.clamp(top, max_y)
        }
    } else if above >= top {
        above
    } else {
        below.clamp(top, max_y)
    };
    (x as i32, y as i32)
}

pub fn position_auxiliary<R: Runtime>(
    app: &tauri::AppHandle<R>,
    window: &WebviewWindow<R>,
) -> Result<(), String> {
    let Some(bar) = app.get_webview_window("command-bar") else {
        return Ok(());
    };
    if let (Ok(pos), Ok(bar_size), Ok(aux_size), Ok(Some(monitor))) = (
        bar.outer_position(),
        bar.outer_size(),
        window.outer_size(),
        bar.current_monitor(),
    ) {
        let work = monitor.work_area();
        let rect = Rect {
            x: work.position.x,
            y: work.position.y,
            width: work.size.width,
            height: work.size.height,
        };
        let bar_top = crate::settings::load_preferences(app.clone())
            .unwrap_or_default()
            .bar_position
            != "bottom";
        let gap = if window.label() == "notice" { 2.0 } else { 8.0 };
        let gap = (gap * monitor.scale_factor()).round() as i32;
        let (x, y) = place_auxiliary(
            rect,
            (pos.x, pos.y),
            (bar_size.width, bar_size.height),
            (aux_size.width, aux_size.height),
            bar_top,
            gap,
        );
        window
            .set_position(PhysicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// On first show, leave room for an existing floating toolbar. Never move
// a bar the user has already positioned.
fn avoid_toolbar(work: Rect, pos: (i32, i32), size: (u32, u32)) -> (i32, i32) {
    use windows::Win32::{Foundation::{POINT, RECT}, UI::WindowsAndMessaging::*};
    let (x, y) = pos;
    let (w, h) = (size.0 as i32, size.1 as i32);
    unsafe {
        let hit = WindowFromPoint(POINT { x: x + w / 2, y: y + h / 2 });
        let root = GetAncestor(hit, GA_ROOT);
        let mut pid = 0;
        GetWindowThreadProcessId(root, Some(&mut pid));
        let mut r = RECT::default();
        if pid == 0 || pid == std::process::id() || GetWindowRect(root, &mut r).is_err()
            || r.bottom - r.top > h * 4 || r.right - r.left > w * 3
            || GetWindowLongW(root, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0 {
            return pos;
        }
        if r.right + 6 + w <= work.x + work.width as i32 { return (r.right + 6, y); }
        if r.left - 6 - w >= work.x { return (r.left - 6 - w, y); }
    }
    pos
}

pub fn position_bar<R: Runtime>(window: &WebviewWindow<R>, use_cursor: bool) -> Result<(), String> {
    let remembered = last_bar_position();
    let cursor_monitor = if use_cursor && remembered.is_none() {
        let mut point = windows::Win32::Foundation::POINT::default();
        if unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point) }.is_ok() {
            window.available_monitors().ok().and_then(|monitors| {
                monitors.into_iter().find(|monitor| {
                    let p = monitor.position();
                    let s = monitor.size();
                    i64::from(point.x) >= i64::from(p.x)
                        && i64::from(point.x) < i64::from(p.x) + i64::from(s.width)
                        && i64::from(point.y) >= i64::from(p.y)
                        && i64::from(point.y) < i64::from(p.y) + i64::from(s.height)
                })
            })
        } else {
            None
        }
    } else {
        None
    };
    let monitor = remembered
        .and_then(|_| window.current_monitor().ok().flatten())
        .or(cursor_monitor)
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let work = monitor.work_area();
        let size = window.outer_size().map_err(|e| e.to_string())?;
        let rect = Rect {
            x: work.position.x,
            y: work.position.y,
            width: work.size.width,
            height: work.size.height,
        };
        let top = crate::settings::load_preferences(window.app_handle().clone())
            .unwrap_or_default()
            .bar_position
            != "bottom";
        let (x, y) = remembered.map_or_else(
            || {
                place_bar(
                    rect,
                    size.width,
                    size.height,
                    top,
                    (11.0 * monitor.scale_factor()).round() as i32,
                )
            },
            |position| clamp_bar_position(rect, position, (size.width, size.height)),
        );
        let (x, y) = if remembered.is_none() {
            avoid_toolbar(rect, (x, y), (size.width, size.height))
        } else { (x, y) };
        window
            .set_position(PhysicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
        remember_bar_position(x, y);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_at_work_area_edges_with_negative_coordinates() {
        let work = Rect {
            x: -1920,
            y: 40,
            width: 1920,
            height: 1040,
        };
        assert_eq!(place_bar(work, 168, 52, false, 6), (-1044, 1022));
        assert_eq!(place_bar(work, 168, 52, true, 6), (-1044, 46));
    }
    #[test]
    fn dragged_position_stays_inside_the_work_area() {
        let work = Rect {
            x: -1920,
            y: 40,
            width: 1920,
            height: 1040,
        };
        assert_eq!(
            clamp_bar_position(work, (-2200, 1400), (168, 52)),
            (-1920, 1028)
        );
        assert_eq!(
            clamp_bar_position(work, (-1700, 260), (168, 52)),
            (-1700, 260)
        );
    }
    #[test]
    fn resizing_preserves_bottom_anchor() {
        let work = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let small = place_bar(work, 168, 52, false, 6);
        let expanded = place_bar(work, 390, 440, false, 6);
        assert_eq!(small.1 + 52, expanded.1 + 440);
    }
    #[test]
    fn places_auxiliary_below_top_bar_and_above_bottom_bar() {
        let work = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        // Top bar (y=6, h=52) -> notice goes below at y = 6 + 52 + 8 = 66
        let (x_top, y_top) = place_auxiliary(work, (876, 6), (168, 52), (300, 40), true, 8);
        assert_eq!((x_top, y_top), (810, 66));

        // Bottom bar (y=982, h=52) -> notice goes above at y = 982 - 40 - 8 = 934
        let (x_bot, y_bot) = place_auxiliary(work, (876, 982), (168, 52), (300, 40), false, 8);
        assert_eq!((x_bot, y_bot), (810, 934));
    }

    #[test]
    fn notice_tracks_a_dragged_bar_and_stays_inside_work_area() {
        let work = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };

        // A dragged bar near the right edge keeps the notice centered under it,
        // clamped to the work area instead of centered on the whole screen.
        let top = place_auxiliary(work, (1740, 18), (168, 52), (360, 42), true, 8);
        assert_eq!(top, (1560, 78));

        // If there is no room below the top-positioned bar, the notice flips above.
        let near_bottom = place_auxiliary(work, (1740, 970), (168, 52), (360, 42), true, 8);
        assert_eq!(near_bottom, (1560, 920));
    }
}
