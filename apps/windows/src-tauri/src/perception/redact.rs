// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::{FaceAnalysis::FaceDetector, Ocr::OcrEngine},
    Storage::Streams::DataWriter,
};
fn mask(rgb: &mut [u8], w: u32, h: u32, x: u32, y: u32, width: u32, height: u32) {
    let x0 = x.saturating_sub(4).min(w);
    let y0 = y.saturating_sub(4).min(h);
    let x1 = x.saturating_add(width).saturating_add(4).min(w);
    let y1 = y.saturating_add(height).saturating_add(4).min(h);
    for row in y0..y1 {
        for col in x0..x1 {
            let i = ((row * w + col) * 3) as usize;
            rgb[i..i + 3].fill(24);
        }
    }
}
pub fn apply(rgb: &mut [u8], w: u32, h: u32, faces: bool, text: bool) -> Result<(), String> {
    let mut bgra = Vec::with_capacity(rgb.len() / 3 * 4);
    for p in rgb.chunks_exact(3) {
        bgra.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    let writer = DataWriter::new().map_err(|_| "Análisis visual no disponible")?;
    writer
        .WriteBytes(&bgra)
        .map_err(|_| "No se pudo preparar el análisis visual")?;
    let buffer = writer
        .DetachBuffer()
        .map_err(|_| "No se pudo preparar la imagen")?;
    let bitmap =
        SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, w as i32, h as i32)
            .map_err(|_| "Formato de imagen no compatible")?;
    if faces {
        let detector = FaceDetector::CreateAsync()
            .and_then(|op| tauri::async_runtime::block_on(async { op.await }))
            .map_err(|_| "Detector de rostros de Windows no disponible")?;
        let gray = SoftwareBitmap::Convert(&bitmap, BitmapPixelFormat::Gray8)
            .map_err(|_| "Formato para rostros no disponible")?;
        let results = detector
            .DetectFacesAsync(&gray)
            .and_then(|op| tauri::async_runtime::block_on(async { op.await }))
            .map_err(|_| "No se pudieron analizar los rostros")?;
        for i in 0..results.Size().map_err(|_| "Resultado visual inválido")? {
            let b = results
                .GetAt(i)
                .and_then(|f| f.FaceBox())
                .map_err(|_| "Resultado visual inválido")?;
            mask(rgb, w, h, b.X, b.Y, b.Width, b.Height);
        }
    }
    if text {
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()
            .map_err(|_| "Instala un idioma de OCR en Windows para proteger el texto")?;
        let result = engine
            .RecognizeAsync(&bitmap)
            .and_then(|op| tauri::async_runtime::block_on(async { op.await }))
            .map_err(|_| "No se pudo analizar el texto de la imagen")?;
        let lines = result.Lines().map_err(|_| "Resultado OCR inválido")?;
        for i in 0..lines.Size().map_err(|_| "Resultado OCR inválido")? {
            let words = lines
                .GetAt(i)
                .and_then(|l| l.Words())
                .map_err(|_| "Resultado OCR inválido")?;
            for j in 0..words.Size().map_err(|_| "Resultado OCR inválido")? {
                let b = words
                    .GetAt(j)
                    .and_then(|v| v.BoundingRect())
                    .map_err(|_| "Resultado OCR inválido")?;
                mask(
                    rgb,
                    w,
                    h,
                    b.X.max(0.) as u32,
                    b.Y.max(0.) as u32,
                    b.Width.ceil().max(0.) as u32,
                    b.Height.ceil().max(0.) as u32,
                );
            }
        }
    }
    Ok(())
}
#[test]
fn desktop_mask_bounds() {
    let mut image = vec![255; 12 * 12 * 3];
    mask(&mut image, 12, 12, 4, 4, 1, 1);
    assert_eq!(image[0], 24);
    assert_eq!(*image.last().unwrap(), 255);
}

#[test]
fn desktop_windows_visual_services() {
    let mut image = vec![255; 320 * 180 * 3];
    let face = apply(&mut image, 320, 180, true, false);
    let text = apply(&mut image, 320, 180, false, true);
    println!("Rostros: {face:?}; OCR: {text:?}");
    assert!(face.is_ok() || face.as_ref().unwrap_err().contains("disponible"));
    assert!(
        text.is_ok()
            || text.as_ref().unwrap_err().contains("OCR")
            || text.as_ref().unwrap_err().contains("texto")
    );
}

#[test]
#[ignore = "Requiere una imagen BMP de prueba y OCR de Windows"]
fn desktop_ocr_real_text() {
    let data = std::fs::read("target/ocr-test.bmp").unwrap();
    let off = u32::from_le_bytes(data[10..14].try_into().unwrap()) as usize;
    let w = i32::from_le_bytes(data[18..22].try_into().unwrap()) as u32;
    let h = i32::from_le_bytes(data[22..26].try_into().unwrap()) as u32;
    let bits = u16::from_le_bytes(data[28..30].try_into().unwrap());
    let bpp = (bits / 8) as usize;
    assert!(bpp == 3 || bpp == 4);
    let stride = (w as usize * bpp + 3) & !3;
    let mut rgb = vec![0u8; (w * h * 3) as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let a = off + (h as usize - 1 - y) * stride + x * bpp;
            let b = (y * w as usize + x) * 3;
            rgb[b..b + 3].copy_from_slice(&[data[a + 2], data[a + 1], data[a]]);
        }
    }
    let original = rgb.clone();
    apply(&mut rgb, w, h, false, true).expect("OCR no disponible");
    let changed = rgb.iter().zip(&original).filter(|(a, b)| a != b).count();
    println!("Canales protegidos: {changed}");
    assert!(changed > 1000, "OCR no detectó el texto");
}
