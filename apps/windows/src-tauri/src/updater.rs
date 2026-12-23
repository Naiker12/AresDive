// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Automatic GitHub Releases updater using Windows System32 `curl.exe` (Schannel TLS)
//! and mandatory SHA-256 verification before launching the NSIS installer.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use subtle::ConstantTimeEq;
use tauri::Emitter;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DEFAULT_RELEASES_API: &str = "https://api.github.com/repos/Naiker12/AresDive/releases/latest";
const ALLOWED_DOWNLOAD_PREFIX: &str =
    "https://github.com/Naiker12/AresDive/releases/download/";

fn curl_path() -> PathBuf {
    let sys = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    sys.join("System32").join("curl.exe")
}

fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub(crate) fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

pub(crate) fn valid_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.ends_with("-setup.exe")
        && !name
            .chars()
            .any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
}

pub(crate) fn valid_download_url(url: &str, allowed_prefix: &str) -> bool {
    let Ok(parsed) = tauri::Url::parse(url) else {
        return false;
    };
    parsed.scheme() == "https"
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.as_str().starts_with(allowed_prefix)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ReleaseAsset {
    pub latest: String,
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub notes: String,
}

pub(crate) fn select_windows_installer(release: &Value, allowed_prefix: &str) -> Option<ReleaseAsset> {
    let latest = release["tag_name"]
        .as_str()
        .or_else(|| release["version"].as_str())?
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let notes = release["body"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(600)
        .collect::<String>();
    let assets = release["assets"].as_array()?;
    for asset in assets {
        let name = asset["name"].as_str().unwrap_or("");
        let url = asset["browser_download_url"].as_str().unwrap_or("");
        let digest = asset["digest"].as_str().unwrap_or("");
        let size = asset["size"].as_u64().unwrap_or(0);
        let Some(sha256) = digest.strip_prefix("sha256:") else {
            continue;
        };
        if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        if valid_asset_name(name) && valid_download_url(url, allowed_prefix) && size > 0 {
            return Some(ReleaseAsset {
                latest,
                name: name.to_string(),
                url: url.to_string(),
                size,
                sha256: sha256.to_ascii_lowercase(),
                notes,
            });
        }
    }
    None
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn file_sha256(path: &std::path::Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|_| "No se pudo abrir el instalador descargado.")?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|_| "Error leyendo el instalador descargado.")?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex_encode(&hasher.finalize()))
}

#[tauri::command]
pub async fn check_updates(app: tauri::AppHandle) -> Result<Value, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let endpoint = std::env::var("ARESDIVE_UPDATE_URL")
        .unwrap_or_else(|_| DEFAULT_RELEASES_API.to_string());
    let parsed =
        tauri::Url::parse(endpoint.trim()).map_err(|_| "URL de actualización no válida.")?;
    if parsed.scheme() != "https" {
        return Err("El servidor de actualizaciones debe usar HTTPS.".into());
    }
    let output = tauri::async_runtime::spawn_blocking(move || {
        Command::new(curl_path())
            .args([
                "-fsSL",
                "--max-time",
                "8",
                "-H",
                "Accept: application/vnd.github+json",
                "-A",
                &format!("AresDive/{current}"),
                parsed.as_str(),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
    })
    .await
    .map_err(|_| "No se pudo comprobar actualizaciones.")?
    .map_err(|_| "No se pudo consultar GitHub Releases.")?;

    if !output.status.success() {
        return Err("No se pudo conectar con el servidor de actualizaciones.".into());
    }
    let release: Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "Respuesta de actualizaciones no válida.")?;
    let current_ver = env!("CARGO_PKG_VERSION");
    let latest_raw = release["tag_name"]
        .as_str()
        .or_else(|| release["version"].as_str())
        .map(|s| s.trim().trim_start_matches(['v', 'V']).to_string());

    if let Some(asset) = select_windows_installer(&release, ALLOWED_DOWNLOAD_PREFIX) {
        let available = is_newer_version(current_ver, &asset.latest);
        let payload = json!({
            "checked": true,
            "current": current_ver,
            "latest": asset.latest,
            "available": available,
            "up_to_date": !available,
            "url": asset.url,
            "name": asset.name,
            "size": asset.size,
            "sha256": asset.sha256,
            "notes": asset.notes,
            "message": if available {
                format!("Nueva versión disponible: v{} (actual: v{current_ver})", asset.latest)
            } else {
                format!("Actualizado a la última versión (v{current_ver})")
            }
        });
        if available {
            let _ = app.emit("update:available", &payload);
        }
        return Ok(payload);
    }

    let up_to_date = latest_raw
        .as_deref()
        .map(|l| !is_newer_version(current_ver, l));
    Ok(json!({
        "checked": true,
        "current": current_ver,
        "latest": latest_raw,
        "available": false,
        "up_to_date": up_to_date,
        "message": format!("Actualizado a la última versión (v{current_ver})")
    }))
}

