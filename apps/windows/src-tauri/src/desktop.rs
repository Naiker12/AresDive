use std::sync::atomic::{AtomicU64, Ordering};
use windows::{
    core::BSTR,
    Win32::{Media::Speech::*, System::Com::*},
};
static GENERATION: AtomicU64 = AtomicU64::new(0);
#[tauri::command]
pub fn stop_speech() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
}

fn with_voice<T>(f: impl FnOnce(ISpeechVoice) -> windows::core::Result<T>) -> Result<T, String> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| e.to_string())?;
        let result = CoCreateInstance(&SpVoice, None, CLSCTX_ALL).and_then(f);
        CoUninitialize();
        result.map_err(|e| format!("Síntesis de voz de Windows: {e}"))
    }
}
fn voices() -> Result<Vec<(String, String)>, String> {
    with_voice(|v| unsafe {
        let list = v.GetVoices(&BSTR::new(), &BSTR::new())?;
        (0..list.Count()?)
            .map(|i| {
                let token = list.Item(i)?;
                Ok((
                    token.Id()?.to_string(),
                    token.GetDescription(0)?.to_string(),
                ))
            })
            .collect()
    })
}
#[tauri::command]
pub async fn installed_voices() -> Result<Vec<(String, String)>, String> {
    tauri::async_runtime::spawn_blocking(voices)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn audio_outputs() -> Result<Vec<(String, String)>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        with_voice(|v| unsafe {
            let list = v.GetAudioOutputs(&BSTR::new(), &BSTR::new())?;
            (0..list.Count()?)
                .map(|i| {
                    let tok = list.Item(i)?;
                    Ok((tok.Id()?.to_string(), tok.GetDescription(0)?.to_string()))
                })
                .collect()
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn speak(
    text: String,
    voice: String,
    output: String,
    rate: i32,
    volume: i32,
) -> Result<(), String> {
    if !(-10..=10).contains(&rate) || !(0..=100).contains(&volume) || text.len() > 32000 {
        return Err("Parámetros de voz no válidos".into());
    }
    let id = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn_blocking(move || {
        with_voice(|v| unsafe {
            if !output.is_empty() {
                let list = v.GetAudioOutputs(&BSTR::new(), &BSTR::new())?;
                let mut found = false;
                for i in 0..list.Count()? {
                    let tok = list.Item(i)?;
                    if tok.Id()?.to_string() == output {
                        v.putref_AudioOutput(&tok)?;
                        found = true;
                        break;
                    }
                }
                if !found {
                    return Err(windows::core::Error::new(
                        windows::core::HRESULT(-1),
                        "El dispositivo de salida ya no está disponible",
                    ));
                }
            }
            if !voice.is_empty() {
                let list = v.GetVoices(&BSTR::new(), &BSTR::new())?;
                let mut found = false;
                for i in 0..list.Count()? {
                    let tok = list.Item(i)?;
                    if tok.Id()?.to_string() == voice {
                        v.putref_Voice(&tok)?;
                        found = true;
                        break;
                    }
                }
                if !found {
                    return Err(windows::core::Error::new(
                        windows::core::HRESULT(-1),
                        "La voz seleccionada ya no está instalada",
                    ));
                }
            }
            v.SetRate(rate)?;
            v.SetVolume(volume)?;
            if GENERATION.load(Ordering::SeqCst) != id {
                return Ok(());
            }
            v.Speak(
                &BSTR::from(text.as_str()),
                SpeechVoiceSpeakFlags(SVSFlagsAsync.0 | SVSFIsNotXML.0),
            )?;
            while !v.WaitUntilDone(50)?.as_bool() {
                if GENERATION.load(Ordering::SeqCst) != id {
                    v.Speak(&BSTR::new(), SVSFPurgeBeforeSpeak)?;
                    break;
                }
            }
            Ok(())
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
#[test]
fn desktop_probe() {
    let outputs = with_voice(|v| unsafe {
        let list = v.GetAudioOutputs(&BSTR::new(), &BSTR::new())?;
        Ok(list.Count()?)
    })
    .unwrap();
    println!("Dispositivos de salida: {outputs}");
    let voices = voices().unwrap();
    println!("Voces instaladas: {}", voices.len());
}

#[test]
#[ignore = "Requiere una voz SAPI instalada"]
fn desktop_audio_in_memory() {
    with_voice(|voice| unsafe {
        let stream: ISpeechMemoryStream = CoCreateInstance(&SpMemoryStream, None, CLSCTX_ALL)?;
        voice.putref_AudioOutputStream(&stream)?;
        voice.SetVolume(80)?;
        voice.SetRate(0)?;
        voice.Speak(
            &BSTR::from("AresDive"),
            SpeechVoiceSpeakFlags(SVSFlagsAsync.0 | SVSFIsNotXML.0),
        )?;
        assert!(voice.WaitUntilDone(10000)?.as_bool());
        let data = stream.GetData()?;
        assert_eq!(data.Anonymous.Anonymous.vt.0, 0x2011);
        let array = data.Anonymous.Anonymous.Anonymous.parray;
        assert!(!array.is_null() && (*array).rgsabound[0].cElements > 0);
        println!(
            "Audio sintetizado: {} bytes",
            (*array).rgsabound[0].cElements
        );
        Ok(())
    })
    .unwrap();
}

fn local_name(name: &str) -> bool {
    let mut parts = name.split('/');
    let base = parts.next().unwrap_or_default();
    let valid = |s: &str| {
        s.starts_with(|c: char| c.is_ascii_alphanumeric())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    let model = match parts.next() {
        Some(m) if valid(base) && !base.contains('.') => m,
        None => base,
        _ => return false,
    };
    let mut tags = model.split(':');
    name.len() <= 200
        && parts.next().is_none()
        && valid(tags.next().unwrap_or_default())
        && tags.next().is_none_or(valid)
        && tags.next().is_none()
}
#[tauri::command]
pub async fn install_ollama(window: tauri::WebviewWindow, model: String) -> Result<(), String> {
    if window.label() != "settings" || !local_name(&model) {
        return Err("Identificador de Ollama no válido".into());
    }
    // Only an explicit installation may contact the local pull endpoint.
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(std::time::Duration::from_secs(4))
        .timeout(std::time::Duration::from_secs(7200))
        .build()
        .map_err(|_| "No se pudo iniciar la instalación")?;
    let response = client
        .post("http://127.0.0.1:11434/api/pull")
        .header("Content-Type", "application/json")
        .body(serde_json::json!({"model":model,"stream":false}).to_string())
        .send()
        .await
        .map_err(|_| {
            "No se pudo conectar con Ollama. Abre Ollama en este equipo y vuelve a intentarlo."
        })?;
    if !response.status().is_success() {
        return Err(format!(
            "Ollama no pudo instalar el modelo ({}). Revisa el nombre y el espacio disponible.",
            response.status()
        ));
    }
    let data = response
        .bytes()
        .await
        .map_err(|_| "Descarga interrumpida")?;
    let result: serde_json::Value =
        serde_json::from_slice(&data).map_err(|_| "Respuesta de Ollama no válida")?;
    if result["status"] != "success" {
        return Err("Ollama no confirmó la instalación".into());
    }
    Ok(())
}
#[test]
fn desktop_model_name() {
    assert!(local_name("org/model:7b"));
    for name in [
        "",
        "../model",
        "https://host/model",
        "model:",
        "model:tag:tag",
        "host.com/test",
        "-option",
    ] {
        assert!(!local_name(name))
    }
}
