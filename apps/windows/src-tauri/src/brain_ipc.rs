// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Mutual HMAC-SHA256 authentication and child-process lifecycle for the local brain.
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Mutex};
use std::time::Duration;
use subtle::ConstantTimeEq;
use tungstenite::{client::IntoClientRequest, connect, stream::MaybeTlsStream, Message, WebSocket};

type HmacSha256 = Hmac<Sha256>;
pub const MIN_TOKEN_BYTES: usize = 32;
const NONCE_BYTES: usize = 16;
const PROTOCOL_VERSION: u64 = 1;

pub type BrainSocket = WebSocket<MaybeTlsStream<TcpStream>>;

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    let bytes = s.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let val = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    };
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        out.push((val(pair[0])? << 4) | val(pair[1])?);
    }
    Some(out)
}

pub fn compute_proof(token: &str, nonce: &[u8], role: &[u8]) -> Result<[u8; 32], String> {
    let mut mac =
        HmacSha256::new_from_slice(token.as_bytes()).map_err(|_| "Token de sesión inválido.")?;
    mac.update(role);
    mac.update(nonce);
    let result = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&result);
    Ok(out)
}

#[cfg(test)]
pub(crate) fn fixture_token() -> String {
    hex_encode(&random_bytes::<MIN_TOKEN_BYTES>().unwrap())
}

fn random_bytes<const N: usize>() -> Result<[u8; N], String> {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).map_err(|_| "No se pudo generar entropía segura.".to_string())?;
    Ok(buf)
}

/// Connect to a local brain WebSocket endpoint and perform mutual HMAC challenge-response.
///
/// The token is never transmitted on the wire. If the server proof fails verification,
/// the connection is closed immediately and no secrets (such as provider_config) are sent.
pub fn connect_and_auth(
    url: &str,
    token: &str,
    read_timeout: Duration,
) -> Result<BrainSocket, String> {
    if token.len() < MIN_TOKEN_BYTES {
        return Err("Token de sesión demasiado corto.".into());
    }
    let request = url
        .into_client_request()
        .map_err(|_| "Solicitud de conexión no válida.")?;
    let (mut socket, _) = connect(request)
        .map_err(|_| "No se pudo conectar al brain local.".to_string())?;
    if let MaybeTlsStream::Plain(stream) = socket.get_mut() {
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .map_err(|e| e.to_string())?;
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
    }

    let nonce_c = random_bytes::<NONCE_BYTES>()?;
    let client_hello = json!({
        "type": "client_hello",
        "v": PROTOCOL_VERSION,
        "nonce_c": hex_encode(&nonce_c),
    });
    socket
        .send(Message::Text(client_hello.to_string().into()))
        .map_err(|_| "No se pudo iniciar la autenticación con el brain.")?;

    let challenge_msg = match socket.read() {
        Ok(m) if m.is_text() => m,
        _ => {
            let _ = socket.close(None);
            return Err("El proceso en 127.0.0.1 no es el brain de AresDive.".into());
        }
    };
    let challenge: Value = match serde_json::from_str(
        challenge_msg.to_text().unwrap_or_default(),
    ) {
        Ok(v) => v,
        Err(_) => {
            let _ = socket.close(None);
            return Err("El proceso en 127.0.0.1 no es el brain de AresDive.".into());
        }
    };
    if challenge["type"] != "brain_proof" || challenge["v"] != PROTOCOL_VERSION {
        let _ = socket.close(None);
        return Err("El proceso en 127.0.0.1 no es el brain de AresDive.".into());
    }
    let received_proof = challenge["proof"].as_str().and_then(hex_decode);
    let expected_proof = compute_proof(token, &nonce_c, b"brain")?;
    let proof_ok = received_proof
        .as_deref()
        .is_some_and(|got| got.len() == expected_proof.len() && bool::from(got.ct_eq(&expected_proof)));
    if !proof_ok {
        let _ = socket.close(None);
        return Err("El proceso en 127.0.0.1 no es el brain de AresDive.".into());
    }
    let nonce_b = match challenge["nonce_b"].as_str().and_then(hex_decode) {
        Some(n) if n.len() >= NONCE_BYTES => n,
        _ => {
            let _ = socket.close(None);
            return Err("El proceso en 127.0.0.1 no es el brain de AresDive.".into());
        }
    };
    let client_proof = json!({
        "type": "client_proof",
        "v": PROTOCOL_VERSION,
        "proof": hex_encode(&compute_proof(token, &nonce_b, b"client")?),
    });
    socket
        .send(Message::Text(client_proof.to_string().into()))
        .map_err(|_| "No se pudo completar la autenticación con el brain.")?;

    if let MaybeTlsStream::Plain(stream) = socket.get_mut() {
        stream
            .set_read_timeout(Some(read_timeout))
            .map_err(|e| e.to_string())?;
    }
    Ok(socket)
}

