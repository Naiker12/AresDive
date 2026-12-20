use crate::brain_ipc::{connect_and_auth, BrainProcess};
use crate::privacy::{ensure_consent, is_local_provider, SessionEgress};
use crate::settings::Preferences;
use keyring::Entry;
use serde_json::{json, Value};
use std::time::Duration;
use tauri::Manager;
use tungstenite::Message;
use zeroize::Zeroize;

const PROVIDERS_JSON: &str = include_str!("../../../../packages/protocol/providers.json");

fn catalog() -> Result<Value, String> {
    serde_json::from_str(PROVIDERS_JSON).map_err(|_| "Catálogo de proveedores no disponible.".into())
}

#[tauri::command]
pub fn list_providers() -> Result<Value, String> {
    catalog()
}

fn validate(profile: &Preferences) -> Result<(), String> {
    if profile.provider.is_empty()
        || profile.provider.len() > 100
        || profile.endpoint.len() > 500
        || profile.model.len() > 200
        || profile.region.len() > 100
        || profile.project.len() > 200
        || profile.api_version.len() > 100
    {
        return Err("Perfil de proveedor no válido.".into());
    }
    if !profile.endpoint.is_empty() {
        let url = tauri::Url::parse(&profile.endpoint).map_err(|_| "URL de API no válida")?;
        let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
        if !matches!(url.scheme(), "https" | "http")
            || (url.scheme() == "http" && !local)
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(
                "Usa HTTPS (HTTP solo local), sin credenciales, parámetros ni fragmentos.".into(),
            );
        }
    }
    Ok(())
}

fn entry(profile: &Preferences) -> Result<Entry, String> {
    validate(profile)?;
    // Different endpoints must never silently reuse a saved API key.
    Entry::new(
        "AresDive.providers",
        &format!(
            "{}|{}",
            profile.provider,
            profile.endpoint.trim_end_matches('/')
        ),
    )
    .map_err(|_| "No se pudo abrir el Administrador de credenciales de Windows.".into())
}

fn read_key(profile: &Preferences) -> Result<Option<String>, String> {
    match entry(profile)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err("No se pudo leer la clave de Windows.".into()),
    }
}

#[tauri::command]
pub fn has_provider_key(profile: Preferences) -> Result<bool, String> {
    Ok(read_key(&profile)?.is_some())
}

#[tauri::command]
pub fn save_provider_key(profile: Preferences, key: String) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() || key.len() > 2400 {
        return Err("Introduce una credencial de hasta 2400 bytes.".into());
    }
    entry(&profile)?
        .set_password(key)
        .map_err(|_| "No se pudo guardar la clave en Windows.".into())
}

#[tauri::command]
pub fn delete_provider_key(profile: Preferences) -> Result<(), String> {
    match entry(&profile)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err("No se pudo borrar la clave de Windows.".into()),
    }
}

pub fn configuration(profile: &Preferences) -> Result<Value, String> {
    configuration_with_key(profile, None)
}

fn fallback_profile(profile: &Preferences) -> Option<Preferences> {
    if profile.fallback_mode != "auto" {
        return None;
    }
    let provider = profile.fallback_provider.trim();
    let model = profile.fallback_model.trim();
    if provider.is_empty() || model.is_empty() {
        return None;
    }
    if provider == profile.provider.trim()
        && profile.fallback_endpoint.trim_end_matches('/') == profile.endpoint.trim_end_matches('/')
    {
        return None;
    }
    let mut fb = profile.clone();
    fb.provider = provider.to_string();
    fb.model = model.to_string();
    fb.endpoint = profile.fallback_endpoint.clone();
    Some(fb)
}

/// Builds the primary `provider_config` and attaches an optional nested `fallback`
/// configuration only when `fallback_mode == "auto"` AND the fallback is either local
/// or already has its own explicit consent for `(provider, endpoint)`.
pub fn configuration_with_fallback(
    app: &tauri::AppHandle,
    profile: &Preferences,
) -> Result<Value, String> {
    let mut primary = configuration(profile)?;
    let instructions = profile.custom_instructions.trim();
    if !instructions.is_empty() {
        primary["custom_instructions"] = json!(instructions.chars().take(2000).collect::<String>());
    }
    if let Some(fb) = fallback_profile(profile) {
        let allowed = is_local_provider(&fb.provider, &fb.endpoint)
            || crate::privacy::has_consent_for(app, &fb.provider, &fb.endpoint).unwrap_or(false);
        if allowed {
            if let Ok(mut fb_cfg) = configuration(&fb) {
                if !instructions.is_empty() {
                    fb_cfg["custom_instructions"] = json!(instructions.chars().take(2000).collect::<String>());
                }
                primary["fallback"] = fb_cfg;
            }
        }
    }
    Ok(primary)
}

