// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Physical window pixels <-> model image pixels. Never infer desktop coordinates.
use serde_json::Value;
use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::GetWindowRect,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameMap {
    pub left: i32,
    pub top: i32,
    pub win_w: i32,
    pub win_h: i32,
    pub img_w: u32,
    pub img_h: u32,
}

impl FrameMap {
    pub fn for_window(handle: isize, max_side: u32) -> Result<Self, String> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(HWND(handle as *mut _), &mut r) }
            .map_err(|_| "No se pudo localizar la ventana.")?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            return Err("Ventana sin área válida.".into());
        }
        let ratio = (f64::from(max_side) / f64::from(w.max(h))).min(1.0);
        Ok(Self {
            left: r.left,
            top: r.top,
            win_w: w,
            win_h: h,
            img_w: (f64::from(w) * ratio).round().max(1.0) as u32,
            img_h: (f64::from(h) * ratio).round().max(1.0) as u32,
        })
    }
    pub fn to_screen(self, x: i32, y: i32) -> (i32, i32) {
        (
            self.left
                + (f64::from(x) * f64::from(self.win_w) / f64::from(self.img_w)).round() as i32,
            self.top
                + (f64::from(y) * f64::from(self.win_h) / f64::from(self.img_h)).round() as i32,
        )
    }
    pub fn observation(self, elements: &mut Value) {
        if let Some(items) = elements.as_array_mut() {
            for item in items {
                if let Some(r) = item.get_mut("rect") {
                    for (key, offset, scale) in [
                        (
                            "x",
                            self.left,
                            f64::from(self.img_w) / f64::from(self.win_w),
                        ),
                        ("y", self.top, f64::from(self.img_h) / f64::from(self.win_h)),
                        ("w", 0, f64::from(self.img_w) / f64::from(self.win_w)),
                        ("h", 0, f64::from(self.img_h) / f64::from(self.win_h)),
                    ] {
                        if let Some(v) = r[key].as_i64() {
                            let value = ((v as f64 - f64::from(offset)) * scale).round() as i32;
                            r[key] = serde_json::json!(if key == "w" || key == "h" {
                                value.max(1)
                            } else {
                                value
                            });
                        }
                    }
                }
            }
        }
    }
    pub fn command(self, line: &str) -> Result<String, String> {
        let mut p: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        let Some(verb) = p.first().cloned() else {
            return Ok(line.into());
        };
        if !matches!(
            verb.as_str(),
            "click"
                | "double"
                | "move"
                | "drag"
                | "scroll"
                | "point"
                | "arrow"
                | "circle"
                | "highlight"
        ) || p.get(1).is_some_and(|s| s.starts_with('#'))
        {
            return Ok(line.into());
        }
        let pairs = if matches!(verb.as_str(), "drag" | "arrow") {
            2
        } else {
            1
        };
        for i in 0..pairs {
            let j = 1 + i * 2;
            let x: i32 = p
                .get(j)
                .ok_or("Falta X")?
                .parse()
                .map_err(|_| "X inválida")?;
            let y: i32 = p
                .get(j + 1)
                .ok_or("Falta Y")?
                .parse()
                .map_err(|_| "Y inválida")?;
            if x < 0 || y < 0 || x >= self.img_w as i32 || y >= self.img_h as i32 {
                return Err("Coordenadas fuera de la imagen.".into());
            }
            let (sx, sy) = self.to_screen(x, y);
            p[j] = sx.to_string();
            p[j + 1] = sy.to_string();
        }
        if matches!(verb.as_str(), "circle" | "highlight") {
            for (j, scale) in [
                (3, f64::from(self.win_w) / f64::from(self.img_w)),
                (4, f64::from(self.win_h) / f64::from(self.img_h)),
            ] {
                if j == 4 && verb == "circle" {
                    break;
                }
                let v: i32 = p
                    .get(j)
                    .ok_or("Falta tamaño")?
                    .parse()
                    .map_err(|_| "Tamaño inválido")?;
                if v <= 0 || v > 16384 {
                    return Err("Tamaño inválido".into());
                }
                p[j] = ((f64::from(v) * scale).round() as i32).to_string();
            }
        }
        // Preserve JSON strings (including their original whitespace) in point labels.
        if verb == "point" {
            let rest = line.splitn(2, ' ').nth(1).unwrap_or("").trim_start();
            let rest = rest
                .splitn(2, char::is_whitespace)
                .nth(1)
                .unwrap_or("")
                .trim_start();
            let label = rest
                .splitn(2, char::is_whitespace)
                .nth(1)
                .unwrap_or("")
                .trim_start();
            return Ok(format!(
                "point {} {}{}",
                p[1],
                p[2],
                if label.is_empty() {
                    String::new()
                } else {
                    format!(" {label}")
                }
            ));
        }
        Ok(p.join(" "))
    }
}

#[test]
fn moved_scaled_secondary_monitor() {
    let m = FrameMap {
        left: -1920,
        top: 120,
        win_w: 1920,
        win_h: 1080,
        img_w: 1280,
        img_h: 720,
    };
    assert_eq!(m.to_screen(640, 360), (-960, 660));
    assert_eq!(
        m.command("drag 0 0 640 360").unwrap(),
        "drag -1920 120 -960 660"
    );
    assert_eq!(
        m.command("scroll 640 360 0 -3").unwrap(),
        "scroll -960 660 0 -3"
    );
    assert_eq!(
        m.command("click 640 360 right").unwrap(),
        "click -960 660 right"
    );
    assert_eq!(m.command("double 640 360").unwrap(), "double -960 660");
    assert_eq!(
        m.command("arrow 0 0 640 360").unwrap(),
        "arrow -1920 120 -960 660"
    );
    assert_eq!(
        m.command("circle 640 360 20").unwrap(),
        "circle -960 660 30"
    );
    assert_eq!(
        m.command("highlight 640 360 100 20").unwrap(),
        "highlight -960 660 150 30"
    );
    assert_eq!(
        m.command("point #1 \"texto\"").unwrap(),
        "point #1 \"texto\""
    );
    assert_eq!(
        m.command("type \"dos  palabras\"").unwrap(),
        "type \"dos  palabras\""
    );
    assert_eq!(
        m.command("point 640 360 \"dos  palabras\"").unwrap(),
        "point -960 660 \"dos  palabras\""
    );
    assert!(m.command("click 1280 0").is_err());
    let mut obs = serde_json::json!([{ "rect":{"x":-960,"y":660,"w":150,"h":30}}]);
    m.observation(&mut obs);
    assert_eq!(
        obs[0]["rect"],
        serde_json::json!({"x":640,"y":360,"w":100,"h":20})
    );
}
