use tauri::{Manager, PhysicalPosition, Runtime, WebviewWindow};

#[derive(Clone, Copy, Debug)]
struct Rect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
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

pub fn position_bar<R: Runtime>(window: &WebviewWindow<R>, use_cursor: bool) -> Result<(), String> {
    let cursor_monitor = if use_cursor {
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
    let monitor = cursor_monitor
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
            .unwrap_or_default().bar_position != "bottom";
        let (x, y) = place_bar(
            rect,
            size.width,
            size.height,
            top,
            (6.0 * monitor.scale_factor()).round() as i32,
        );
        window
            .set_position(PhysicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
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
}
