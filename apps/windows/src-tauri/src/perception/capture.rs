// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! On-demand local window preview. Never sends image data to the brain.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
        ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    },
    Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS},
    UI::WindowsAndMessaging::{GetWindowDisplayAffinity, GetWindowRect, GetWindowThreadProcessId},
};

#[derive(Clone, Deserialize, Serialize)]
pub struct Preview {
    pub width: u32,
    pub height: u32,
    pub process_id: u32,
    pub data_url: String,
}

#[cfg(test)]
pub(crate) fn capture_window(hwnd: HWND) -> Result<Preview, String> {
    capture_protected(hwnd, false, false)
}
pub(crate) fn capture_protected(hwnd: HWND, faces: bool, text: bool) -> Result<Preview, String> {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == std::process::id() {
        return Err("Selecciona otra ventana válida.".into());
    }
    let target = crate::executor::Target::bind(hwnd.0 as isize, pid).map_err(str::to_string)?;
    let mut affinity = 0;
    unsafe { GetWindowDisplayAffinity(hwnd, &mut affinity) }
        .map_err(|_| "No se pudo verificar la protección de captura de la ventana.")?;
    if affinity != 0 {
        return Err("La ventana tiene protección de captura.")?;
    }
    verify_observation(hwnd, pid)?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }
        .map_err(|_| "No se pudo determinar el tamaño de la ventana.")?;
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width <= 0 || height <= 0 || width > 4096 || height > 4096 {
        return Err("Tamaño de ventana no compatible.".into());
    }
    target.verify().map_err(str::to_string)?;
    let mut pixels = unsafe { capture_pixels(hwnd, width, height)? };
    if faces || text {
        crate::redact::apply(&mut pixels, width as u32, height as u32, faces, text)?;
    }
    target.verify().map_err(str::to_string)?;
    // Refuse to return a frame if the selected process or accessibility state changed.
    verify_observation(hwnd, pid)?;
    let mut current_pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut current_pid));
    }
    if current_pid != pid {
        return Err("La ventana cambió durante la captura.".into());
    }
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|_| "No se pudo preparar la imagen.")?;
        writer
            .write_image_data(&pixels)
            .map_err(|_| "No se pudo codificar la imagen.")?;
    }
    Ok(Preview {
        width: width as u32,
        height: height as u32,
        process_id: pid,
        data_url: format!("data:image/png;base64,{}", STANDARD.encode(png)),
    })
}

fn verify_observation(hwnd: HWND, pid: u32) -> Result<(), String> {
    let observation = crate::observe::inspect_window(hwnd)?;
    if observation.process_id != pid
        || observation.truncated
        || observation.elements.iter().any(|element| element.password)
    {
        return Err("Captura cancelada: hay un campo protegido o la inspección de seguridad está incompleta.".into());
    }
    Ok(())
}