pub fn configuration_with_key(
    profile: &Preferences,
    override_key: Option<&str>,
) -> Result<Value, String> {
    validate(profile)?;
    if profile.provider.trim().is_empty() {
        return Err("NO_PROVIDER:No hay un proveedor de IA configurado. Elígelo en Configuración → Modelos.".into());
    }
    if profile.model.trim().is_empty() {
        return Err("NO_MODEL:Selecciona un modelo en Configuración → Modelos.".into());
    }
    let providers = catalog()?;
    let meta = providers
        .get(&profile.provider)
        .filter(|v| v.is_object())
        .ok_or("NO_PROVIDER:Selecciona un proveedor de IA compatible en Configuración → Modelos.")?;
    let key = match override_key {
        Some(raw) if !raw.trim().is_empty() => Some(raw.trim().to_string()),
        _ => read_key(profile)?,
    };
    let local_or_external_auth = meta["local"].as_bool().unwrap_or(false)
        || meta["external_auth"].as_bool().unwrap_or(false);
    if !local_or_external_auth && key.as_deref().unwrap_or_default().is_empty() {
        return Err(format!(
            "NO_API_KEY:No tienes una API key guardada para {}. Añádela en Configuración → Modelos.",
            profile.provider
        ));
    }
    Ok(
        json!({"type":"provider_config", "provider":profile.provider, "model":profile.model,
        "endpoint":profile.endpoint, "key":key.unwrap_or_default(),
        "region":profile.region, "project":profile.project, "api_version":profile.api_version}),
    )
}

#[tauri::command]
pub async fn test_provider_connection(
    app: tauri::AppHandle,
    profile: Preferences,
    key: Option<String>,
) -> Result<Value, String> {
    // Read the credential in native code (or accept an unsaved in-memory key for testing)
    // and send it only to the authenticated local brain.
    let mut configuration = configuration_with_key(&profile, key.as_deref())?;
    if configuration["key"].is_null() {
        configuration["key"] = json!("");
    }
    let (url, token) = app.state::<BrainProcess>().endpoint_and_token("provider-test")?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut socket = connect_and_auth(&url, &token, Duration::from_secs(40))?;
        socket.send(Message::Text(configuration.to_string().into())).map_err(|_| "No se pudo iniciar la prueba")?;
        let reply = socket.read().map_err(|_| "El brain no respondió. Revisa que esté actualizado y vuelve a probar.")?;
        let result: Value = serde_json::from_str(reply.to_text().map_err(|_| "Respuesta no válida")?).map_err(|_| "Respuesta no válida")?;
        let _ = socket.close(None);
        // Return only the small, documented result schema, never arbitrary payloads.
        if result["ok"] == true {
            Ok(json!({"ok":true,"latency_ms":result["latency_ms"].as_u64().unwrap_or(0)}))
        } else {
            Ok(json!({"ok":false,"message":result["message"].as_str().unwrap_or("La prueba falló.")}))
        }
    }).await.map_err(|_| "No se pudo completar la prueba.".to_string())?
}

fn voice_profile(profile: &Preferences) -> Preferences {
    let mut voice = profile.clone();
    voice.provider = profile.voice_provider.clone();
    voice.model = profile.voice_model.clone();
    voice.endpoint = profile.voice_endpoint.clone();
    voice
}

pub fn validate_voice_profile(profile: &Preferences) -> Result<(), String> {
    let voice = voice_profile(profile);
    if voice.provider.is_empty() {
        return Ok(());
    }
    if voice.provider == crate::whisper::LOCAL {
        return crate::whisper::validate(&voice.model);
    }
    validate(&voice)?;
    let providers = catalog()?;
    let supports_voice = providers
        .get(&voice.provider)
        .and_then(|meta| meta["supports_voice"].as_bool())
        .unwrap_or(false);
    if !supports_voice || voice.model.trim().is_empty() {
        return Err("Configura un proveedor de transcripción compatible y su modelo.".into());
    }
    if voice.provider == "API compatible personalizada" && voice.endpoint.is_empty() {
        return Err("La transcripción personalizada requiere una URL de API.".into());
    }
    Ok(())
}

