// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use serde_json::{json, Value};

pub fn provider(name: &str) -> Result<&'static str, String> {
    match name {
        "Google Gemini" => Ok("gemini"),
        "OpenAI" => Ok("openai"),
        _ => Err("Elige Google Gemini u OpenAI y un modelo compatible con En vivo.".into()),
    }
}

pub fn start(config: &Value, text: &str, target: &Value, epoch: u64) -> Result<Value, String> {
    let name = provider(config["provider"].as_str().unwrap_or_default())?;
    let configured = config["model"].as_str().unwrap_or_default();
    let model = match name {
        "gemini" if !configured.contains("live") && !configured.contains("native-audio") => {
            "gemini-live-1"
        }
        "openai" if !configured.contains("realtime") => "gpt-realtime",
        _ => configured,
    };
    Ok(json!({
        "type":"live_start","provider":name,"model":model,
        "key":config["key"],"endpoint":config["endpoint"],"mode":"drive",
        "target":target,"frame_epoch":epoch,"user_intent":text,
        "consent_granted":true,"speak":config["live_voice"] == true,"max_fps":1.0
    }))
}

#[test]
fn live_start_is_scoped_to_one_provider_and_target() {
    let config = json!({"provider":"Google Gemini","model":"fixture","key":"test","endpoint":"","fallback":{"key":"other"}});
    let target = json!({"device":"local-win","app":"test.exe","window":"1:2"});
    let request = start(&config, "describe", &target, 42).unwrap();
    assert_eq!(request["provider"], "gemini");
    assert_eq!(request["frame_epoch"], 42);
    assert_eq!(request["target"], target);
    assert_eq!(request["max_fps"], 1.0);
    assert!(request.get("fallback").is_none());
    assert!(provider("Ollama").is_err());
}

#[cfg(test)]
mod real {
    use super::*;
    use crate::{brain_ipc, providers, settings};
    use base64::Engine;
    use std::time::Duration;

    struct Brain(brain_ipc::BrainProcess);
    impl Drop for Brain {
        fn drop(&mut self) {
            self.0.shutdown();
        }
    }

    // Never send desktop content, personal audio or execute provider commands here.
    fn check(provider: &str, endpoints: &[&str]) -> Result<(), String> {
        let mut profile = settings::Preferences::default();
        profile.provider = provider.into();
        profile.model = "default".into();
        let config = endpoints
            .iter()
            .find_map(|url| {
                profile.endpoint = url.to_string();
                providers::configuration(&profile).ok()
            })
            .ok_or("Sin clave en AresDive para el endpoint oficial")?;
        let brain = Brain(Default::default());
        let (url, token) = brain.0.endpoint_and_token("live")?;
        let mut socket = brain_ipc::connect_and_auth(&url, &token, Duration::from_secs(35))?;
        let intent = "Respond only with the word OK. Do not call any tools.";
        let mut request = start(
            &config,
            intent,
            &json!({"device":"local-win","app":"test","window":"1:1"}),
            1,
        )?;
        request["mode"] = json!("dry-run");
        request["speak"] = json!(true);
        crate::send(&mut socket, &request)?;
        let mut audio = false;
        let mut transcript = false;
        let deadline = std::time::Instant::now() + Duration::from_secs(50);
        while std::time::Instant::now() < deadline {
            let message = socket.read().map_err(|_| "El proveedor no respondió")?;
            if !message.is_text() {
                return Err("Sesión cerrada".into());
            }
            let event: Value = serde_json::from_str(message.to_text().unwrap())
                .map_err(|_| "Respuesta inválida")?;
            match event["type"].as_str() {
                Some("live_ready") => {
                    println!(
                        "Conexión aceptada para {provider} usando {}",
                        request["model"]
                    );
                    let image = base64::engine::general_purpose::STANDARD
                        .encode(include_bytes!("../icons/128x128.png"));
                    crate::send(
                        &mut socket,
                        &json!({"type":"frame","data_url":format!("data:image/png;base64,{image}")}),
                    )?;
                    for _ in 0..5 {
                        socket
                            .send(tungstenite::Message::Binary(vec![0; 3200].into()))
                            .map_err(|_| "Audio interrumpido")?;
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    crate::send(&mut socket, &json!({"type":"intent","text":intent}))?;
                }
                Some("live_audio") => {
                    audio |= event["pcm_b64"].as_str().is_some_and(|s| !s.is_empty())
                }
                Some("live_transcript") if event["role"] == "assistant" => {
                    transcript |= event["text"].as_str().is_some_and(|s| !s.trim().is_empty())
                }
                Some("error") => {
                    return Err(event["message"].as_str().unwrap_or("Error Live").into())
                }
                _ => {}
            }
            if audio && transcript {
                crate::send(&mut socket, &crate::envelope("stop"))?;
                println!("{provider} devolvió audio y transcripción");
                return Ok(());
            }
        }
        Err("La sesión no devolvió audio y texto".into())
    }

    #[test]
    #[ignore = "uses Gemini Live quota with synthetic input"]
    fn remote_gemini() {
        check(
            "Google Gemini",
            &[
                "",
                "https://generativelanguage.googleapis.com",
                "https://generativelanguage.googleapis.com/v1beta",
            ],
        )
        .unwrap();
    }
    #[test]
    #[ignore = "uses OpenAI Realtime quota with synthetic input"]
    fn remote_openai() {
        check("OpenAI", &["", "https://api.openai.com/v1"]).unwrap();
    }
}

use std::sync::{mpsc, Mutex};
type Packet = (std::time::Instant, Vec<u8>);
static MIC: Mutex<Option<(String, mpsc::SyncSender<Packet>)>> = Mutex::new(None);

/// Keep at most 300 ms of PCM. Never buffer speech across sessions or pauses.
pub struct Microphone(mpsc::Receiver<Packet>);
impl Microphone {
    pub fn begin(task: &str) -> Result<Self, String> {
        let (tx, rx) = mpsc::sync_channel(3);
        *MIC.lock().map_err(|_| "No se pudo iniciar el audio.")? = Some((task.to_owned(), tx));
        Ok(Self(rx))
    }
    pub fn drain(
        &self,
        socket: &mut crate::brain_ipc::BrainSocket,
        send: bool,
    ) -> Result<(), String> {
        while let Ok((time, bytes)) = self.0.try_recv() {
            if send
                && time.elapsed() < std::time::Duration::from_millis(320)
                && !crate::PAUSED.load(std::sync::atomic::Ordering::SeqCst)
                && !crate::CANCELLED.load(std::sync::atomic::Ordering::SeqCst)
                && !crate::stop_hook::is_stopped()
            {
                socket
                    .send(tungstenite::Message::Binary(bytes.into()))
                    .map_err(|_| "Se interrumpió el envío de voz.")?;
            }
        }
        Ok(())
    }
}
impl Drop for Microphone {
    fn drop(&mut self) {
        if let Ok(mut slot) = MIC.lock() {
            *slot = None;
        }
    }
}

#[tauri::command]
pub fn live_pcm(task: String, pcm: Vec<u8>) -> Result<(), String> {
    if pcm.len() != 3200 {
        return Err("Bloque de audio no válido.".into());
    }
    let guard = MIC.lock().map_err(|_| "Audio no disponible.")?;
    if let Some((active, tx)) = guard.as_ref() {
        if *active == task && !crate::PAUSED.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = tx.try_send((std::time::Instant::now(), pcm));
        }
    }
    Ok(())
}
