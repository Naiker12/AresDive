// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Read-only detection of locally running model servers and installed agent CLIs.
//!
//! Ported from Freefall `src/freefall/accounts.py`:
//! - Local HTTP inference servers (`Ollama`, `LM Studio`, `vLLM`, `llama.cpp`) are
//!   probed via fast loopback TCP connect.
//! - Installed agent CLIs are resolved strictly from absolute `PATH` directories.
//! - For CLIs that expose a read-only auth-status subcommand (`codex login status`,
//!   `claude auth status`, `agy login --status`), AresDive runs the executable
//!   directly (no shell, `CREATE_NO_WINDOW`, trimmed environment without API keys,
//!   1.5 s deadline), reduces stdout to a sanitized category (`signed-in`,
//!   `api-key-only`, `signed-out`, `installed`), and immediately drops raw output
//!   so emails or masked tokens never cross the UI boundary. Never reads credential
//!   files on disk.
use serde::Serialize;
use std::io::Read;
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const STATUS_TIMEOUT: Duration = Duration::from_millis(1500);
const MAX_STATUS_BYTES: usize = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DetectedAgent {
    pub id: String,
    pub name: String,
    pub kind: &'static str, // "server" | "cli"
    pub endpoint: Option<String>,
    pub path: Option<String>,
    pub status: &'static str, // "active" | "signed-in" | "api-key-only" | "signed-out" | "installed"
}

const LOCAL_SERVERS: &[(&str, &str, u16, &str)] = &[
    ("ollama", "Ollama", 11434, "http://127.0.0.1:11434"),
    ("lm-studio", "LM Studio", 1234, "http://127.0.0.1:1234/v1"),
    ("vllm", "vLLM", 8000, "http://127.0.0.1:8000/v1"),
    ("llama-cpp", "llama.cpp", 8080, "http://127.0.0.1:8080/v1"),
];

struct CliSpec {
    id: &'static str,
    name: &'static str,
    binaries: &'static [&'static str],
    status_args: Option<&'static [&'static str]>,
    classify: Option<fn(Option<i32>, &str) -> &'static str>,
}

const AGENT_CLIS: &[CliSpec] = &[
    CliSpec {
        id: "ollama-cli",
        name: "Ollama CLI",
        binaries: &["ollama.exe", "ollama"],
        status_args: None,
        classify: None,
    },
    CliSpec {
        id: "codex",
        name: "Codex CLI",
        binaries: &["codex.exe", "codex.cmd", "codex"],
        status_args: Some(&["login", "status"]),
        classify: Some(classify_codex),
    },
    CliSpec {
        id: "claude",
        name: "Claude Code",
        binaries: &["claude.exe", "claude.cmd", "claude"],
        status_args: Some(&["auth", "status"]),
        classify: Some(classify_claude),
    },
    CliSpec {
        id: "antigravity",
        name: "Antigravity CLI",
        binaries: &["agy.exe", "agy.cmd", "agy"],
        status_args: Some(&["login", "--status"]),
        classify: Some(classify_exit),
    },
    CliSpec {
        id: "gemini",
        name: "Gemini CLI",
        binaries: &["gemini.exe", "gemini.cmd", "gemini"],
        status_args: None,
        classify: None,
    },
    CliSpec {
        id: "opencode",
        name: "OpenCode",
        binaries: &["opencode.exe", "opencode.cmd", "opencode"],
        status_args: None,
        classify: None,
    },
    CliSpec {
        id: "aider",
        name: "Aider",
        binaries: &["aider.exe", "aider.cmd", "aider"],
        status_args: None,
        classify: None,
    },
];

const SAFE_ENV_KEYS: &[&str] = &[
    "SYSTEMROOT",
    "WINDIR",
    "COMSPEC",
    "USERPROFILE",
    "HOME",
    "HOMEDRIVE",
    "HOMEPATH",
    "APPDATA",
    "LOCALAPPDATA",
    "PROGRAMDATA",
    "PROGRAMFILES",
    "PATH",
    "PATHEXT",
    "TEMP",
    "TMP",
    "CLAUDE_CONFIG_DIR",
];

pub(crate) fn classify_codex(exit_code: Option<i32>, text: &str) -> &'static str {
    let lower = text.to_ascii_lowercase();
    if exit_code != Some(0) || lower.contains("not logged in") {
        return "signed-out";
    }
    if lower.contains("chatgpt") {
        return "signed-in";
    }
    if lower.contains("api key") {
        return "api-key-only";
    }
    "installed"
}

pub(crate) fn classify_claude(exit_code: Option<i32>, text: &str) -> &'static str {
    if exit_code != Some(0) {
        return "signed-out";
    }
    let (Some(start), Some(end)) = (text.find('{'), text.rfind('}')) else {
        return "installed";
    };
    if end <= start {
        return "installed";
    }
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text[start..=end]) else {
        return "installed";
    };
    match parsed.get("loggedIn").and_then(|v| v.as_bool()) {
        Some(true) => "signed-in",
        Some(false) => "signed-out",
        None => "installed",
    }
}

pub(crate) fn classify_exit(exit_code: Option<i32>, _text: &str) -> &'static str {
    if exit_code == Some(0) {
        "signed-in"
    } else {
        "signed-out"
    }
}