fn voice_configuration(profile: &Preferences) -> Result<Value, String> {
    voice_configuration_with_key(profile, None)
}

fn voice_configuration_with_key(
    profile: &Preferences,
    override_key: Option<&str>,
) -> Result<Value, String> {
    let voice = voice_profile(profile);
    if voice.provider.trim().is_empty() {
        return Err(
            "NO_PROVIDER:No hay un motor de voz configurado. Elige un proveedor en Configuración → Voz y audio."
                .into(),
        );
    }
    if voice.model.trim().is_empty() {
        return Err(
            "NO_MODEL:Falta seleccionar un modelo de voz en Configuración → Voz y audio.".into(),
        );
    }
    validate_voice_profile(profile)?;
    let providers = catalog()?;
    let meta = providers
        .get(&voice.provider)
        .filter(|v| v.is_object())
        .ok_or("NO_PROVIDER:Elige un motor de voz compatible en Configuración → Voz y audio.")?;
    let key = match override_key {
        Some(raw) if !raw.trim().is_empty() => Some(raw.trim().to_string()),
        _ => read_key(&voice)?,
    };
    let local_or_external_auth = meta["local"].as_bool().unwrap_or(false)
        || meta["external_auth"].as_bool().unwrap_or(false);
    if !local_or_external_auth && key.as_deref().unwrap_or_default().is_empty() {
        return Err(format!(
            "NO_API_KEY:No tienes una API key guardada para {}. Añádela en Configuración → Voz y audio.",
            voice.provider
        ));
    }
    Ok(json!({
        "type": "provider_config",
        "provider": voice.provider,
        "model": voice.model,
        "endpoint": voice.endpoint,
        "key": key.unwrap_or_default(),
        "region": voice.region,
        "project": voice.project,
        "api_version": voice.api_version
    }))
}

#[tauri::command]
pub fn voice_ready(app: tauri::AppHandle) -> Result<(), String> {
    let p = crate::settings::load_preferences(app.clone())?;
    let result = if p.voice_provider == crate::whisper::LOCAL {
        crate::whisper::ready(&app, &p.voice_model)
    } else {
        voice_configuration(&p).map(|_| ())
    };
    if let Err(ref err) = result {
        if let Some(msg) = err
            .strip_prefix("NO_API_KEY:")
            .or_else(|| err.strip_prefix("NO_PROVIDER:"))
            .or_else(|| err.strip_prefix("NO_MODEL:"))
        {
            let text: String = msg.trim().chars().take(60).collect();
            let _ = crate::notice::push_notice(
                &app,
                crate::notice::Notice {
                    text,
                    action: Some("open-settings:voice".into()),
                    secondary_action: None,
                    kind: "warning".into(),
                    key: Some("voice-config".into()),
                    duration_ms: crate::notice::default_duration_ms("warning", true),
                },
            );
        }
    }
    result
}

static SESSION_RATE: std::sync::OnceLock<std::sync::Mutex<std::collections::VecDeque<std::time::Instant>>> =
    std::sync::OnceLock::new();

fn check_transcription_rate(
    history: &mut std::collections::VecDeque<std::time::Instant>,
    max_per_min: usize,
    now: std::time::Instant,
) -> Result<(), String> {
    let window = Duration::from_secs(60);
    while history.front().is_some_and(|t| now.saturating_duration_since(*t) >= window) {
        history.pop_front();
    }
    if history.len() >= max_per_min.max(1) {
        return Err("Límite de frases por minuto alcanzado en la sesión. Espera unos segundos.".into());
    }
    history.push_back(now);
    Ok(())
}

