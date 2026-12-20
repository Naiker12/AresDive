use crate::settings::Preferences;
use keyring::Entry;
use serde_json::{json, Value};
use std::time::Duration;
use tungstenite::{client::IntoClientRequest, connect, Message};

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
    validate(profile)?;
    if profile.model.trim().is_empty() {
        return Err("Selecciona un modelo en Configuración → Modelos.".into());
    }
    if !matches!(
        profile.provider.as_str(),
        "OpenAI"
            | "Anthropic"
            | "Google Gemini"
            | "OpenRouter"
            | "Azure OpenAI"
            | "Amazon Bedrock"
            | "Google Vertex AI"
            | "DeepSeek"
            | "Mistral"
            | "Cohere"
            | "Groq"
            | "Together AI"
            | "Fireworks AI"
            | "Perplexity"
            | "xAI"
            | "Cerebras"
            | "SambaNova"
            | "Hugging Face"
            | "Replicate"
            | "NVIDIA NIM"
            | "Cloudflare Workers AI"
            | "Ollama"
            | "LM Studio"
            | "vLLM"
            | "llama.cpp"
            | "API compatible personalizada"
    ) {
        return Err("Selecciona un proveedor de IA compatible en Configuración → Modelos.".into());
    }
    let key = read_key(profile)?;
    let local_or_external_auth = matches!(
        profile.provider.as_str(),
        "Amazon Bedrock"
            | "Google Vertex AI"
            | "Ollama"
            | "LM Studio"
            | "vLLM"
            | "llama.cpp"
            | "API compatible personalizada"
    );
    if !local_or_external_auth && key.as_deref().unwrap_or_default().is_empty() {
        return Err("Guarda la clave API del proveedor en Configuración → Modelos.".into());
    }
    Ok(
        json!({"type":"provider_config", "provider":profile.provider, "model":profile.model,
        "endpoint":profile.endpoint, "key":key.unwrap_or_default(),
        "region":profile.region, "project":profile.project, "api_version":profile.api_version}),
    )
}

