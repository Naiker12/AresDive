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

#[derive(Deserialize, Serialize)]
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