fn speech_exchange(
    app: &tauri::AppHandle,
    mut config: Value,
    audio: Option<Vec<u8>>,
    language: &str,
    auto_punctuation: bool,
) -> Result<Value, String> {
    config["language"] = json!(language);
    config["auto_punctuation"] = json!(auto_punctuation);
    let path = if audio.is_some() {
        "transcribe"
    } else {
        "speech-test"
    };
    let (url, token) = app.state::<BrainProcess>().endpoint_and_token(path)?;
    let mut socket = connect_and_auth(&url, &token, Duration::from_secs(40))?;
    socket
        .send(Message::Text(config.to_string().into()))
        .map_err(|_| "No se pudo enviar la configuración de voz")?;
    if let Some(mut audio) = audio {
        let send_res = socket.send(Message::Binary(audio.clone().into()));
        audio.zeroize();
        send_res.map_err(|_| "No se pudo enviar la grabación")?;
    }
    let reply = socket
        .read()
        .map_err(|_| "El brain no respondió a la solicitud de voz.")?;
    let value: Value = serde_json::from_str(reply.to_text().map_err(|_| "Respuesta no válida")?)
        .map_err(|_| "Respuesta no válida")?;
    let _ = socket.close(None);
    if value["ok"] != true {
        return Err(value["message"]
            .as_str()
            .unwrap_or("No se pudo transcribir.")
            .into());
    }
    Ok(
        json!({"ok":true,"text":value["text"].as_str().unwrap_or(""),"latency_ms":value["latency_ms"].as_u64().unwrap_or(0)}),
    )
}

