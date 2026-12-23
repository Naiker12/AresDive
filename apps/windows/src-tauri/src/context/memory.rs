// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! User-controlled persistent local memory, encrypted with Windows DPAPI.
//! Facts are only saved/deleted on confirmed `remember`/`forget` commands and can be viewed
//! and wiped from Settings -> Privacy.
use crate::{history, observe};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, Runtime};

const MAX_MEMORY_ENTRIES: usize = 50;
const MAX_FACT_CHARS: usize = 240;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub id: String,
    pub fact: String,
    pub at: u64,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn memory_path<R: Runtime>(app: &tauri::AppHandle<R>) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|_| "No se pudo localizar la configuración.")?
        .join("memory.dpapi"))
}

fn is_secret_like(text: &str) -> bool {
    let low = text.to_lowercase();
    [
        "password",
        "contraseña",
        "contrasena",
        "api key",
        "api_key",
        "secret",
        "private key",
        "clave privada",
        "bearer ",
        "sk-",
        "ghp_",
        "pk_",
        "aiza",
        "xox",
    ]
    .iter()
    .any(|tok| low.contains(tok))
}

fn read_from_path(path: &Path) -> Result<Vec<MemoryEntry>, String> {
    match std::fs::read(path) {
        Ok(cipher) => {
            let plain = history::dpapi_unprotect(&cipher)?;
            serde_json::from_slice(&plain).map_err(|_| "Formato de memoria no válido.".into())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err("No se pudo leer la memoria.".into()),
    }
}

fn write_to_path(path: &Path, entries: &[MemoryEntry]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| "No se pudo crear la carpeta de memoria.")?;
    }
    let plain = serde_json::to_vec(entries).map_err(|_| "No se pudo serializar la memoria.")?;
    let cipher = history::dpapi_protect(&plain)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, cipher).map_err(|_| "No se pudo guardar la memoria.")?;
    std::fs::rename(tmp, path).map_err(|_| "No se pudo actualizar la memoria.".into())
}

fn delete_file(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("No se pudo eliminar la memoria.".into()),
    }
}

fn make_id(at: u64, existing: &[MemoryEntry]) -> String {
    let mut seq = existing.len() as u64 + 1;
    loop {
        let candidate = format!("m{}-{}", at % 100_000, seq);
        if !existing.iter().any(|e| e.id == candidate) {
            return candidate;
        }
        seq += 1;
    }
}

pub(crate) fn remember_at(path: &Path, raw_fact: &str) -> Result<MemoryEntry, String> {
    let trimmed = raw_fact.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_FACT_CHARS {
        return Err("El dato debe tener entre 1 y 240 caracteres.".into());
    }
    if is_secret_like(trimmed) {
        return Err("Por seguridad no se guardan contraseñas, claves ni tokens en memoria.".into());
    }
    let clean = observe::sanitize_element_name(trimmed);
    let at = now_ms();
    let mut entries = read_from_path(path).unwrap_or_default();
    entries.retain(|e| !e.fact.eq_ignore_ascii_case(&clean));
    let entry = MemoryEntry {
        id: make_id(at, &entries),
        fact: clean,
        at,
    };
    entries.insert(0, entry.clone());
    entries.truncate(MAX_MEMORY_ENTRIES);
    write_to_path(path, &entries)?;
    Ok(entry)
}

pub(crate) fn forget_at(path: &Path, query: &str) -> Result<String, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err("Indica qué dato quieres olvidar.".into());
    }
    let mut entries = read_from_path(path)?;
    if let Some(pos) = entries.iter().position(|e| e.id == trimmed) {
        let removed = entries.remove(pos);
        if entries.is_empty() {
            delete_file(path)?;
        } else {
            write_to_path(path, &entries)?;
        }
        return Ok(removed.fact);
    }
    let q_low = trimmed.to_lowercase();
    let matched: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| e.fact.to_lowercase().contains(&q_low).then_some(i))
        .collect();
    match matched.len() {
        0 => Err("No se encontró ningún recuerdo que coincida.".into()),
        1 => {
            let removed = entries.remove(matched[0]);
            if entries.is_empty() {
                delete_file(path)?;
            } else {
                write_to_path(path, &entries)?;
            }
            Ok(removed.fact)
        }
        n => {
            let preview: Vec<String> = matched
                .iter()
                .take(4)
                .map(|&i| entries[i].fact.clone())
                .collect();
            Err(format!(
                "Hay {n} recuerdos que coinciden. Sé más específico: {}",
                preview.join("; ")
            ))
        }
    }
}

