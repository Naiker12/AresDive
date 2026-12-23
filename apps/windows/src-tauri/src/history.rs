// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Task history stored in the app config directory, encrypted with Windows DPAPI.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::Manager;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

const MAX_HISTORY_ENTRIES: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub text: String,
    pub at: u64,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(crate) fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(plain.len()).map_err(|_| "Historial demasiado grande.")?,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok.is_err() || output.pbData.is_null() {
        return Err("No se pudo cifrar el historial con DPAPI.".into());
    }
    let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let encrypted = slice.to_vec();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
    }
    Ok(encrypted)
}

pub(crate) fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(cipher.len()).map_err(|_| "Historial corrupto.")?,
        pbData: cipher.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok.is_err() || output.pbData.is_null() {
        return Err("No se pudo descifrar el historial.".into());
    }
    let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let plain = slice.to_vec();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
    }
    Ok(plain)
}

fn history_path<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|_| "No se pudo localizar la configuración.")?
        .join("history.dpapi"))
}

fn read_from_path(path: &Path) -> Result<Vec<HistoryEntry>, String> {
    match std::fs::read(path) {
        Ok(cipher) => {
            let plain = dpapi_unprotect(&cipher)?;
            serde_json::from_slice(&plain).map_err(|_| "Formato de historial no válido.".into())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err("No se pudo leer el historial.".into()),
    }
}

fn write_to_path(path: &Path, entries: &[HistoryEntry]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| "No se pudo crear la carpeta de historial.")?;
    }
    let plain = serde_json::to_vec(entries).map_err(|_| "No se pudo serializar el historial.")?;
    let cipher = dpapi_protect(&plain)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, cipher).map_err(|_| "No se pudo guardar el historial.")?;
    std::fs::rename(tmp, path).map_err(|_| "No se pudo actualizar el historial.".into())
}

fn delete_file(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("No se pudo eliminar el archivo de historial.".into()),
    }
}

fn prune(entries: Vec<HistoryEntry>, days: u16, now: u64) -> Vec<HistoryEntry> {
    let cutoff = if days == 0 {
        0
    } else {
        now.saturating_sub(u64::from(days) * 86_400_000)
    };
    entries
        .into_iter()
        .filter(|e| !e.text.trim().is_empty() && (days == 0 || e.at >= cutoff))
        .take(MAX_HISTORY_ENTRIES)
        .collect()
}

pub fn purge_for_preferences<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    enabled: bool,
    days: u16,
) -> Result<(), String> {
    let path = history_path(app)?;
    if !enabled {
        return delete_file(&path);
    }
    if !path.exists() {
        return Ok(());
    }
    let existing = read_from_path(&path)?;
    let kept = prune(existing.clone(), days, now_ms());
    if kept.is_empty() {
        delete_file(&path)
    } else if kept.len() != existing.len() {
        write_to_path(&path, &kept)
    } else {
        Ok(())
    }
}

pub fn append_entry<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    text: &str,
    enabled: bool,
    days: u16,
) -> Result<(), String> {
    let path = history_path(app)?;
    if !enabled {
        return delete_file(&path);
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let now = now_ms();
    let mut entries = prune(read_from_path(&path).unwrap_or_default(), days, now);
    entries.retain(|e| e.text != trimmed);
    entries.insert(
        0,
        HistoryEntry {
            text: trimmed.chars().take(4096).collect(),
            at: now,
        },
    );
    entries.truncate(MAX_HISTORY_ENTRIES);
    write_to_path(&path, &entries)
}

pub(crate) fn related_recent<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    query: &str,
    limit: usize,
) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let Ok(prefs) = crate::settings::load_preferences(app.clone()) else {
        return Vec::new();
    };
    if !prefs.history_enabled {
        return Vec::new();
    }
    let _ = purge_for_preferences(app, prefs.history_enabled, prefs.history_days);
    let Ok(path) = history_path(app) else {
        return Vec::new();
    };
    let Ok(entries) = read_from_path(&path) else {
        return Vec::new();
    };
    let q_tokens: Vec<String> = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 3)
        .map(str::to_string)
        .collect();
    if q_tokens.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(usize, usize, String)> = entries
        .into_iter()
        .enumerate()
        .filter_map(|(idx, entry)| {
            let low = entry.text.to_lowercase();
            let hits = q_tokens.iter().filter(|t| low.contains(t.as_str())).count();
            (hits > 0 && !low.eq_ignore_ascii_case(query.trim()))
                .then(|| (hits, idx, crate::observe::sanitize_element_name(&entry.text)))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().take(limit).map(|(_, _, text)| text).collect()
}

#[tauri::command]
pub fn load_history(app: tauri::AppHandle) -> Result<Vec<HistoryEntry>, String> {
    let prefs = crate::settings::load_preferences(app.clone())?;
    purge_for_preferences(&app, prefs.history_enabled, prefs.history_days)?;
    if !prefs.history_enabled {
        return Ok(Vec::new());
    }
    let path = history_path(&app)?;
    read_from_path(&path)
}

#[tauri::command]
pub fn clear_history(app: tauri::AppHandle) -> Result<bool, String> {
    let path = history_path(&app)?;
    delete_file(&path)?;
    Ok(!path.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip_hides_plaintext() {
        let secret = b"tarea sensible de prueba";
        let cipher = dpapi_protect(secret).expect("DPAPI protect");
        assert!(!cipher.windows(secret.len()).any(|w| w == secret));
        let plain = dpapi_unprotect(&cipher).expect("DPAPI unprotect");
        assert_eq!(plain, secret);
    }

    #[test]
    fn history_file_purge_and_delete() {
        let dir = std::env::temp_dir().join(format!("aresdive-hist-test-{}", now_ms()));
        let path = dir.join("history.dpapi");
        let now = now_ms();
        let entries = vec![
            HistoryEntry { text: "reciente".into(), at: now },
            HistoryEntry { text: "vieja".into(), at: now.saturating_sub(2 * 86_400_000) },
        ];
        write_to_path(&path, &entries).unwrap();
        let raw = std::fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("reciente"));
        let kept = prune(read_from_path(&path).unwrap(), 1, now);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].text, "reciente");
        delete_file(&path).unwrap();
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