#[tauri::command]
pub async fn synthesize_speech(
    app: tauri::AppHandle,
    text: String,
) -> Result<tauri::ipc::Response, String> {
    let cleaned = text.trim().to_string();
    if cleaned.is_empty() || cleaned.chars().count() > 4096 {
        return Err("El texto para TTS debe tener entre 1 y 4096 caracteres.".into());
    }
    let p = crate::settings::load_preferences(app.clone())?;
    if p.tts_provider.trim().is_empty() {
        return Err("NO_PROVIDER:Selecciona un proveedor TTS en Configuración → Voz y audio.".into());
    }
    if p.tts_model.trim().is_empty() {
        return Err("NO_MODEL:Selecciona un modelo TTS en Configuración → Voz y audio.".into());
    }
    let providers = catalog()?;
    let supports_tts = providers
        .get(&p.tts_provider)
        .and_then(|m| m["supports_tts"].as_bool())
        .unwrap_or(false);
    if !supports_tts {
        return Err("Selecciona OpenAI o ElevenLabs para TTS en la nube.".into());
    }
    let mut tts_profile = p.clone();
    tts_profile.provider = p.tts_provider.clone();
    tts_profile.model = p.tts_model.clone();
    tts_profile.endpoint = p.tts_endpoint.clone();
    validate(&tts_profile)?;
    ensure_consent(&app, &tts_profile.provider, &tts_profile.endpoint)?;
    let key = read_key(&tts_profile)?.unwrap_or_default();
    if key.is_empty() {
        return Err(format!(
            "NO_API_KEY:No tienes una API key guardada para {}. Añádela en Configuración → Voz y audio.",
            tts_profile.provider
        ));
    }
    let payload = json!({
        "type": "provider_config",
        "provider": tts_profile.provider,
        "model": tts_profile.model,
        "endpoint": tts_profile.endpoint,
        "key": key,
        "text": cleaned,
        "voice": p.tts_voice,
    });
    let (url, token) = app.state::<BrainProcess>().endpoint_and_token("tts")?;
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        let mut socket = connect_and_auth(&url, &token, Duration::from_secs(40))?;
        socket
            .send(Message::Text(payload.to_string().into()))
            .map_err(|_| "No se pudo enviar la solicitud TTS.")?;
        let reply = socket
            .read()
            .map_err(|_| "El brain no respondió a la solicitud TTS.")?;
        let _ = socket.close(None);
        match reply {
            Message::Binary(data) => Ok(data.to_vec()),
            Message::Text(msg) => {
                let err: Value =
                    serde_json::from_str(&msg).unwrap_or_else(|_| json!({}));
                Err(err["message"]
                    .as_str()
                    .unwrap_or("No se pudo generar el audio TTS.")
                    .to_string())
            }
            _ => Err("Respuesta TTS no válida.".into()),
        }
    })
    .await
    .map_err(|_| "No se pudo completar la síntesis de voz.".to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn header_string(request: &tauri::ipc::Request<'_>, name: &str) -> String {
    request
        .headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(percent_decode)
        .unwrap_or_default()
}

#[tauri::command]
pub async fn transcribe_audio(
    app: tauri::AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<String, String> {
    let mut audio = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes.clone(),
        tauri::ipc::InvokeBody::Json(_) => {
            return Err("El audio debe enviarse como carga binaria.".into());
        }
    };
    let voice_provider = header_string(&request, "x-aresdive-voice-provider");
    let voice_model = header_string(&request, "x-aresdive-voice-model");
    let voice_endpoint = header_string(&request, "x-aresdive-voice-endpoint");
    let is_session = header_string(&request, "x-aresdive-session") == "1";
    if audio.len() < 32 || audio.len() > 2 * 1024 * 1024 {
        audio.zeroize();
        return Err("La grabación está vacía o supera 2 MB.".into());
    }
    let p = crate::settings::load_preferences(app.clone())?;
    if is_session {
        let limiter = SESSION_RATE.get_or_init(|| std::sync::Mutex::new(std::collections::VecDeque::new()));
        if let Ok(mut guard) = limiter.lock() {
            if let Err(err) = check_transcription_rate(
                &mut guard,
                usize::from(p.session_max_phrases_per_min),
                std::time::Instant::now(),
            ) {
                audio.zeroize();
                return Err(err);
            }
        }
    }
    if p.voice_provider != voice_provider
        || p.voice_model != voice_model
        || p.voice_endpoint != voice_endpoint
    {
        audio.zeroize();
        return Err("El motor cambió durante la grabación. Vuelve a hablar.".into());
    }
    if let Err(err) = ensure_consent(&app, &p.voice_provider, &p.voice_endpoint) {
        audio.zeroize();
        return Err(err);
    }
    let voice_local = is_local_provider(&p.voice_provider, &p.voice_endpoint);
    let tx_started = std::time::Instant::now();
    if p.voice_provider == crate::whisper::LOCAL {
        let app_handle = app.clone();
        let res = tauri::async_runtime::spawn_blocking(move || {
            let result = crate::whisper::transcribe(
                &app_handle,
                &p.voice_model,
                &p.language,
                p.auto_punctuation,
                p.hw_acceleration,
                audio,
            );
            result
        })
        .await
        .map_err(|_| "Whisper se interrumpió".to_string())?;
        app.state::<SessionEgress>().record_audio(&p.voice_provider, true);
        if res.is_ok() {
            app.state::<crate::telemetry::TelemetryState>()
                .record_transcription_ms(&app, tx_started.elapsed().as_millis() as u64);
        }
        return res;
    }
    let config = voice_configuration(&p)?;
    let app_handle = app.clone();
    let provider_name = p.voice_provider.clone();
    let fallback_local = p.fallback_local;
    let language = p.language.clone();
    let auto_punctuation = p.auto_punctuation;
    let hw_acceleration = p.hw_acceleration;
    let backup_audio = fallback_local.then(|| audio.clone());
    let res = tauri::async_runtime::spawn_blocking(move || {
        let sent_audio = audio;
        let result = speech_exchange(&app_handle, config, Some(sent_audio), &language, auto_punctuation);
        let value = result?;
        let text = value["text"].as_str().ok_or("Transcripción no válida")?;
        if text.is_empty() || text.chars().count() > 4096 {
            return Err("No se reconoció una petición válida.".into());
        }
        Ok(text.to_string())
    })
    .await
    .map_err(|_| "No se pudo transcribir la grabación.".to_string())?;
    if res.is_ok() {
        if let Some(mut unused) = backup_audio {
            unused.zeroize();
        }
        app.state::<SessionEgress>().record_audio(&provider_name, voice_local);
        app.state::<crate::telemetry::TelemetryState>()
            .record_transcription_ms(&app, tx_started.elapsed().as_millis() as u64);
        return res;
    }
    if let Some(mut fallback_bytes) = backup_audio {
        let chosen = ["base", "tiny"]
            .into_iter()
            .find(|m| crate::whisper::ready(&app, m).is_ok());
        if let Some(model) = chosen {
            let app_fb = app.clone();
            let lang_fb = p.language.clone();
            let fb_res = tauri::async_runtime::spawn_blocking(move || {
                crate::whisper::transcribe(
                    &app_fb,
                    model,
                    &lang_fb,
                    auto_punctuation,
                    hw_acceleration,
                    fallback_bytes,
                )
            })
            .await
            .map_err(|_| "Whisper local se interrumpió".to_string())?;
            if fb_res.is_ok() {
                app.state::<SessionEgress>()
                    .record_audio("Whisper local (fallback)", true);
                app.state::<crate::telemetry::TelemetryState>()
                    .record_transcription_ms(&app, tx_started.elapsed().as_millis() as u64);
                return fb_res;
            }
        } else {
            fallback_bytes.zeroize();
        }
    }
    res
}

#[tauri::command]
pub async fn test_speech_connection(
    app: tauri::AppHandle,
    profile: Preferences,
    key: Option<String>,
) -> Result<Value, String> {
    // The credentials panel sends a profile already pointing at the speech provider.
    let mut saved = profile.clone();
    saved.voice_provider = profile.provider;
    saved.voice_model = profile.model;
    saved.voice_endpoint = profile.endpoint;
    let config = voice_configuration_with_key(&saved, key.as_deref())?;
    tauri::async_runtime::spawn_blocking(move || speech_exchange(&app, config, None, "es", true))
        .await
        .map_err(|_| "No se pudo completar la prueba de voz.".to_string())?
}

#[tauri::command]
pub fn open_provider_portal(provider: String) -> Result<(), String> {
    use windows::{
        core::{w, HSTRING, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    // Only open a bundled HTTPS destination, never the user's configurable API endpoint.
    let providers = catalog()?;
    let url = providers
        .get(&provider)
        .and_then(|meta| meta["portal_url"].as_str())
        .filter(|s| s.starts_with("https://"))
        .ok_or("Sin portal de credenciales")?;
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        return Err("No se pudo abrir el navegador".into());
    }
    Ok(())
}

// Use the system Python launcher (same prerequisite as Whisper). No model SDK
// initialization, inference request or model download is needed for discovery.
#[derive(serde::Serialize)]
pub struct CatalogResponse {
    pub models: Vec<String>,
    pub code: Option<String>,
    pub error: Option<String>,
}

fn catalog_worker(config: Value) -> CatalogResponse {
    use std::{
        io::{Read, Write},
        os::windows::process::CommandExt,
        path::PathBuf,
        process::{Command, Stdio},
        time::Instant,
    };
    let err = |code: &str, msg: &str| CatalogResponse {
        models: Vec::new(),
        code: Some(code.to_string()),
        error: Some(msg.to_string()),
    };
    let cloud = matches!(
        config["provider"].as_str(),
        Some("Amazon Bedrock" | "Google Vertex AI")
    );
    let launcher = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("Programs/Python/Launcher/py.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\py.exe"));
    let env_python = std::env::var_os("VIRTUAL_ENV")
        .map(PathBuf::from)
        .or_else(|| {
            cfg!(debug_assertions)
                .then(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../.venv"))
        })
        .map(|p| p.join("Scripts/python.exe"))
        .filter(|p| p.is_file());
    let mut cmd = if let Some(exe) = env_python.filter(|_| cloud || !launcher.is_file()) {
        Command::new(exe)
    } else {
        let mut c = Command::new(launcher);
        c.arg("-3");
        c
    };
    let Ok(mut child) = cmd
        .creation_flags(0x08000000)
        .env_remove("ARESDIVE_TOKEN")
        .env_remove("PYLAUNCHER_ALLOW_INSTALL")
        .env_remove("PYLAUNCHER_ALWAYS_INSTALL")
        .args(["-I", "-c", include_str!("model_catalog.py")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return err("unknown", "No se encontró Python 3 para consultar modelos.");
    };
    let sent = child
        .stdin
        .take()
        .is_some_and(|mut pipe| pipe.write_all(config.to_string().as_bytes()).is_ok());
    let Some(stdout) = child.stdout.take() else {
        return err("unknown", "Sin salida del catálogo.");
    };
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        stdout
            .take(8 * 1024 * 1024)
            .read_to_end(&mut buf)
            .map(|_| buf)
    });
    let start = Instant::now();
    loop {
        if !sent || start.elapsed() > Duration::from_secs(32) {
            let _ = child.kill();
            let _ = child.wait();
            return err("network", "La consulta de modelos agotó el plazo.");
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => return err("unknown", "Error en la consulta de modelos."),
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    let Ok(bytes) = reader.join().ok().and_then(Result::ok).ok_or(()) else {
        return err("unknown", "Catálogo no disponible.");
    };
    let Ok(reply) = serde_json::from_slice::<Value>(&bytes) else {
        return err("unknown", "Respuesta de catálogo no válida.");
    };
    if let Some(msg) = reply["error"].as_str() {
        let code = reply["code"].as_str().unwrap_or("unknown");
        return err(code, msg);
    }
    let Ok(mut models) = serde_json::from_value::<Vec<String>>(reply["models"].clone()) else {
        return err("no_catalog", "Lista de modelos no válida.");
    };
    models.retain(|m| !m.trim().is_empty() && m.len() <= 200 && !m.chars().any(char::is_control));
    models.sort_by_cached_key(|id| id.to_lowercase());
    models.dedup();
    CatalogResponse {
        models,
        code: None,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_rate_limiter_enforces_sliding_minute_window() {
        let mut q = std::collections::VecDeque::new();
        let t0 = std::time::Instant::now();
        assert!(check_transcription_rate(&mut q, 2, t0).is_ok());
        assert!(check_transcription_rate(&mut q, 2, t0 + Duration::from_secs(10)).is_ok());
        assert!(check_transcription_rate(&mut q, 2, t0 + Duration::from_secs(20)).is_err());
        assert!(check_transcription_rate(&mut q, 2, t0 + Duration::from_secs(61)).is_ok());
    }

    #[test]
    fn voice_configuration_reports_missing_provider_model_and_key_for_voice_tab() {
        let mut p = Preferences::default();
        p.voice_provider.clear();
        p.voice_model.clear();
        let err = voice_configuration(&p).unwrap_err();
        assert!(err.starts_with("NO_PROVIDER:"));
        assert!(err.contains("Voz y audio"));

        p.voice_provider = "OpenAI".into();
        let err = voice_configuration(&p).unwrap_err();
        assert!(err.starts_with("NO_MODEL:"));
        assert!(err.contains("Voz y audio"));

        p.voice_model = "whisper-test-nonexistent-key-check".into();
        if read_key(&voice_profile(&p)).unwrap_or(None).is_none() {
            let err = voice_configuration(&p).unwrap_err();
            assert!(err.starts_with("NO_API_KEY:"));
            assert!(err.contains("Voz y audio"));
            assert!(!err.contains("Modelos"));
        }
    }

    #[test]
    fn fallback_profile_skips_when_off_incomplete_or_same_as_primary() {
        let mut p = Preferences::default();
        p.provider = "Anthropic".into();
        p.model = "claude-3-5-sonnet".into();
        p.fallback_provider = "OpenAI".into();
        p.fallback_model = "gpt-4o-mini".into();
        p.fallback_mode = "off".into();
        assert!(fallback_profile(&p).is_none());

        p.fallback_mode = "auto".into();
        p.fallback_model.clear();
        assert!(fallback_profile(&p).is_none());

        p.fallback_model = "gpt-4o-mini".into();
        p.fallback_provider = "Anthropic".into();
        assert!(fallback_profile(&p).is_none());

        p.fallback_provider = "OpenAI".into();
        let fb = fallback_profile(&p).expect("should produce distinct fallback");
        assert_eq!(fb.provider, "OpenAI");
        assert_eq!(fb.model, "gpt-4o-mini");
    }
}

#[tauri::command]
pub async fn list_provider_models(
    window: tauri::WebviewWindow,
    profile: Preferences,
    key: Option<String>,
) -> Result<CatalogResponse, String> {
    if window.label() != "settings" {
        return Err("Consulta los modelos en Configuración.".into());
    }
    validate(&profile)?;
    let providers = catalog()?;
    let default = providers
        .get(&profile.provider)
        .and_then(|meta| meta["default_url"].as_str())
        .ok_or("Proveedor no compatible")?;
    if default.is_empty() && profile.endpoint.trim().is_empty() {
        return Err("Indica la URL del proveedor.".into());
    }
    let key = match key {
        Some(raw) => raw.trim().to_owned(),
        None => read_key(&profile)?.unwrap_or_default(),
    };
    if key.len() > 2400 {
        return Err("La clave es demasiado larga.".into());
    }
    let config = json!({"provider":profile.provider,"endpoint":profile.endpoint,"default":default,"region":profile.region,"project":profile.project,"key":key});
    tauri::async_runtime::spawn_blocking(move || catalog_worker(config))
        .await
        .map_err(|_| "Error al consultar modelos".to_string())
}
