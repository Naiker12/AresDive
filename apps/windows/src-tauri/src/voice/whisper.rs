// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use std::{
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};
use tauri::{Emitter, Manager};
const SCRIPT: &str = include_str!("whisper.py");
static INSTALL: Mutex<()> = Mutex::new(());
pub const LOCAL: &str = "Whisper local";
pub fn validate(name: &str) -> Result<(), String> {
    if matches!(name, "tiny" | "base" | "small" | "medium") {
        Ok(())
    } else {
        Err("Modelo de Whisper no válido".into())
    }
}

fn required_bytes(model: &str) -> u64 {
    match model {
        "tiny" => 450 * 1_000_000,
        "base" => 550 * 1_000_000,
        "small" => 950 * 1_000_000,
        "medium" => 2_100 * 1_000_000,
        _ => 600 * 1_000_000,
    }
}

fn preflight_check(base: &Path, model: &str) -> Result<(), String> {
    std::fs::create_dir_all(base).map_err(|_| "No se pudo crear la carpeta de Whisper")?;
    let out = hidden(Path::new("py.exe"))
        .args([
            "-3",
            "-I",
            "-c",
            "import shutil,struct,sys; print(struct.calcsize('P')*8, shutil.disk_usage(sys.argv[1]).free)",
        ])
        .arg(base)
        .stdout(Stdio::piped())
        .output()
        .map_err(|_| "No se encontró Python 3 (lanzador py.exe). Instálalo desde python.org.")?;
    if !out.status.success() {
        return Err("Se necesita Python 3 de 64 bits con el lanzador py.exe.".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut parts = text.split_whitespace();
    let bits: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let free: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    if bits != 64 {
        return Err("Se requiere Python 3 de 64 bits para instalar Whisper local.".into());
    }
    let need = required_bytes(model);
    if free < need {
        return Err(format!(
            "Espacio insuficiente: se necesitan ≈ {} MB libres y hay {} MB.",
            need / 1_000_000,
            free / 1_000_000
        ));
    }
    Ok(())
}

#[tauri::command]
pub fn delete_whisper_model(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    model: String,
) -> Result<(), String> {
    if window.label() != "settings" {
        return Err("Usa la ventana de configuración".into());
    }
    validate(&model)?;
    let _guard = INSTALL
        .try_lock()
        .map_err(|_| "Espera a que termine la instalación en curso.")?;
    let dir = root(&app)?.join(&model);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|_| "No se pudo eliminar el modelo de Whisper.")?;
    }
    Ok(())
}
fn root(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|_| "Carpeta local no disponible")?
        .join("whisper-v1"))
}
fn python(base: &Path) -> PathBuf {
    base.join("runtime/Scripts/python.exe")
}
fn installed(base: &Path, name: &str) -> bool {
    let model = base.join(name);
    python(base).is_file()
        && [".ready", "checksums.sha256", "config.json", "model.bin", "tokenizer.json"]
            .iter()
            .all(|f| model.join(f).is_file())
}
#[tauri::command]
pub fn whisper_status(app: tauri::AppHandle, model: String) -> Result<bool, String> {
    validate(&model)?;
    Ok(installed(&root(&app)?, &model))
}
pub fn ready(app: &tauri::AppHandle, name: &str) -> Result<(), String> {
    validate(name)?;
    if !installed(&root(app)?, name) {
        return Err("Instala Whisper en Configuración → Voz y audio o elige otro motor.".into());
    }
    Ok(())
}
fn hidden(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env_remove("ARESDIVE_TOKEN")
        .env_remove("PYLAUNCHER_ALLOW_INSTALL")
        .env_remove("PYLAUNCHER_ALWAYS_INSTALL")
        .env("HF_HUB_DISABLE_TELEMETRY", "1")
        .env("HF_HUB_DISABLE_IMPLICIT_TOKEN", "1")
        .env("HF_HUB_DISABLE_XET", "1")
        .env("HF_HUB_DISABLE_PROGRESS_BARS", "1");
    cmd
}
fn worker(base: &Path, name: &str, mode: &str) -> Command {
    let mut cmd = hidden(&python(base));
    cmd.args(["-I", "-c", SCRIPT, mode]).arg(base).arg(name);
    cmd
}
fn run(cmd: &mut Command, msg: &str) -> Result<(), String> {
    if cmd.status().is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err(msg.into())
    }
}
#[tauri::command]
pub async fn install_whisper(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    model: String,
) -> Result<(), String> {
    use std::io::{BufRead, BufReader};
    if window.label() != "settings" {
        return Err("Usa la ventana de configuración".into());
    }
    validate(&model)?;
    let base = root(&app)?;
    let id = format!("whisper:{model}");
    let title = format!("Whisper {model}");
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = INSTALL
            .try_lock()
            .map_err(|_| "Ya hay una instalación en curso")?;
        if installed(&base, &model) {
            return Ok(());
        }
        let state = app.state::<crate::install::InstallState>();
        let cancel_flag = state.begin(&id);
        let emit_p = |stage: &str, percent: Option<u8>, done: Option<u64>, total: Option<u64>, st: &str, msg: Option<&str>, force: bool| {
            state.publish(
                &app,
                crate::install::InstallProgress {
                    id: id.clone(),
                    title: title.clone(),
                    stage: stage.to_string(),
                    percent,
                    bytes_done: done,
                    bytes_total: total,
                    eta_s: None,
                    state: st.to_string(),
                    message: msg.map(str::to_string),
                },
                force,
            );
            if st == "running" {
                let _ = window.emit("whisper:stage", stage);
            }
        };
        if let Err(err) = preflight_check(&base, &model) {
            emit_p("Error", None, None, None, "error", Some(&err), true);
            crate::notifications::show(&app, &err);
            return Err(err);
        }
        let runtime = base.join("runtime");
        if !runtime.join(".ready").is_file() || !python(&base).is_file() {
            emit_p("Preparando Python local…", Some(5), None, None, "running", None, true);
            if let Err(err) = run(
                hidden(Path::new("py.exe"))
                    .args(["-3", "-I", "-m", "venv"])
                    .arg(&runtime),
                "Se necesita Python 3 de 64 bits con el lanzador py y venv.",
            ) {
                emit_p("Error", None, None, None, "error", Some(&err), true);
                crate::notifications::show(&app, &err);
                return Err(err);
            }
            if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                emit_p("Cancelado", None, None, None, "cancelled", Some("Instalación cancelada."), true);
                return Err("Instalación cancelada.".into());
            }
            emit_p("Instalando el motor de voz…", Some(20), None, None, "running", None, true);
            if let Err(err) = run(
                hidden(&python(&base)).args([
                    "-I",
                    "-m",
                    "pip",
                    "--isolated",
                    "--disable-pip-version-check",
                    "--progress-bar",
                    "off",
                    "install",
                    "--only-binary=:all:",
                    "faster-whisper==1.2.1",
                ]),
                "Error al instalar el motor. Revisa Internet, Python y el espacio disponible.",
            ) {
                emit_p("Error", None, None, None, "error", Some(&err), true);
                crate::notifications::show(&app, &err);
                return Err(err);
            }
            std::fs::write(runtime.join(".ready"), [])
                .map_err(|_| "No se pudo guardar el estado del motor")?;
        }
        if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
            emit_p("Cancelado", None, None, None, "cancelled", Some("Instalación cancelada."), true);
            return Err("Instalación cancelada.".into());
        }
        emit_p("Descargando y comprobando el modelo…", Some(35), None, None, "running", None, true);
        let mut child = worker(&base, &model, "install")
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| "No se pudo iniciar la descarga de Whisper.")?;
        let _job = crate::install::InstallJob::attach(&child);
        let stdout = child.stdout.take();
        let app_reader = app.clone();
        let id_reader = id.clone();
        let title_reader = title.clone();
        let reader_handle = std::thread::spawn(move || {
            if let Some(out) = stdout {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                        let stage = v["stage"].as_str().unwrap_or("Descargando modelo…").to_string();
                        let done = v["done"].as_u64();
                        let total = v["total"].as_u64();
                        let raw_pct = v["percent"].as_u64().map(|p| p.min(100) as u8);
                        let mapped = raw_pct.map(|p| (35u16 + (u16::from(p) * 63 / 100)).min(99) as u8);
                        app_reader.state::<crate::install::InstallState>().publish(
                            &app_reader,
                            crate::install::InstallProgress {
                                id: id_reader.clone(),
                                title: title_reader.clone(),
                                stage,
                                percent: mapped,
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
        });
        let status = loop {
            if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader_handle.join();
                emit_p("Cancelado", None, None, None, "cancelled", Some("Instalación cancelada."), true);
                return Err("Instalación cancelada.".into());
            }
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(120)),
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = reader_handle.join();
                    let msg = "No se pudo supervisar la instalación de Whisper.";
                    emit_p("Error", None, None, None, "error", Some(msg), true);
                    return Err(msg.into());
                }
            }
        };
        let _ = reader_handle.join();
        if !status.success() {
            let msg = "No se pudo descargar o cargar Whisper. Revisa la conexión y el espacio disponible.";
            emit_p("Error", None, None, None, "error", Some(msg), true);
            crate::notifications::show(&app, msg);
            return Err(msg.into());
        }
        ready(&app, &model)?;
        emit_p("Instalado", Some(100), None, None, "done", Some("Listo para transcribir."), true);
        crate::notifications::show(&app, &format!("Whisper {model} instalado y listo."));
        Ok(())
    })
    .await
    .map_err(|_| "La instalación de Whisper se interrumpió")?
}
pub fn transcribe(
    app: &tauri::AppHandle,
    name: &str,
    language: &str,
    auto_punctuation: bool,
    hw_acceleration: bool,
    audio: Vec<u8>,
) -> Result<String, String> {
    ready(app, name)?;
    let mut child = worker(&root(app)?, name, "transcribe")
        .env("HF_HUB_OFFLINE", "1")
        .env("ARESDIVE_SPEECH_LANGUAGE", language)
        .env("ARESDIVE_AUTO_PUNCTUATION", if auto_punctuation { "1" } else { "0" })
        .env("ARESDIVE_WHISPER_HW", if hw_acceleration { "1" } else { "0" })
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "No se pudo iniciar Whisper")?;
    let sent = child
        .stdin
        .take()
        .is_some_and(|mut pipe| pipe.write_all(&audio).is_ok());
    let output = child
        .wait_with_output()
        .map_err(|_| "Whisper se interrumpió")?;
    if !sent || !output.status.success() {
        return Err("Error del motor local de Whisper. El audio no se envió a la nube.".into());
    }
    let text = String::from_utf8(output.stdout).map_err(|_| "Texto de voz no válido")?;
    if text.trim().is_empty() || text.chars().count() > 4096 {
        return Err("No se reconoció una petición válida.".into());
    }
    Ok(text)
}
#[test]
fn desktop_whisper_guard() {
    assert!(validate("../base").is_err());
    assert!(validate("base").is_ok());
    assert!(!installed(Path::new("missing-runtime"), "base"));
}