#[tauri::command]
pub async fn install_update(
    app: tauri::AppHandle,
    url: String,
    name: String,
    sha256: String,
    size: u64,
) -> Result<(), String> {
    if !valid_asset_name(&name) || !valid_download_url(&url, ALLOWED_DOWNLOAD_PREFIX) {
        return Err("Origen o nombre del instalador no válido.".into());
    }
    let expected = sha256.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Falta la huella SHA-256 válida para verificar la actualización.".into());
    }

    let dir = std::env::temp_dir().join("AresDiveUpdates");
    fs::create_dir_all(&dir).map_err(|_| "No se pudo crear la carpeta temporal.")?;
    let dest = dir.join(&name);
    let tmp = dir.join(format!("{name}.part"));
    let _ = fs::remove_file(&tmp);

    let done = Arc::new(AtomicBool::new(false));
    let done_bg = Arc::clone(&done);
    let tmp_bg = tmp.clone();
    let app_bg = app.clone();
    let progress_thread = std::thread::spawn(move || {
        while !done_bg.load(Ordering::Relaxed) {
            let downloaded = fs::metadata(&tmp_bg).map(|m| m.len()).unwrap_or(0);
            let percent = if size > 0 {
                ((downloaded as f64 / size as f64) * 100.0).clamp(0.0, 99.0).round() as u8
            } else {
                0
            };
            let _ = app_bg.emit(
                "update:progress",
                json!({
                    "stage": "downloading",
                    "downloaded": downloaded,
                    "total": size,
                    "percent": percent,
                    "message": format!("Descargando actualización… {percent}%")
                }),
            );
            std::thread::sleep(Duration::from_millis(120));
        }
    });

    let dl_url = url.clone();
    let tmp_dl = tmp.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        Command::new(curl_path())
            .args([
                "-fsSL",
                "--max-time",
                "300",
                "-o",
                tmp_dl.to_string_lossy().as_ref(),
                &dl_url,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
    })
    .await
    .map_err(|_| "Error en la descarga.")?;

    done.store(true, Ordering::Relaxed);
    let _ = progress_thread.join();

    if !status.map(|s| s.success()).unwrap_or(false) {
        let _ = fs::remove_file(&tmp);
        return Err("No se pudo descargar la actualización. Comprueba tu conexión.".into());
    }

    let _ = app.emit(
        "update:progress",
        json!({
            "stage": "verifying",
            "downloaded": size,
            "total": size,
            "percent": 100,
            "message": "Verificando integridad SHA-256…"
        }),
    );

    let actual = file_sha256(&tmp)?;
    if actual.as_bytes().ct_eq(expected.as_bytes()).unwrap_u8() != 1 {
        let _ = fs::remove_file(&tmp);
        return Err("La huella SHA-256 no coincide. Actualización cancelada por seguridad.".into());
    }

    let _ = fs::remove_file(&dest);
    fs::rename(&tmp, &dest).map_err(|_| "No se pudo preparar el instalador.")?;

    let _ = app.emit(
        "update:progress",
        json!({
            "stage": "installing",
            "downloaded": size,
            "total": size,
            "percent": 100,
            "message": "Instalando actualización y cerrando AresDive…"
        }),
    );

    // Launch the verified NSIS installer silently so user data and settings are preserved.
    Command::new(&dest)
        .arg("/S")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "No se pudo iniciar el instalador de actualización.")?;

    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_multi_digit_versions() {
        assert!(is_newer_version("0.1.1", "0.1.2"));
        assert!(is_newer_version("0.1.2", "0.1.10"));
        assert!(is_newer_version("v0.1.2", "v1.0.0"));
        assert!(!is_newer_version("0.1.2", "0.1.2"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
        assert!(!is_newer_version("bad", "0.1.2"));
    }

    #[test]
    fn selects_only_verified_github_nsis_installer() {
        let good_sha = "a".repeat(64);
        let release = json!({
            "tag_name": "v0.1.2",
            "body": "Mejoras y correcciones",
            "assets": [
                {
                    "name": "AresDive_0.1.2_x64_en-US.msi",
                    "browser_download_url": "https://github.com/Naiker12/AresDive/releases/download/v0.1.2/AresDive_0.1.2_x64_en-US.msi",
                    "size": 100,
                    "digest": format!("sha256:{good_sha}")
                },
                {
                    "name": "AresDive_0.1.2_x64-setup.exe",
                    "browser_download_url": "https://github.com/Naiker12/AresDive/releases/download/v0.1.2/AresDive_0.1.2_x64-setup.exe",
                    "size": 200,
                    "digest": format!("sha256:{good_sha}")
                }
            ]
        });
        let picked = select_windows_installer(&release, ALLOWED_DOWNLOAD_PREFIX).unwrap();
        assert_eq!(picked.latest, "0.1.2");
        assert_eq!(picked.name, "AresDive_0.1.2_x64-setup.exe");
        assert_eq!(picked.sha256, good_sha);

        let evil = json!({
            "tag_name": "v9.9.9",
            "assets": [{
                "name": "AresDive_9.9.9_x64-setup.exe",
                "browser_download_url": "https://evil.example/AresDive_9.9.9_x64-setup.exe",
                "size": 200,
                "digest": format!("sha256:{good_sha}")
            }]
        });
        assert!(select_windows_installer(&evil, ALLOWED_DOWNLOAD_PREFIX).is_none());
    }
}