unsafe fn capture_pixels(hwnd: HWND, width: i32, height: i32) -> Result<Vec<u8>, String> {
    unsafe {
        let dc = GetDC(None);
        if dc.0.is_null() {
            return Err("No se pudo iniciar la captura.".into());
        }
        let mem = CreateCompatibleDC(Some(dc));
        if mem.0.is_null() {
            ReleaseDC(None, dc);
            return Err("No se pudo iniciar la captura.".into());
        }
        let bitmap = CreateCompatibleBitmap(dc, width, height);
        if bitmap.0.is_null() {
            let _ = DeleteDC(mem);
            ReleaseDC(None, dc);
            return Err("No se pudo crear la imagen.".into());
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
        let mut bgra = vec![0u8; width as usize * height as usize * 4];
        let rows = if painted {
            GetDIBits(
                mem,
                bitmap,
                0,
                height as u32,
                Some(bgra.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(mem);
        ReleaseDC(None, dc);
        if rows != height {
            return Err("La ventana no permitió una captura.".into());
        }
        let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
        for pixel in bgra.chunks_exact(4) {
            rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
        if !rgb.chunks_exact(3).any(|pixel| pixel != &rgb[..3]) {
            return Err("La captura está vacía o protegida.".into());
        }
        Ok(rgb)
    }
}

/// Interactive Win32 region selector overlay (Esc cancels, mouse drag captures).
/// Uses WDA_EXCLUDEFROMCAPTURE so the overlay itself never appears in the screenshot.
pub fn capture_region_interactive(faces: bool, text: bool) -> Result<Option<Preview>, String> {
    use windows::core::w;
    use windows::Win32::{
        Foundation::{COLORREF, HINSTANCE, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::{
            BitBlt, CreatePen, CreateSolidBrush, FillRect, GetStockObject, InvalidateRect,
            Rectangle, HOLLOW_BRUSH, PS_SOLID, SRCCOPY,
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
            GetSystemMetrics, LoadCursorW, PostQuitMessage, RegisterClassW, SetCursor,
            SetLayeredWindowAttributes, SetWindowDisplayAffinity, ShowWindow, TranslateMessage,
            IDC_CROSS, LWA_ALPHA, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
            SM_YVIRTUALSCREEN, SW_SHOW, WDA_EXCLUDEFROMCAPTURE, WM_DESTROY, WM_KEYDOWN,
            WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WNDCLASSW, WS_EX_LAYERED,
            WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
        },
    };
    use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};

    #[derive(Default)]
    struct DragState {
        dragging: bool,
        start: POINT,
        end: POINT,
        done: bool,
        cancelled: bool,
    }
    static DRAG: std::sync::Mutex<DragState> = std::sync::Mutex::new(DragState {
        dragging: false,
        start: POINT { x: 0, y: 0 },
        end: POINT { x: 0, y: 0 },
        done: false,
        cancelled: false,
    });

    fn pt_from_lparam(lp: LPARAM) -> POINT {
        POINT {
            x: (lp.0 & 0xFFFF) as i16 as i32,
            y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32,
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_KEYDOWN => {
                if wparam.0 == 27 {
                    if let Ok(mut st) = DRAG.lock() {
                        st.cancelled = true;
                        st.done = true;
                    }
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let p = pt_from_lparam(lparam);
                if let Ok(mut st) = DRAG.lock() {
                    st.dragging = true;
                    st.start = p;
                    st.end = p;
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                if let Ok(mut st) = DRAG.lock() {
                    if st.dragging {
                        st.end = pt_from_lparam(lparam);
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                if let Ok(mut st) = DRAG.lock() {
                    if st.dragging {
                        st.dragging = false;
                        st.end = pt_from_lparam(lparam);
                        st.done = true;
                    }
                }
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let brush = CreateSolidBrush(COLORREF(0x00181210));
                let _ = FillRect(hdc, &ps.rcPaint, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
                if let Ok(st) = DRAG.lock() {
                    if st.dragging {
                        let x0 = st.start.x.min(st.end.x);
                        let y0 = st.start.y.min(st.end.y);
                        let x1 = st.start.x.max(st.end.x);
                        let y1 = st.start.y.max(st.end.y);
                        let pen = CreatePen(PS_SOLID, 2, COLORREF(0x004823ED));
                        let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
                        let hollow = GetStockObject(HOLLOW_BRUSH);
                        let old_brush = SelectObject(hdc, hollow);
                        let _ = Rectangle(hdc, x0, y0, x1, y1);
                        SelectObject(hdc, old_brush);
                        SelectObject(hdc, old_pen);
                        let _ = DeleteObject(HGDIOBJ(pen.0));
                    }
                }
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    if let Ok(mut st) = DRAG.lock() {
        *st = DragState::default();
    }
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    if vw <= 0 || vh <= 0 {
        return Err("No se pudo obtener el tamaño de pantalla.".into());
    }
    let selected = unsafe {
        let class_name = w!("AresDiveRegionSelector");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: HINSTANCE::default(),
            lpszClassName: class_name,
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            class_name,
            w!("AresDive · Seleccionar área"),
            WS_POPUP,
            vx,
            vy,
            vw,
            vh,
            None,
            None,
            None,
            None,
        )
        .map_err(|_| "No se pudo abrir el selector de área.")?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 110, LWA_ALPHA);
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetCursor(Some(LoadCursorW(None, IDC_CROSS).unwrap_or_default()));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DRAG.lock().ok().and_then(|st| {
            if st.cancelled || !st.done {
                return None;
            }
            let x0 = st.start.x.min(st.end.x);
            let y0 = st.start.y.min(st.end.y);
            let x1 = st.start.x.max(st.end.x);
            let y1 = st.start.y.max(st.end.y);
            let w = x1 - x0;
            let h = y1 - y0;
            (w >= 16 && h >= 16).then_some((vx + x0, vy + y0, w, h))
        })
    };
    let Some((rx, ry, rw, rh)) = selected else {
        return Ok(None);
    };
    let rw = rw.min(4096);
    let rh = rh.min(4096);
    let mut pixels = unsafe {
        let dc = GetDC(None);
        if dc.0.is_null() {
            return Err("No se pudo iniciar la captura.".into());
        }
        let mem = CreateCompatibleDC(Some(dc));
        if mem.0.is_null() {
            ReleaseDC(None, dc);
            return Err("No se pudo iniciar la captura.".into());
        }
        let bitmap = CreateCompatibleBitmap(dc, rw, rh);
        if bitmap.0.is_null() {
            let _ = DeleteDC(mem);
            ReleaseDC(None, dc);
            return Err("No se pudo crear la imagen.".into());
        }
        let old = SelectObject(mem, HGDIOBJ(bitmap.0));
        let ok = BitBlt(mem, 0, 0, rw, rh, Some(dc), rx, ry, SRCCOPY).is_ok();
        SelectObject(mem, old);
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: rw,
            biHeight: -rh,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bgra = vec![0u8; rw as usize * rh as usize * 4];
        let rows = if ok {
            GetDIBits(
                mem,
                bitmap,
                0,
                rh as u32,
                Some(bgra.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(mem);
        ReleaseDC(None, dc);
        if rows != rh {
            return Err("No se pudo capturar el área seleccionada.".into());
        }
        let mut rgb = Vec::with_capacity(rw as usize * rh as usize * 3);
        for pixel in bgra.chunks_exact(4) {
            rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
        rgb
    };
    if faces || text {
        crate::redact::apply(&mut pixels, rw as u32, rh as u32, faces, text)?;
    }
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, rw as u32, rh as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|_| "No se pudo preparar la imagen.")?;
        writer
            .write_image_data(&pixels)
            .map_err(|_| "No se pudo codificar la imagen.")?;
    }
    Ok(Some(Preview {
        width: rw as u32,
        height: rh as u32,
        process_id: 0,
        data_url: format!("data:image/png;base64,{}", STANDARD.encode(png)),
    }))
}

pub(crate) const THUMB_SIDE: usize = 16;

/// Compute a tiny 16x16 grayscale signature directly from RGB pixels for cheap frame-change detection.
pub(crate) fn thumbnail_signature(rgb: &[u8], width: u32, height: u32) -> [u8; THUMB_SIDE * THUMB_SIDE] {
    let mut sig = [0u8; THUMB_SIDE * THUMB_SIDE];
    if width == 0 || height == 0 || rgb.len() < (width as usize * height as usize * 3) {
        return sig;
    }
    let w = width as usize;
    let h = height as usize;
    for ty in 0..THUMB_SIDE {
        let sy = (ty * h) / THUMB_SIDE;
        for tx in 0..THUMB_SIDE {
            let sx = (tx * w) / THUMB_SIDE;
            let idx = (sy * w + sx) * 3;
            let r = rgb[idx] as u32;
            let g = rgb[idx + 1] as u32;
            let b = rgb[idx + 2] as u32;
            sig[ty * THUMB_SIDE + tx] = ((r * 3 + g * 6 + b) / 10) as u8;
        }
    }
    sig
}

/// Returns true when the mean absolute luminance difference exceeds `threshold`.
pub(crate) fn frames_differ(
    prev: &[u8; THUMB_SIDE * THUMB_SIDE],
    next: &[u8; THUMB_SIDE * THUMB_SIDE],
    threshold: u8,
) -> bool {
    let total: u32 = prev
        .iter()
        .zip(next.iter())
        .map(|(a, b)| u32::from(a.abs_diff(*b)))
        .sum();
    let mean = total / (prev.len() as u32);
    mean > u32::from(threshold)
}

/// Fast box-sampled RGB downscaler preserving aspect ratio when exceeding `max_side`.
pub(crate) fn downscale_rgb(rgb: &[u8], width: u32, height: u32, max_side: u32) -> (Vec<u8>, u32, u32) {
    let max_dim = width.max(height);
    if max_side == 0 || max_dim <= max_side || width == 0 || height == 0 {
        return (rgb.to_vec(), width, height);
    }
    let scale = f64::from(max_side) / f64::from(max_dim);
    let nw = ((f64::from(width) * scale).round() as u32).max(1);
    let nh = ((f64::from(height) * scale).round() as u32).max(1);
    let mut out = Vec::with_capacity(nw as usize * nh as usize * 3);
    for y in 0..nh {
        let sy = ((y as u64 * height as u64) / nh as u64) as usize;
        for x in 0..nw {
            let sx = ((x as u64 * width as u64) / nw as u64) as usize;
            let idx = (sy * width as usize + sx) * 3;
            out.extend_from_slice(&rgb[idx..idx + 3]);
        }
    }
    (out, nw, nh)
}

fn encode_model_image(rgb: &[u8], width: u32, height: u32) -> Result<String, String> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().map_err(|_| "No se pudo preparar la imagen.")?
        .write_image_data(rgb).map_err(|_| "No se pudo codificar la imagen.")?;
    // Flat UI/text often compresses much better losslessly. Avoid JPEG work for small PNGs.
    if png.len() <= 65_536 {
        return Ok(format!("data:image/png;base64,{}", STANDARD.encode(png)));
    }
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 80)
        .encode(rgb, width as u16, height as u16, jpeg_encoder::ColorType::Rgb)
        .map_err(|_| "No se pudo codificar la imagen JPEG.")?;
    let (mime, data) = if jpeg.len() < png.len() { ("jpeg", jpeg) } else { ("png", png) };
    Ok(format!("data:image/{mime};base64,{}", STANDARD.encode(data)))
}

/// Capture, redact, and downscale a protected window, choosing a compact PNG or JPEG.
pub(crate) fn capture_for_model(hwnd: HWND, faces: bool, text: bool, max_side: u32) -> Result<(Preview, [u8; THUMB_SIDE * THUMB_SIDE], crate::frame_map::FrameMap), String> {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == std::process::id() {
        return Err("Selecciona otra ventana válida.".into());
    }
    let target = crate::executor::Target::bind(hwnd.0 as isize, pid).map_err(str::to_string)?;
    let mut affinity = 0;
    unsafe { GetWindowDisplayAffinity(hwnd, &mut affinity) }
        .map_err(|_| "No se pudo verificar la protección de captura de la ventana.")?;
    if affinity != 0 {
        return Err("La ventana tiene protección de captura.".into());
    }
    verify_observation(hwnd, pid)?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }
        .map_err(|_| "No se pudo determinar el tamaño de la ventana.")?;
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width <= 0 || height <= 0 || width > 4096 || height > 4096 {
        return Err("Tamaño de ventana no compatible.".into());
    }
    target.verify().map_err(str::to_string)?;
    let mut pixels = unsafe { capture_pixels(hwnd, width, height)? };
    if faces || text {
        crate::redact::apply(&mut pixels, width as u32, height as u32, faces, text)?;
    }
    target.verify().map_err(str::to_string)?;
    verify_observation(hwnd, pid)?;
    let mut current_rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut current_rect) }
        .map_err(|_| "No se pudo verificar el área capturada.")?;
    if (current_rect.left, current_rect.top, current_rect.right, current_rect.bottom)
        != (rect.left, rect.top, rect.right, rect.bottom)
    {
        return Err("La ventana cambió durante la captura. Se descartó el fotograma.".into());
    }
    let (scaled, sw, sh) = downscale_rgb(&pixels, width as u32, height as u32, max_side);
    let sig = thumbnail_signature(&scaled, sw, sh);
    let data_url = encode_model_image(&scaled, sw, sh)?;
    Ok((
        Preview {
            width: sw,
            height: sh,
            process_id: pid,
            data_url,
        },
        sig,
        crate::frame_map::FrameMap { left:rect.left, top:rect.top, win_w:width, win_h:height, img_w:sw, img_h:sh },
    ))
}

#[cfg(test)]
mod diff_tests {
    use super::*;

    #[test]
    fn downscales_large_rgb_preserving_aspect_ratio() {
        let rgb = vec![120u8; 2000 * 1000 * 3];
        let (out, w, h) = downscale_rgb(&rgb, 2000, 1000, 1000);
        assert_eq!((w, h), (1000, 500));
        assert_eq!(out.len(), 1000 * 500 * 3);
        let (_, uw, uh) = downscale_rgb(&out, w, h, 1280);
        assert_eq!((uw, uh), (1000, 500));
    }

    #[test]
    fn static_frames_do_not_differ_and_changed_frames_do() {
        let a = vec![40u8; 64 * 64 * 3];
        let mut b = a.clone();
        let sa = thumbnail_signature(&a, 64, 64);
        let sb = thumbnail_signature(&b, 64, 64);
        assert!(!frames_differ(&sa, &sb, 2));

        for px in b.chunks_exact_mut(3) {
            px[0] = 200;
            px[1] = 200;
            px[2] = 200;
        }
        let sc = thumbnail_signature(&b, 64, 64);
        assert!(frames_differ(&sa, &sc, 2));
    }

    #[test]
    fn model_codec_uses_png_for_flat_ui_and_jpeg_for_detailed_frames() {
        assert!(encode_model_image(&vec![220; 256 * 256 * 3],256,256).unwrap().starts_with("data:image/png;base64,"));
        let mut state = 42u32;
        let noise: Vec<u8> = (0..256*256*3).map(|_| {
            state ^= state << 13; state ^= state >> 17; state ^= state << 5; state as u8
        }).collect();
        let data = encode_model_image(&noise,256,256).unwrap();
        assert!(data.starts_with("data:image/jpeg;base64,"));
        assert!(data.len() < 100_000);
    }

    #[test]
    #[ignore = "Explicit codec benchmark; synthetic image, no desktop capture or network"]
    fn benchmark_model_image_encoding() {
        use std::time::Instant;
        let (w, h) = (1280usize, 720usize);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let border = x % 160 < 2 || y % 60 < 2;
                let text = y % 60 >= 20 && y % 60 < 34 && x % 12 < 6 && x % 160 < 130;
                let color = if border { [145, 150, 160] } else if text { [30, 35, 45] }
                    else { [235 + (x / 160 % 3) as u8, 238, 244] };
                rgb.extend_from_slice(&color);
            }
        }
        let mut png_times = Vec::new();
        let mut jpeg_times = Vec::new();
        let (mut png_bytes, mut jpeg_bytes) = (0, 0);
        for _ in 0..12 {
            let now = Instant::now();
            let mut png = Vec::new();
            let mut encoder = png::Encoder::new(&mut png, w as u32, h as u32);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(&rgb).unwrap();
            png_times.push(now.elapsed().as_secs_f64() * 1000.0);
            png_bytes = png.len();
            let now = Instant::now();
            let mut jpeg = Vec::new();
            jpeg_encoder::Encoder::new(&mut jpeg, 80)
                .encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).unwrap();
            jpeg_times.push(now.elapsed().as_secs_f64() * 1000.0);
            jpeg_bytes = jpeg.len();
            assert!(jpeg.starts_with(&[0xff, 0xd8]));
        }
        png_times.sort_by(f64::total_cmp);
        jpeg_times.sort_by(f64::total_cmp);
        println!("IMAGE_BENCH {}", serde_json::json!({
            "fixture":"synthetic UI, 1280x720", "iterations":12, "quality":80,
            "profile":if cfg!(debug_assertions) {"debug"} else {"release"},
            "png":{"bytes":png_bytes,"p50_ms":png_times[6],"p95_ms":png_times[11]},
            "jpeg":{"bytes":jpeg_bytes,"p50_ms":jpeg_times[6],"p95_ms":jpeg_times[11]}
        }));
    }
}
