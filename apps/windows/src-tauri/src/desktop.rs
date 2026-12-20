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
pub async fn install_ollama(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    model: String,
) -> Result<(), String> {
    use tauri::Manager;
    if window.label() != "settings" || !local_name(&model) {
        return Err("Identificador de Ollama no válido".into());
    }
    let id = format!("ollama:{model}");
    let title = format!("Ollama · {model}");
    let state = app.state::<crate::install::InstallState>();
    let cancel_flag = state.begin(&id);
    state.publish(
        &app,
        crate::install::InstallProgress {
            id: id.clone(),
            title: title.clone(),
            stage: "Conectando con Ollama…".into(),
            percent: Some(0),
            bytes_done: None,
            bytes_total: None,
            eta_s: None,
            state: "running".into(),
            message: None,
        },
        true,
    );
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(std::time::Duration::from_secs(4))
        .timeout(std::time::Duration::from_secs(7200))
        .build()
        .map_err(|_| "No se pudo iniciar la instalación")?;
    let mut response = match client
        .post("http://127.0.0.1:11434/api/pull")
        .header("Content-Type", "application/json")
        .body(serde_json::json!({"model": model, "stream": true}).to_string())
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => {
            let msg = "No se pudo conectar con Ollama. Abre Ollama en este equipo y vuelve a intentarlo.";
            state.publish(
                &app,
                crate::install::InstallProgress {
                    id,
                    title,
                    stage: "Error".into(),
                    percent: None,
                    bytes_done: None,
                    bytes_total: None,
                    eta_s: None,
                    state: "error".into(),
                    message: Some(msg.into()),
                },
                true,
            );
            return Err(msg.into());
        }
    };
    if !response.status().is_success() {
        let msg = format!(
            "Ollama no pudo instalar el modelo ({}). Revisa el nombre y el espacio disponible.",
            response.status()
        );
        state.publish(
            &app,
            crate::install::InstallProgress {
                id,
                title,
                stage: "Error".into(),
                percent: None,
                bytes_done: None,
                bytes_total: None,
                eta_s: None,
                state: "error".into(),
                message: Some(msg.clone()),
            },
            true,
        );
        return Err(msg);
    }
    let mut buf = String::new();
    let mut succeeded = false;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Descarga interrumpida".to_string())?
    {
        if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
            state.publish(
                &app,
                crate::install::InstallProgress {
                    id,
                    title,
                    stage: "Cancelado".into(),
                    percent: None,
                    bytes_done: None,
                    bytes_total: None,
                    eta_s: None,
                    state: "cancelled".into(),
                    message: Some("Instalación cancelada.".into()),
                },
                true,
            );
            return Err("Instalación cancelada.".into());
        }
        buf.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(nl) = buf.find('\n') {
            let line = buf[..nl].to_string();
            buf.drain(..=nl);
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                if let Some(err_msg) = v["error"].as_str() {
                    let msg = format!("Ollama: {err_msg}");
                    state.publish(
                        &app,
                        crate::install::InstallProgress {
                            id,
                            title,
                            stage: "Error".into(),
                            percent: None,
                            bytes_done: None,
                            bytes_total: None,
                            eta_s: None,
                            state: "error".into(),
                            message: Some(msg.clone()),
                        },
                        true,
                    );
                    return Err(msg);
                }
            }
            if let Some((stage, pct, done, total)) = crate::install::parse_ollama_progress(&line) {
                if stage == "success" {
                    succeeded = true;
                } else {
                    state.publish(
                        &app,
                        crate::install::InstallProgress {
                            id: id.clone(),
                            title: title.clone(),
                            stage,
                            percent: pct,
                            bytes_done: done,
                            bytes_total: total,
                            eta_s: None,
                            state: "running".into(),
                            message: None,
                        },
                        false,
                    );
                }
            }
        }
    }
    if !succeeded {
        let msg = "Ollama no confirmó la instalación";
        state.publish(
            &app,
            crate::install::InstallProgress {
                id,
                title,
                stage: "Error".into(),
                percent: None,
                bytes_done: None,
                bytes_total: None,
                eta_s: None,
                state: "error".into(),
                message: Some(msg.into()),
            },
            true,
        );
        return Err(msg.into());
    }
    state.publish(
        &app,
        crate::install::InstallProgress {
            id,
            title,
            stage: "Instalado".into(),
            percent: Some(100),
            bytes_done: None,
            bytes_total: None,
            eta_s: None,
            state: "done".into(),
            message: Some(format!("Ollama instaló {model}.")),
        },
        true,
    );
    crate::notifications::show(&app, &format!("Ollama instaló {model}."));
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

static DUCKED_SESSIONS: std::sync::Mutex<Vec<(String, f32)>> = std::sync::Mutex::new(Vec::new());

fn with_audio_sessions(
    f: impl FnOnce(
        &windows::Win32::Media::Audio::IAudioSessionEnumerator,
        u32,
    ) -> windows::core::Result<()>,
) -> Result<(), String> {
    use windows::Win32::{
        Media::Audio::{
            eMultimedia, eRender, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator,
        },
        System::{
            Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED},
            Threading::GetCurrentProcessId,
        },
    };
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = init.is_ok();
        let res = (|| -> windows::core::Result<()> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            f(&sessions, GetCurrentProcessId())
        })();
        if should_uninit {
            CoUninitialize();
        }
        res.map_err(|e| format!("Audio de Windows: {e}"))
    }
}