struct RunningBrain {
    child: Child,
    port: u16,
    token: String,
}

#[derive(Default)]
pub struct BrainProcess(Mutex<Option<RunningBrain>>);

impl BrainProcess {
    /// Ensure the child brain process is running and return `(port, session_token)`.
    pub fn endpoint_and_token(&self, path: &str) -> Result<(String, String), String> {
        let mut guard = self.0.lock().map_err(|_| "Error al acceder al brain.")?;
        if let Some(running) = guard.as_mut() {
            match running.child.try_wait() {
                Ok(None) => {
                    return Ok((
                        format!("ws://127.0.0.1:{}/{path}", running.port),
                        running.token.clone(),
                    ));
                }
                _ => {
                    *guard = None;
                }
            }
        }
        let running = spawn_brain()?;
        let url = format!("ws://127.0.0.1:{}/{path}", running.port);
        let token = running.token.clone();
        *guard = Some(running);
        Ok((url, token))
    }

    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.0.lock() {
            if let Some(mut running) = guard.take() {
                let _ = running.child.kill();
                let _ = running.child.wait();
            }
        }
    }
}

impl Drop for BrainProcess {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn find_python() -> PathBuf {
    if let Some(venv) = std::env::var_os("VIRTUAL_ENV").map(PathBuf::from) {
        let candidate = venv.join("Scripts/python.exe");
        if candidate.is_file() {
            return candidate;
        }
    }
    if cfg!(debug_assertions) {
        let candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.venv/Scripts/python.exe");
        if candidate.is_file() {
            return candidate;
        }
    }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("Programs/Python/Launcher/py.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\py.exe"))
}

fn sidecar_candidates(exe_dir: Option<&std::path::Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = exe_dir {
        out.push(dir.join("aresdive-brain.exe"));
        out.push(dir.join("binaries/aresdive-brain-x86_64-pc-windows-msvc.exe"));
    }
    if cfg!(debug_assertions) {
        out.push(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("binaries/aresdive-brain-x86_64-pc-windows-msvc.exe"),
        );
    }
    out
}

fn find_sidecar() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf));
    sidecar_candidates(exe_dir.as_deref())
        .into_iter()
        .find(|p| p.is_file())
}