#[tauri::command]
pub async fn test_provider_connection(profile: Preferences) -> Result<Value, String> {
    // Read the credential in native code and send it only to the authenticated local brain.
    let configuration = configuration(&profile)?;
    tauri::async_runtime::spawn_blocking(move || {
        let token = std::env::var("ARESDIVE_TOKEN").map_err(|_| "Configura ARESDIVE_TOKEN e inicia el brain.")?;
        if token.is_empty() { return Err("ARESDIVE_TOKEN está vacío.".into()); }
        let mut request = "ws://127.0.0.1:8765/provider-test".into_client_request().map_err(|_| "Solicitud no válida")?;
        request.headers_mut().insert("Authorization", format!("Bearer {token}").parse().map_err(|_| "Token local no válido")?);
        let (mut socket, _) = connect(request).map_err(|_| "No se pudo conectar al brain. Inícialo y comprueba el token.")?;
        if let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_mut() {
            stream.set_read_timeout(Some(Duration::from_secs(40))).map_err(|_| "No se pudo configurar el plazo")?;
            stream.set_write_timeout(Some(Duration::from_secs(5))).map_err(|_| "No se pudo configurar el plazo")?;
        }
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
    if voice.provider == crate::whisper::LOCAL {
        return crate::whisper::validate(&voice.model);
    }
    validate(&voice)?;
    if !matches!(
        voice.provider.as_str(),
        "OpenAI" | "Groq" | "API compatible personalizada"
    ) || voice.model.trim().is_empty()
    {
        return Err("Configura un proveedor de transcripción compatible y su modelo.".into());
    }
    if voice.provider == "API compatible personalizada" && voice.endpoint.is_empty() {
        return Err("La transcripción personalizada requiere una URL de API.".into());
    }
    Ok(())
}

fn voice_configuration(profile: &Preferences) -> Result<Value, String> {
    validate_voice_profile(profile)?;
    let voice = voice_profile(profile);
    let config = configuration(&voice)?;
    if voice.provider != "API compatible personalizada"
        && config["key"].as_str().unwrap_or("").is_empty()
    {
        return Err("Guarda la clave de transcripción en Configuración → Voz y audio.".into());
    }
    Ok(config)
}

#[tauri::command]
pub fn voice_ready(app: tauri::AppHandle) -> Result<(), String> {
    let p = crate::settings::load_preferences(app.clone())?;
    if p.voice_provider == crate::whisper::LOCAL {
        return crate::whisper::ready(&app, &p.voice_model);
    }
    voice_configuration(&p)?;
    Ok(())
}

fn speech_exchange(
    mut config: Value,
    audio: Option<Vec<u8>>,
    language: &str,
) -> Result<Value, String> {
    config["language"] = json!(language);
    let path = if audio.is_some() {
        "transcribe"
    } else {
        "speech-test"
    };
    let token = std::env::var("ARESDIVE_TOKEN")
        .map_err(|_| "Inicia el brain y configura ARESDIVE_TOKEN.")?;
    if token.is_empty() {
        return Err("ARESDIVE_TOKEN está vacío.".into());
    }
    let mut request = format!("ws://127.0.0.1:8765/{path}")
        .into_client_request()
        .map_err(|_| "Solicitud de voz no válida")?;
    request.headers_mut().insert(
        "Authorization",
        format!("Bearer {token}")
            .parse()
            .map_err(|_| "Token no válido")?,
    );
    let (mut socket, _) =
        connect(request).map_err(|_| "No se pudo conectar al brain para transcribir.")?;
    if let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_mut() {
        stream
            .set_read_timeout(Some(Duration::from_secs(40)))
            .map_err(|_| "No se pudo configurar el plazo")?;
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|_| "No se pudo configurar el plazo")?;
    }
    socket
        .send(Message::Text(config.to_string().into()))
        .map_err(|_| "No se pudo enviar la configuración de voz")?;
    if let Some(audio) = audio {
        socket
            .send(Message::Binary(audio.into()))
            .map_err(|_| "No se pudo enviar la grabación")?;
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
pub async fn transcribe_audio(
    app: tauri::AppHandle,
    audio: Vec<u8>,
    voice_provider: String,
    voice_model: String,
    voice_endpoint: String,
) -> Result<String, String> {
    if audio.len() < 32 || audio.len() > 2 * 1024 * 1024 {
        return Err("La grabación está vacía o supera 2 MB.".into());
    }
    let p = crate::settings::load_preferences(app.clone())?;
    if p.voice_provider != voice_provider
        || p.voice_model != voice_model
        || p.voice_endpoint != voice_endpoint
    {
        return Err("El motor cambió durante la grabación. Vuelve a hablar.".into());
    }
    if p.voice_provider == crate::whisper::LOCAL {
        return tauri::async_runtime::spawn_blocking(move || {
            crate::whisper::transcribe(&app, &p.voice_model, &p.language, audio)
        })
        .await
        .map_err(|_| "Whisper se interrumpió")?;
    }
    let config = voice_configuration(&p)?;
    tauri::async_runtime::spawn_blocking(move || {
        let value = speech_exchange(config, Some(audio), &p.language)?;
        let text = value["text"].as_str().ok_or("Transcripción no válida")?;
        if text.is_empty() || text.chars().count() > 4096 {
            return Err("No se reconoció una petición válida.".into());
        }
        Ok(text.to_string())
    })
    .await
    .map_err(|_| "No se pudo transcribir la grabación.".to_string())?
}

#[tauri::command]
pub async fn test_speech_connection(profile: Preferences) -> Result<Value, String> {
    // The credentials panel sends a profile already pointing at the speech provider.
    let mut saved = profile.clone();
    saved.voice_provider = profile.provider;
    saved.voice_model = profile.model;
    saved.voice_endpoint = profile.endpoint;
    let config = voice_configuration(&saved)?;
    tauri::async_runtime::spawn_blocking(move || speech_exchange(config, None, "es"))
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
    let catalog: Value = serde_json::from_str(include_str!("../../src/providers.json"))
        .map_err(|_| "Catálogo no disponible")?;
    let url = catalog[&provider][1]
        .as_str()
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
fn catalog_worker(config: Value) -> Result<Vec<String>, String> {
    use std::{
        io::{Read, Write},
        os::windows::process::CommandExt,
        path::PathBuf,
        process::{Command, Stdio},
        time::Instant,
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
    let mut child = cmd
        .creation_flags(0x08000000)
        .env_remove("ARESDIVE_TOKEN")
        .env_remove("PYLAUNCHER_ALLOW_INSTALL")
        .env_remove("PYLAUNCHER_ALWAYS_INSTALL")
        .args(["-I", "-c", include_str!("model_catalog.py")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "No se encontró Python 3 para consultar modelos.")?;
    let sent = child
        .stdin
        .take()
        .is_some_and(|mut pipe| pipe.write_all(config.to_string().as_bytes()).is_ok());
    let stdout = child.stdout.take().ok_or("Sin salida del catálogo")?;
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
            return Err("La consulta de modelos agotó el plazo.".into());
        }
        if child
            .try_wait()
            .map_err(|_| "Error en la consulta de modelos")?
            .is_some()
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    let bytes = reader
        .join()
        .ok()
        .and_then(Result::ok)
        .ok_or("Catálogo no disponible")?;
    let reply: Value =
        serde_json::from_slice(&bytes).map_err(|_| "Respuesta de catálogo no válida")?;
    if let Some(msg) = reply["error"].as_str() {
        return Err(msg.into());
    }
    let mut models: Vec<String> = serde_json::from_value(reply["models"].clone())
        .map_err(|_| "Lista de modelos no válida")?;
    models.retain(|m| !m.trim().is_empty() && m.len() <= 200 && !m.chars().any(char::is_control));
    models.sort_by_cached_key(|id| id.to_lowercase());
    models.dedup();
    Ok(models)
}

#[tauri::command]
pub async fn list_provider_models(
    window: tauri::WebviewWindow,
    profile: Preferences,
    key: Option<String>,
) -> Result<Vec<String>, String> {
    if window.label() != "settings" {
        return Err("Consulta los modelos en Configuración.".into());
    }
    validate(&profile)?;
    let catalog: Value = serde_json::from_str(include_str!("../../src/providers.json"))
        .map_err(|_| "Catálogo no disponible")?;
    let default = catalog[&profile.provider][0]
        .as_str()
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
        .map_err(|_| "Error al consultar modelos")?
}