fn engage_audio_ducking() {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{IAudioSessionControl2, ISimpleAudioVolume};
    let Ok(mut saved) = DUCKED_SESSIONS.lock() else {
        return;
    };
    if !saved.is_empty() {
        return;
    }
    let _ = with_audio_sessions(|sessions, self_pid| unsafe {
        let count = sessions.GetCount()?;
        for i in 0..count {
            let Ok(ctrl) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(pid) = ctrl2.GetProcessId() else {
                continue;
            };
            if pid == 0 || pid == self_pid {
                continue;
            }
            let Ok(id) = ctrl2.GetSessionInstanceIdentifier() else {
                continue;
            };
            let id_str = id.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(id.0.cast()));
            if id_str.is_empty() {
                continue;
            }
            let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let Ok(current) = vol.GetMasterVolume() else {
                continue;
            };
            if current <= 0.05 {
                continue;
            }
            let target = (current * 0.25).clamp(0.02, current);
            if vol.SetMasterVolume(target, std::ptr::null()).is_ok() {
                saved.push((id_str, current));
            }
        }
        Ok(())
    });
}

pub fn restore_audio_ducking() {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{IAudioSessionControl2, ISimpleAudioVolume};
    let saved: Vec<(String, f32)> = match DUCKED_SESSIONS.lock() {
        Ok(mut guard) => std::mem::take(&mut *guard),
        Err(_) => return,
    };
    if saved.is_empty() {
        return;
    }
    let _ = with_audio_sessions(|sessions, _| unsafe {
        let count = sessions.GetCount()?;
        for i in 0..count {
            let Ok(ctrl) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(id) = ctrl2.GetSessionInstanceIdentifier() else {
                continue;
            };
            let id_str = id.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(id.0.cast()));
            if let Some((_, original)) = saved.iter().find(|(s, _)| s == &id_str) {
                if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                    let _ = vol.SetMasterVolume(*original, std::ptr::null());
                }
            }
        }
        Ok(())
    });
}

#[tauri::command]
pub async fn set_audio_ducking(active: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if active {
            engage_audio_ducking();
        } else {
            restore_audio_ducking();
        }
    })
    .await
    .map_err(|_| "No se pudo actualizar la atenuación de audio".into())
}

pub fn read_clipboard_text() -> Option<String> {
    use windows::Win32::{
        Foundation::HGLOBAL,
        System::{
            DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard},
            Memory::{GlobalLock, GlobalUnlock},
            Ole::CF_UNICODETEXT,
        },
    };
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let result = (|| -> Option<String> {
            let handle = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
            let hglobal = HGLOBAL(handle.0);
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let max_units = 8192usize;
            let mut len = 0usize;
            while len < max_units && *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(hglobal);
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.chars().take(4096).collect())
            }
        })();
        let _ = CloseClipboard();
        result
    }
}

pub fn is_fullscreen_active() -> bool {
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    unsafe {
        matches!(
            SHQueryUserNotificationState(),
            Ok(QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
        )
    }
}

#[tauri::command]
pub fn open_app_link(kind: String) -> Result<(), String> {
    use windows::{
        core::{w, HSTRING, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let url = match kind.as_str() {
        "docs" => "https://github.com/Naiker12/AresDive#readme",
        "feedback" => "https://github.com/Naiker12/AresDive/issues",
        _ => return Err("Enlace no permitido".into()),
    };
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

#[tauri::command]
pub async fn check_updates() -> Result<serde_json::Value, String> {
    let current = env!("CARGO_PKG_VERSION");
    let Ok(endpoint) = std::env::var("ARESDIVE_UPDATE_URL") else {
        return Ok(serde_json::json!({
            "checked": false,
            "current": current,
            "latest": null,
            "message": format!("v{current} · Canal local (sin servidor de actualizaciones configurado)")
        }));
    };
    let url = tauri::Url::parse(endpoint.trim()).map_err(|_| "URL de actualización no válida")?;
    if url.scheme() != "https" {
        return Err("El servidor de actualizaciones debe usar HTTPS".into());
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .map_err(|_| "No se pudo consultar actualizaciones")?;
    let resp = client
        .get(url)
        .header("User-Agent", format!("AresDive/{current}"))
        .send()
        .await
        .map_err(|_| "No se pudo contactar con el servidor de actualizaciones")?;
    if !resp.status().is_success() {
        return Err(format!("El servidor respondió {}", resp.status()));
    }
    let body = resp
        .bytes()
        .await
        .map_err(|_| "Respuesta de actualizaciones no válida")?;
    let json: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|_| "Respuesta de actualizaciones no válida")?;
    let latest = json["tag_name"]
        .as_str()
        .or_else(|| json["version"].as_str())
        .map(|s| s.trim_start_matches('v').to_string());
    let up_to_date = latest.as_deref().map(|v| v == current);
    Ok(serde_json::json!({
        "checked": true,
        "current": current,
        "latest": latest,
        "up_to_date": up_to_date,
        "message": match (up_to_date, latest.as_deref()) {
            (Some(true), _) => format!("Actualizado a la última versión (v{current})"),
            (Some(false), Some(l)) => format!("Nueva versión disponible: v{l} (actual: v{current})"),
            _ => format!("Versión actual: v{current}"),
        }
    }))
}