fn spawn_brain() -> Result<RunningBrain, String> {
    use std::os::windows::process::CommandExt;
    let token_bytes = random_bytes::<MIN_TOKEN_BYTES>()?;
    let token = hex_encode(&token_bytes);
    let mut cmd = if let Some(sidecar) = find_sidecar() {
        let mut c = Command::new(sidecar);
        c.arg("--ephemeral");
        c
    } else {
        let python = find_python();
        let mut c = Command::new(&python);
        if python
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("py.exe"))
        {
            c.arg("-3");
        }
        c.args(["-m", "aresdive_brain.server", "--ephemeral"])
            .env_remove("PYLAUNCHER_ALLOW_INSTALL")
            .env_remove("PYLAUNCHER_ALWAYS_INSTALL");
        if cfg!(debug_assertions) {
            let brain_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../brain");
            if brain_dir.is_dir() {
                c.env("PYTHONPATH", brain_dir);
            }
        }
        c
    };
    cmd.env("ARESDIVE_TOKEN", &token)
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let mut child = cmd
        .spawn()
        .map_err(|_| "No se pudo iniciar el proceso local del brain.")?;
    let stdout = child
        .stdout
        .take()
        .ok_or("No se pudo leer el puerto del brain.")?;

    let (tx, rx) = mpsc::channel::<Option<u16>>();
    std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if let Some(rest) = line.strip_prefix("ARESDIVE_READY ") {
                if let Ok(value) = serde_json::from_str::<Value>(rest) {
                    if let Some(port) = value["port"].as_u64().and_then(|p| u16::try_from(p).ok()) {
                        let _ = tx.send(Some(port));
                        return;
                    }
                }
            }
        }
        let _ = tx.send(None);
    });

    match rx.recv_timeout(Duration::from_secs(15)) {
        Ok(Some(port)) if port > 0 => Ok(RunningBrain { child, port, token }),
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            Err("El brain local no respondió al arrancar.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn impostor_server_never_receives_token_or_secrets() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = "a".repeat(64);
        let received = std::sync::Arc::new(Mutex::new(Vec::<String>::new()));
        let rec_clone = received.clone();

        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            if let Ok(Message::Text(txt)) = ws.read() {
                rec_clone.lock().unwrap().push(txt.to_string());
                // Respond with an invalid proof (impostor without token).
                let fake = json!({
                    "type": "brain_proof",
                    "v": 1,
                    "proof": "0".repeat(64),
                    "nonce_b": "1".repeat(32),
                });
                let _ = ws.send(Message::Text(fake.to_string().into()));
                // Wait briefly to confirm client sends NO further message.
                let _ = ws.get_mut().set_read_timeout(Some(Duration::from_millis(200)));
                if let Ok(Message::Text(extra)) = ws.read() {
                    rec_clone.lock().unwrap().push(extra.to_string());
                }
            }
        });

        let url = format!("ws://127.0.0.1:{port}/ws");
        let err = connect_and_auth(&url, &token, Duration::from_secs(1)).unwrap_err();
        server.join().unwrap();
        assert!(err.contains("no es el brain"));
        let msgs = received.lock().unwrap();
        assert_eq!(msgs.len(), 1);
        assert!(!msgs[0].contains(&token));
        assert!(!msgs[0].contains("provider_config"));
    }

    #[test]
    fn short_token_is_rejected_before_connecting() {
        let err = connect_and_auth("ws://127.0.0.1:1/ws", "short", Duration::from_secs(1))
            .unwrap_err();
        assert!(err.contains("corto"));
    }

    #[test]
    fn mutual_handshake_succeeds_with_matching_token() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = "c".repeat(64);
        let server_token = token.clone();

        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            let hello: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
            let nonce_c = hex_decode(hello["nonce_c"].as_str().unwrap()).unwrap();
            let nonce_b = [7u8; 16];
            let bp = hex_encode(&compute_proof(&server_token, &nonce_c, b"brain").unwrap());
            ws.send(
                Message::Text(
                    json!({
                        "type": "brain_proof",
                        "v": 1,
                        "proof": bp,
                        "nonce_b": hex_encode(&nonce_b),
                    })
                    .to_string()
                    .into(),
                ),
            )
            .unwrap();
            let cp: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
            let expected = hex_encode(&compute_proof(&server_token, &nonce_b, b"client").unwrap());
            assert_eq!(cp["proof"].as_str().unwrap(), expected);
        });

        let url = format!("ws://127.0.0.1:{port}/ws");
        assert!(connect_and_auth(&url, &token, Duration::from_secs(1)).is_ok());
        server.join().unwrap();
    }

    #[test]
    fn sidecar_candidates_include_exe_sibling() {
        let dir = std::path::Path::new(r"C:\Program Files\AresDive");
        let list = sidecar_candidates(Some(dir));
        assert!(list.iter().any(|p| p == &dir.join("aresdive-brain.exe")));
        assert!(list
            .iter()
            .any(|p| p.ends_with("binaries/aresdive-brain-x86_64-pc-windows-msvc.exe")));
    }
}
