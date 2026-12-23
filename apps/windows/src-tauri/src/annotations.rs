// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Visual guidance annotations rendered on the click-through `pointer-layer` window.
//! Zero-execution, informational only: arrow, circle, highlight, point, note, and clear.
use crate::observe::ElementRect;
use serde_json::{json, Value};
use std::collections::HashMap;
use tauri::{Emitter, Manager, Runtime};

const MAX_NOTE_CHARS: usize = 240;
const MAX_COORD: i32 = 16_384;

fn clean_text(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .take(MAX_NOTE_CHARS)
        .collect::<String>()
        .trim()
        .to_string()
}

fn valid_coord(v: i32) -> bool {
    (-MAX_COORD..=MAX_COORD).contains(&v)
}

/// Parse a guidance command line into a normalized JSON annotation payload.
/// Returns `None` for non-annotation commands or invalid arguments.
pub fn parse_annotation(
    id: &str,
    line: &str,
    rects: Option<&HashMap<u32, (ElementRect, Option<String>)>>,
    origin_x: i32,
    origin_y: i32,
    scale: f64,
) -> Option<Value> {
    let trimmed = line.trim();
    let mut parts = trimmed.split_whitespace();
    let cmd = parts.next()?;
    let rest = trimmed.strip_prefix(cmd)?.trim();
    let safe_scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };

    match cmd {
        "clear" if rest.is_empty() => Some(json!({ "kind": "clear" })),
        "note" => {
            let text: String = serde_json::from_str(rest).ok()?;
            let cleaned = clean_text(&text);
            if cleaned.is_empty() {
                return None;
            }
            Some(json!({
                "kind": "note",
                "id": id,
                "text": cleaned,
                "origin_x": origin_x,
                "origin_y": origin_y,
                "scale": safe_scale,
            }))
        }
        "arrow" => {
            let coords: Vec<i32> = parts.map(|p| p.parse::<i32>().ok()).collect::<Option<_>>()?;
            if coords.len() != 4 || !coords.iter().copied().all(valid_coord) {
                return None;
            }
            Some(json!({
                "kind": "arrow",
                "id": id,
                "x1": coords[0],
                "y1": coords[1],
                "x2": coords[2],
                "y2": coords[3],
                "origin_x": origin_x,
                "origin_y": origin_y,
                "scale": safe_scale,
            }))
        }
        "circle" => {
            let coords: Vec<i32> = parts.map(|p| p.parse::<i32>().ok()).collect::<Option<_>>()?;
            if coords.len() != 3
                || !valid_coord(coords[0])
                || !valid_coord(coords[1])
                || !(4..=2000).contains(&coords[2])
            {
                return None;
            }
            Some(json!({
                "kind": "circle",
                "id": id,
                "x": coords[0],
                "y": coords[1],
                "r": coords[2],
                "origin_x": origin_x,
                "origin_y": origin_y,
                "scale": safe_scale,
            }))
        }
        "highlight" => {
            let coords: Vec<i32> = parts.map(|p| p.parse::<i32>().ok()).collect::<Option<_>>()?;
            if coords.len() != 4
                || !valid_coord(coords[0])
                || !valid_coord(coords[1])
                || !(4..=MAX_COORD).contains(&coords[2])
                || !(4..=MAX_COORD).contains(&coords[3])
            {
                return None;
            }
            Some(json!({
                "kind": "highlight",
                "id": id,
                "x": coords[0],
                "y": coords[1],
                "w": coords[2],
                "h": coords[3],
                "origin_x": origin_x,
                "origin_y": origin_y,
                "scale": safe_scale,
            }))
        }
        "point" => {
            let first = parts.next()?;
            if let Some(digits) = first.strip_prefix('#') {
                let ref_id = digits.parse::<u32>().ok()?;
                let (r, label) = rects?.get(&ref_id)?;
                let note_raw = rest.strip_prefix(first)?.trim();
                let text = if note_raw.is_empty() {
                    label.clone().unwrap_or_default()
                } else {
                    clean_text(&serde_json::from_str::<String>(note_raw).ok()?)
                };
                Some(json!({
                    "kind": "point",
                    "id": id,
                    "x": r.x + r.w / 2,
                    "y": r.y + r.h / 2,
                    "w": r.w,
                    "h": r.h,
                    "text": text,
                    "origin_x": origin_x,
                    "origin_y": origin_y,
                    "scale": safe_scale,
                }))
            } else {
                let x = first.parse::<i32>().ok()?;
                let y = parts.next()?.parse::<i32>().ok()?;
                if !valid_coord(x) || !valid_coord(y) {
                    return None;
                }
                let after_y = parts.collect::<Vec<_>>().join(" ");
                let text = if after_y.is_empty() {
                    String::new()
                } else {
                    clean_text(&serde_json::from_str::<String>(&after_y).ok()?)
                };
                Some(json!({
                    "kind": "point",
                    "id": id,
                    "x": x,
                    "y": y,
                    "w": 24,
                    "h": 24,
                    "text": text,
                    "origin_x": origin_x,
                    "origin_y": origin_y,
                    "scale": safe_scale,
                }))
            }
        }
        _ => None,
    }
}

