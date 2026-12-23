// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Per-(provider, endpoint) consent tracking and real session egress counters.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::Mutex;
use tauri::Manager;

const PROVIDERS_JSON: &str = include_str!("../../../../../packages/protocol/providers.json");

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ConsentEntry {
    pub provider: String,
    pub endpoint: String,
}

#[derive(Default)]
pub struct SessionEgress(Mutex<EgressCounters>);

#[derive(Default, Clone, Serialize)]
pub struct EgressCounters {
    pub tasks_sent: u64,
    pub audio_clips_sent: u64,
    pub controls_sent: u64,
    pub last_provider: String,
    pub last_is_local: bool,
}

impl SessionEgress {
    pub fn record_task(&self, provider: &str, is_local: bool, control_count: usize) {
        if let Ok(mut c) = self.0.lock() {
            c.tasks_sent += 1;
            c.controls_sent += control_count as u64;
            c.last_provider = provider.to_string();
            c.last_is_local = is_local;
        }
    }

    pub fn record_audio(&self, provider: &str, is_local: bool) {
        if let Ok(mut c) = self.0.lock() {
            c.audio_clips_sent += 1;
            c.last_provider = provider.to_string();
            c.last_is_local = is_local;
        }
    }

    pub fn snapshot(&self) -> EgressCounters {
        self.0.lock().map(|c| c.clone()).unwrap_or_default()
    }
}

pub fn normalize_endpoint(endpoint: &str) -> String {
    endpoint.trim().trim_end_matches('/').to_lowercase()
}

/// Determine whether a (provider, endpoint) pair stays on the local machine.
pub fn is_local_provider(provider: &str, endpoint: &str) -> bool {
    let ep = normalize_endpoint(endpoint);
    if !ep.is_empty() {
        if let Ok(url) = tauri::Url::parse(&ep) {
            return matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
        }
        return false;
    }
    if provider == crate::whisper::LOCAL {
        return true;
    }
    serde_json::from_str::<Value>(PROVIDERS_JSON)
        .ok()
        .and_then(|cat| cat.get(provider)?.get("local")?.as_bool())
        .unwrap_or(false)
}

fn consent_path<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<std::path::PathBuf, String> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|_| "No se pudo localizar la configuración.")?
        .join("consents.json"))
}

fn load_consents<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<BTreeSet<ConsentEntry>, String> {
    let path = consent_path(app)?;
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| "Archivo de consentimientos no válido.".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(_) => Err("No se pudo leer los consentimientos.".into()),
    }
}

fn save_consents<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    set: &BTreeSet<ConsentEntry>,
) -> Result<(), String> {
    let path = consent_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| "No se pudo crear la carpeta de configuración.")?;
    }
    let bytes = serde_json::to_vec_pretty(set).map_err(|_| "No se pudo serializar consentimientos.")?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|_| "No se pudo guardar consentimientos.")?;
    std::fs::rename(tmp, path).map_err(|_| "No se pudo actualizar consentimientos.".into())
}

pub fn has_consent_for<R: tauri::Runtime>(app: &tauri::AppHandle<R>, provider: &str, endpoint: &str) -> Result<bool, String> {
    if is_local_provider(provider, endpoint) {
        return Ok(true);
    }
    let entry = ConsentEntry {
        provider: provider.trim().to_string(),
        endpoint: normalize_endpoint(endpoint),
    };
    Ok(load_consents(app)?.contains(&entry))
}

pub fn ensure_consent<R: tauri::Runtime>(app: &tauri::AppHandle<R>, provider: &str, endpoint: &str) -> Result<(), String> {
    if has_consent_for(app, provider, endpoint)? {
        return Ok(());
    }
    Err(format!(
        "CONSENT_REQUIRED:{}|{}",
        provider.trim(),
        normalize_endpoint(endpoint)
    ))
}

#[tauri::command]
pub fn grant_provider_consent(
    app: tauri::AppHandle,
    provider: String,
    endpoint: String,
) -> Result<(), String> {
    let provider = provider.trim().to_string();
    if provider.is_empty() || provider.len() > 100 || endpoint.len() > 500 {
        return Err("Proveedor o endpoint no válido.".into());
    }
    let mut set = load_consents(&app)?;
    set.insert(ConsentEntry {
        provider,
        endpoint: normalize_endpoint(&endpoint),
    });
    save_consents(&app, &set)
}

#[tauri::command]
pub fn revoke_provider_consent(
    app: tauri::AppHandle,
    provider: String,
    endpoint: String,
) -> Result<(), String> {
    let mut set = load_consents(&app)?;
    let entry = ConsentEntry {
        provider: provider.trim().to_string(),
        endpoint: normalize_endpoint(&endpoint),
    };
    set.remove(&entry);
    save_consents(&app, &set)
}

#[tauri::command]
pub fn privacy_summary(app: tauri::AppHandle) -> Result<Value, String> {
    let prefs = crate::settings::load_preferences(app.clone())?;
    let active_is_local = if prefs.provider.is_empty() {
        true
    } else {
        is_local_provider(&prefs.provider, &prefs.endpoint)
    };
    let voice_is_local = if prefs.voice_provider.is_empty() {
        true
    } else {
        is_local_provider(&prefs.voice_provider, &prefs.voice_endpoint)
    };
    let consents: Vec<ConsentEntry> = load_consents(&app)?.into_iter().collect();
    let counters = app.state::<SessionEgress>().snapshot();
    let mut categories = Vec::<&str>::new();
    if !prefs.provider.is_empty() {
        categories.push("Petición transcrita");
        if !matches!(prefs.execution_mode.as_str(), "dry-run" | "dictate") {
            categories.push("Nombres saneados y tipos de controles");
        }
    }
    if !prefs.voice_provider.is_empty() && !voice_is_local {
        categories.push("Audio de voz");
    }
    Ok(json!({
        "active_provider": prefs.provider,
        "active_endpoint": normalize_endpoint(&prefs.endpoint),
        "is_local": active_is_local,
        "voice_provider": prefs.voice_provider,
        "voice_is_local": voice_is_local,
        "categories": categories,
        "consents": consents,
        "counters": counters,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_local_vs_remote_providers() {
        assert!(is_local_provider("Ollama", ""));
        assert!(is_local_provider("LM Studio", ""));
        assert!(is_local_provider(crate::whisper::LOCAL, ""));
        assert!(is_local_provider("API compatible personalizada", "http://127.0.0.1:8080/v1"));
        assert!(is_local_provider("API compatible personalizada", "http://localhost:11434"));
        assert!(!is_local_provider("OpenAI", ""));
        assert!(!is_local_provider("Anthropic", ""));
        assert!(!is_local_provider("Ollama", "https://remote.example.com"));
        assert!(!is_local_provider("API compatible personalizada", "https://api.example.com/v1"));
    }

    #[test]
    fn consent_set_matches_normalized_endpoint() {
        let mut set = BTreeSet::new();
        let entry = ConsentEntry {
            provider: "OpenAI".into(),
            endpoint: normalize_endpoint("HTTPS://api.openai.com/v1/"),
        };
        set.insert(entry.clone());
        assert!(set.contains(&ConsentEntry {
            provider: "OpenAI".into(),
            endpoint: "https://api.openai.com/v1".into(),
        }));
        assert!(!set.contains(&ConsentEntry {
            provider: "OpenAI".into(),
            endpoint: "https://other.example.com/v1".into(),
        }));
    }
}