fn port_open(port: u16, timeout_ms: u64) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok()
}

pub(crate) fn find_in_dirs(dirs: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    for dir in dirs {
        if !dir.is_absolute() {
            continue;
        }
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn path_dirs() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|raw| {
            std::env::split_paths(&raw)
                .filter(|p| p.is_absolute())
                .collect()
        })
        .unwrap_or_default()
}

fn probe_cli_status(
    exe: &Path,
    args: &[&str],
    classify: fn(Option<i32>, &str) -> &'static str,
    timeout: Duration,
) -> &'static str {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .env_clear();
    for key in SAFE_ENV_KEYS {
        if let Some(val) = std::env::var_os(key) {
            cmd.env(key, val);
        }
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        let home_path = PathBuf::from(home);
        if home_path.is_dir() {
            cmd.current_dir(home_path);
        }
    }
    let Ok(mut child) = cmd.spawn() else {
        return "installed";
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(out) = stdout {
            let _ = out.take(MAX_STATUS_BYTES as u64).read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(err) = stderr {
            let _ = err.take(MAX_STATUS_BYTES as u64).read_to_end(&mut buf);
        }
        buf
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return "installed";
            }
        }
    };
    let mut combined = out_handle.join().unwrap_or_default();
    let err_bytes = err_handle.join().unwrap_or_default();
    if !err_bytes.is_empty() && combined.len() < MAX_STATUS_BYTES {
        combined.push(b'\n');
        combined.extend_from_slice(&err_bytes);
        combined.truncate(MAX_STATUS_BYTES);
    }
    let text = String::from_utf8_lossy(&combined);
    classify(status.and_then(|s| s.code()), &text)
}

#[tauri::command]
pub fn detect_local_agents() -> Vec<DetectedAgent> {
    let mut found = Vec::new();
    for (id, name, port, endpoint) in LOCAL_SERVERS {
        if port_open(*port, 200) {
            found.push(DetectedAgent {
                id: (*id).to_string(),
                name: (*name).to_string(),
                kind: "server",
                endpoint: Some((*endpoint).to_string()),
                path: None,
                status: "active",
            });
        }
    }
    let dirs = path_dirs();
    let located: Vec<(&CliSpec, PathBuf)> = AGENT_CLIS
        .iter()
        .filter_map(|spec| find_in_dirs(&dirs, spec.binaries).map(|path| (spec, path)))
        .collect();

    let handles: Vec<_> = located
        .into_iter()
        .map(|(spec, path)| {
            std::thread::spawn(move || {
                let status = match (spec.status_args, spec.classify) {
                    (Some(args), Some(classify)) => {
                        probe_cli_status(&path, args, classify, STATUS_TIMEOUT)
                    }
                    _ => "installed",
                };
                DetectedAgent {
                    id: spec.id.to_string(),
                    name: spec.name.to_string(),
                    kind: "cli",
                    endpoint: None,
                    path: Some(path.to_string_lossy().to_string()),
                    status,
                }
            })
        })
        .collect();

    for handle in handles {
        if let Ok(agent) = handle.join() {
            found.push(agent);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_binary_in_absolute_directories_only() {
        let dir = std::env::temp_dir().join(format!("aresdive-agent-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("codex.exe");
        std::fs::write(&fake, b"").unwrap();

        let located = find_in_dirs(&[PathBuf::from("relative_dir"), dir.clone()], &["codex.exe", "codex"]);
        assert_eq!(located.as_deref(), Some(fake.as_path()));
        assert!(find_in_dirs(&[dir.clone()], &["nonexistent.exe"]).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn classifiers_reduce_cli_output_to_safe_categories() {
        assert_eq!(
            classify_codex(Some(0), "Logged in using ChatGPT as secret@example.com"),
            "signed-in"
        );
        assert_eq!(
            classify_codex(Some(0), "Logged in using an API key sk-12345"),
            "api-key-only"
        );
        assert_eq!(classify_codex(Some(0), "Not logged in"), "signed-out");
        assert_eq!(classify_codex(Some(1), "Logged in using ChatGPT"), "signed-out");

        assert_eq!(
            classify_claude(Some(0), r#"{"loggedIn": true, "email": "user@example.com"}"#),
            "signed-in"
        );
        assert_eq!(
            classify_claude(Some(0), r#"warning...\n{"loggedIn": false}"#),
            "signed-out"
        );
        assert_eq!(classify_claude(Some(1), r#"{"loggedIn": true}"#), "signed-out");
        assert_eq!(classify_claude(Some(0), "not json"), "installed");

        assert_eq!(classify_exit(Some(0), "ok"), "signed-in");
        assert_eq!(classify_exit(Some(1), ""), "signed-out");
    }

    #[test]
    fn detect_local_agents_returns_only_valid_entries() {
        let agents = detect_local_agents();
        for agent in agents {
            assert!(matches!(agent.kind, "server" | "cli"));
            assert!(matches!(
                agent.status,
                "active" | "signed-in" | "api-key-only" | "signed-out" | "installed"
            ));
            if agent.kind == "server" {
                assert!(agent
                    .endpoint
                    .as_deref()
                    .is_some_and(|u| u.starts_with("http://127.0.0.1:")));
            } else {
                assert!(agent.path.is_some());
            }
        }
    }
}