pub fn emit_clear<R: Runtime>(app: &tauri::AppHandle<R>) {
    let _ = app.emit("agent-annotation", json!({ "kind": "clear" }));
}

pub fn emit_from_command<R: Runtime>(
    app: &tauri::AppHandle<R>,
    id: &str,
    line: &str,
    rects: Option<&HashMap<u32, (ElementRect, Option<String>)>>,
) {
    if !crate::settings::load_preferences(app.clone())
        .map(|p| p.visual_effects)
        .unwrap_or(true)
    {
        return;
    }
    let (origin_x, origin_y, _, _) = crate::virtual_screen_bounds();
    let scale = app
        .get_webview_window("pointer-layer")
        .and_then(|w| w.scale_factor().ok())
        .unwrap_or(1.0);
    let Some(payload) = parse_annotation(id, line, rects, origin_x, origin_y, scale) else {
        return;
    };
    if payload["kind"] != "clear" {
        crate::settings::emit_appearance(app);
        if let Some(layer) = app.get_webview_window("pointer-layer") {
            let _ = layer.set_ignore_cursor_events(true);
            if layer.is_visible().ok() == Some(false) {
                let _ = crate::visual_windows::show_without_activation(&layer);
            }
        }
    }
    let _ = app.emit("agent-annotation", payload);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_visual_guidance_commands() {
        let mut rects = HashMap::new();
        rects.insert(
            3,
            (
                ElementRect {
                    x: 100,
                    y: 200,
                    w: 80,
                    h: 30,
                },
                Some("Modo oscuro".into()),
            ),
        );

        let arrow = parse_annotation("a1", "arrow 10 20 300 400", None, 0, 0, 1.5).unwrap();
        assert_eq!(arrow["kind"], "arrow");
        assert_eq!(arrow["x2"], 300);
        assert_eq!(arrow["scale"], 1.5);

        let circle = parse_annotation("c1", "circle 120 220 45", None, 0, 0, 1.0).unwrap();
        assert_eq!(circle["kind"], "circle");
        assert_eq!(circle["r"], 45);
        assert!(parse_annotation("c2", "circle 10 10 0", None, 0, 0, 1.0).is_none());

        let hl = parse_annotation("h1", "highlight 50 60 200 100", None, 0, 0, 1.0).unwrap();
        assert_eq!(hl["kind"], "highlight");
        assert_eq!(hl["w"], 200);

        let note = parse_annotation("n1", r#"note "Pulsa aquí\tpor favor""#, None, 0, 0, 1.0).unwrap();
        assert_eq!(note["kind"], "note");
        assert!(!note["text"].as_str().unwrap().contains('\t'));

        let pt = parse_annotation("p1", r#"point #3 "Activa esto""#, Some(&rects), 0, 0, 1.0).unwrap();
        assert_eq!(pt["kind"], "point");
        assert_eq!(pt["x"], 140);
        assert_eq!(pt["y"], 215);
        assert_eq!(pt["text"], "Activa esto");

        let pt_default = parse_annotation("p2", "point #3", Some(&rects), 0, 0, 1.0).unwrap();
        assert_eq!(pt_default["text"], "Modo oscuro");

        assert_eq!(
            parse_annotation("cl", "clear", None, 0, 0, 1.0).unwrap()["kind"],
            "clear"
        );
        assert!(parse_annotation("bad", "click 10 20", None, 0, 0, 1.0).is_none());
    }
}