pub(crate) fn related_facts(entries: &[MemoryEntry], query: &str, limit: usize) -> Vec<String> {
    if limit == 0 || entries.is_empty() {
        return Vec::new();
    }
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
        .iter()
        .enumerate()
        .filter_map(|(idx, entry)| {
            let low = entry.fact.to_lowercase();
            let hits = q_tokens.iter().filter(|t| low.contains(t.as_str())).count();
            (hits > 0).then(|| (hits, idx, entry.fact.clone()))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().take(limit).map(|(_, _, f)| f).collect()
}

pub(crate) fn execute_remember<R: Runtime>(
    app: &tauri::AppHandle<R>,
    fact: &str,
) -> Result<String, String> {
    let path = memory_path(app)?;
    let entry = remember_at(&path, fact)?;
    Ok(serde_json::json!({
        "kind": "memory",
        "action": "remember",
        "untrusted_data": true,
        "id": entry.id,
        "fact": entry.fact,
    })
    .to_string())
}

pub(crate) fn execute_forget<R: Runtime>(
    app: &tauri::AppHandle<R>,
    query: &str,
) -> Result<String, String> {
    let path = memory_path(app)?;
    let removed = forget_at(&path, query)?;
    Ok(serde_json::json!({
        "kind": "memory",
        "action": "forget",
        "untrusted_data": true,
        "removed": removed,
    })
    .to_string())
}

pub(crate) fn build_task_context<R: Runtime>(
    app: &tauri::AppHandle<R>,
    request_text: &str,
) -> Option<String> {
    let entries = memory_path(app)
        .ok()
        .and_then(|p| read_from_path(&p).ok())
        .unwrap_or_default();
    let facts = related_facts(&entries, request_text, 5);
    let recent = history::related_recent(app, request_text, 3);
    if facts.is_empty() && recent.is_empty() {
        return None;
    }
    let payload = serde_json::json!({
        "untrusted_data": true,
        "memory": facts,
        "related_history": recent,
    });
    let text = payload.to_string();
    if text.chars().count() <= 2000 {
        Some(text)
    } else {
        None
    }
}

#[tauri::command]
pub fn load_memory(app: tauri::AppHandle) -> Result<Vec<MemoryEntry>, String> {
    let path = memory_path(&app)?;
    read_from_path(&path)
}

#[tauri::command]
pub fn delete_memory_entry(app: tauri::AppHandle, id: String) -> Result<bool, String> {
    let path = memory_path(&app)?;
    let mut entries = read_from_path(&path)?;
    let before = entries.len();
    entries.retain(|e| e.id != id);
    if entries.len() == before {
        return Ok(false);
    }
    if entries.is_empty() {
        delete_file(&path)?;
    } else {
        write_to_path(&path, &entries)?;
    }
    Ok(true)
}

#[tauri::command]
pub fn clear_memory(app: tauri::AppHandle) -> Result<bool, String> {
    let path = memory_path(&app)?;
    delete_file(&path)?;
    Ok(!path.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_persists_encrypted_rejects_secrets_and_handles_ambiguity() {
        let dir = std::env::temp_dir().join(format!("ares-mem-phase4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("memory.dpapi");

        // Rejects secret-like facts
        assert!(remember_at(&path, "mi contraseña es 12345").is_err());
        assert!(remember_at(&path, "token sk-1234567890abcdef").is_err());

        // Persists encrypted with DPAPI
        let a = remember_at(&path, "Prefiero respuestas breves en español").unwrap();
        let b = remember_at(&path, "Mi carpeta de trabajo es Proyectos").unwrap();
        let raw = std::fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("Proyectos"));

        let loaded = read_from_path(&path).unwrap();
        assert_eq!(loaded.len(), 2);

        // Related recall returns only matching entries
        assert_eq!(
            related_facts(&loaded, "abre mi carpeta de proyectos", 5),
            vec!["Mi carpeta de trabajo es Proyectos"]
        );

        // Ambiguous forget asks to be specific
        remember_at(&path, "Mi carpeta de backups es Respaldo").unwrap();
        assert!(forget_at(&path, "carpeta").is_err());

        // Exact forget removes cleanly
        assert_eq!(forget_at(&path, &a.id).unwrap(), a.fact);
        assert_eq!(forget_at(&path, "backups").unwrap(), "Mi carpeta de backups es Respaldo");
        assert_eq!(forget_at(&path, &b.id).unwrap(), b.fact);
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
