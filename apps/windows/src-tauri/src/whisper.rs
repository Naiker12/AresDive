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
    if window.label() != "settings" {
        return Err("Usa la ventana de configuración".into());
    }
    validate(&model)?;
    let base = root(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = INSTALL
            .try_lock()
            .map_err(|_| "Ya hay una instalación en curso")?;
        if installed(&base, &model) {
            return Ok(());
        }
        let stage = |text: &str| {
            let _ = window.emit("whisper:stage", text);
        };
        std::fs::create_dir_all(&base).map_err(|_| "No se pudo crear la carpeta de Whisper")?;
        let runtime = base.join("runtime");
        if !runtime.join(".ready").is_file() || !python(&base).is_file() {
            stage("Preparando Python local…");
            run(
                hidden(Path::new("py.exe"))
                    .args(["-3", "-I", "-m", "venv"])
                    .arg(&runtime),
                "Se necesita Python 3 de 64 bits con el lanzador py y venv.",
            )?;
            stage("Instalando el motor de voz…");
            run(
                hidden(&python(&base)).args([
                    "-I",
                    "-m",
                    "pip",
                    "--isolated",
                    "--disable-pip-version-check",
                    "install",
                    "--only-binary=:all:",
                    "faster-whisper==1.2.1",
                ]),
                "Error al instalar el motor. Revisa Internet, Python y el espacio disponible.",
            )?;
            std::fs::write(runtime.join(".ready"), [])
                .map_err(|_| "No se pudo guardar el estado del motor")?;
        }
        stage("Descargando y comprobando el modelo…");
        run(
            &mut worker(&base, &model, "install"),
            "No se pudo descargar o cargar Whisper. Revisa la conexión y el espacio disponible.",
        )?;
        ready(&app, &model)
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
