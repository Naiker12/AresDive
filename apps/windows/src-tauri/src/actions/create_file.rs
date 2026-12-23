// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Confirmed, exclusive file creation; only files created in this task can be opened.
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

pub(crate) fn valid_name(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    !stem.is_empty()
        && name.len() <= 100
        && !stem.contains('.')
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        && matches!(ext, "html" | "md" | "txt" | "svg")
        && !matches!(
            stem.to_ascii_uppercase().as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        )
}

pub(crate) fn parse(line: &str) -> Result<(&str, String, Option<String>), String> {
    let (verb, rest) = line.split_once(' ').ok_or("Falta nombre de archivo.")?;
    if !matches!(verb, "create_file" | "open_file") {
        return Err("Acción de archivo inválida.".into());
    }
    let mut values = serde_json::Deserializer::from_str(rest).into_iter::<String>();
    let name = values
        .next()
        .ok_or("Falta nombre.")?
        .map_err(|_| "Nombre inválido.")?;
    if !valid_name(&name) {
        return Err("Nombre o extensión de archivo no permitido.".into());
    }
    let content = if verb == "create_file" {
        let content = values
            .next()
            .ok_or("Falta contenido.")?
            .map_err(|_| "Contenido inválido.")?;
        if content.is_empty() || content.len() > 100_000 {
            return Err("Contenido vacío o demasiado grande.".into());
        }
        Some(content)
    } else {
        None
    };
    if values.next().is_some() {
        return Err("Argumentos adicionales no permitidos.".into());
    }
    Ok((verb, name, content))
}

fn regular_dir(dir: &Path) -> Result<(), String> {
    use std::os::windows::fs::MetadataExt;
    fs::create_dir_all(dir).map_err(|_| "No se pudo crear Documentos/AresDive.")?;
    let meta = fs::symlink_metadata(dir).map_err(|_| "No se pudo verificar la carpeta.")?;
    if !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
        return Err("La carpeta de archivos es un enlace o punto de reanálisis.".into());
    }
    Ok(())
}

fn exclusive_write(path: &Path, content: &str) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| "El archivo ya existe o no puede crearse.")?;
    file.write_all(content.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|_| "No se pudo guardar el archivo completo.".into())
}

pub(crate) fn create(dir: &Path, name: &str, content: &str) -> Result<PathBuf, String> {
    if !valid_name(name) || content.is_empty() || content.len() > 100_000 {
        return Err("Archivo inválido.".into());
    }
    regular_dir(dir)?;
    let path = dir.join(name);
    exclusive_write(&path, content)?;
    Ok(path)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// HTML runs in a sandbox without scripts, forms, popups, downloads, or top navigation.
// SVG is an image resource: SVG scripts/events/foreignObject cannot run in that context.
fn preview(name: &str, content: &str) -> String {
    let body = if name.ends_with(".html") {
        format!(
            "<iframe sandbox referrerpolicy=\"no-referrer\" srcdoc=\"{}\"></iframe>",
            escape(content)
        )
    } else if name.ends_with(".svg") {
        format!(
            "<img alt=\"Diseño SVG\" src=\"data:image/svg+xml;base64,{}\">",
            STANDARD.encode(content)
        )
    } else {
        format!("<pre>{}</pre>", escape(content))
    };
    format!("<!doctype html><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:; frame-src about:; script-src 'none'; base-uri 'none'; form-action 'none'; object-src 'none'\"><title>{}</title><style>html,body,iframe{{margin:0;width:100%;height:100%;border:0}}pre{{white-space:pre-wrap;padding:20px}}img{{max-width:100%}}</style>{body}",escape(name))
}

pub(crate) fn open(path: &Path, expected: &str) -> Result<(), String> {
    use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
    use windows::{
        core::{w, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let meta = fs::symlink_metadata(path).map_err(|_| "El archivo ya no está disponible.")?;
    if !meta.is_file() || meta.file_attributes() & 0x400 != 0 || meta.len() > 100_000 {
        return Err("Archivo alterado o enlazado.".into());
    }
    let content = fs::read_to_string(path).map_err(|_| "No se pudo leer el archivo.")?;
    if content != expected {
        return Err("El archivo cambió desde su creación. Apertura cancelada.".into());
    }
    let dir = path.parent().ok_or("Falta carpeta.")?;
    regular_dir(dir)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "No se pudo reservar una vista protegida.")?
        .as_nanos();
    let preview_path = dir.join(format!(
        "preview-{stamp}-{}.html",
        crate::IDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    exclusive_write(
        &preview_path,
        &preview(
            path.file_name()
                .and_then(|n| n.to_str())
                .ok_or("Nombre inválido.")?,
            &content,
        ),
    )?;
    let wide: Vec<u16> = preview_path
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if result.0 as usize <= 32 {
        return Err("Windows no pudo abrir la vista protegida.".into());
    }
    Ok(())
}

#[test]
fn creation_is_exclusive_and_paths_are_rejected() {
    for name in [
        "../a.html",
        "C:\\a.txt",
        "a.exe",
        "CON.txt",
        "a.txt:stream",
        "a..html",
        "a/b.svg",
    ] {
        assert!(!valid_name(name));
    }
    let dir = std::env::temp_dir().join(format!("ares-file-{}", std::process::id()));
    let path = create(&dir, "landing.html", "<script>alert(1)</script>").unwrap();
    assert!(create(&dir, "landing.html", "overwrite").is_err());
    let safe = preview("landing.html", "<script>alert(1)</script>");
    assert!(safe.contains("<iframe sandbox"));
    assert!(!safe.contains("<script>"));
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}
