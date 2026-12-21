//! Read-only detection of locally running model servers and installed agent CLIs.
//! Never executes shell commands or spawns external binaries.
use serde::Serialize;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DetectedAgent {
    pub id: String,
    pub name: String,
    pub kind: &'static str, // "server" | "cli"
    pub endpoint: Option<String>,
    pub path: Option<String>,
    pub status: &'static str, // "active" | "installed"
}

const LOCAL_SERVERS: &[(&str, &str, u16, &str)] = &[
    ("ollama", "Ollama", 11434, "http://127.0.0.1:11434"),
    ("lm-studio", "LM Studio", 1234, "http://127.0.0.1:1234/v1"),
    ("vllm", "vLLM", 8000, "http://127.0.0.1:8000/v1"),
    ("llama-cpp", "llama.cpp", 8080, "http://127.0.0.1:8080/v1"),
];

const AGENT_CLIS: &[(&str, &str, &[&str])] = &[
    ("ollama-cli", "Ollama CLI", &["ollama.exe", "ollama"]),
    ("codex", "Codex CLI", &["codex.exe", "codex.cmd", "codex"]),
    ("claude", "Claude Code", &["claude.exe", "claude.cmd", "claude"]),
    ("gemini", "Gemini CLI", &["gemini.exe", "gemini.cmd", "gemini"]),
    ("opencode", "OpenCode", &["opencode.exe", "opencode.cmd", "opencode"]),
    ("aider", "Aider", &["aider.exe", "aider.cmd", "aider"]),
];

fn port_open(port: u16, timeout_ms: u64) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok()
}

pub(crate) fn find_in_dirs(dirs: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    for dir in dirs {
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
        .map(|raw| std::env::split_paths(&raw).collect())
        .unwrap_or_default()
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
    for (id, name, binaries) in AGENT_CLIS {
        if let Some(path) = find_in_dirs(&dirs, binaries) {
            found.push(DetectedAgent {
                id: (*id).to_string(),
                name: (*name).to_string(),
                kind: "cli",
                endpoint: None,
                path: Some(path.to_string_lossy().to_string()),
                status: "installed",
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_binary_in_provided_directories_without_spawning() {
        let dir = std::env::temp_dir().join(format!("aresdive-agent-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("codex.exe");
        std::fs::write(&fake, b"").unwrap();

        let located = find_in_dirs(&[dir.clone()], &["codex.exe", "codex"]);
        assert_eq!(located.as_deref(), Some(fake.as_path()));
        assert!(find_in_dirs(&[dir.clone()], &["nonexistent.exe"]).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detect_local_agents_returns_only_valid_entries() {
        let agents = detect_local_agents();
        for agent in agents {
            assert!(matches!(agent.kind, "server" | "cli"));
            assert!(matches!(agent.status, "active" | "installed"));
            if agent.kind == "server" {
                assert!(agent.endpoint.as_deref().is_some_and(|u| u.starts_with("http://127.0.0.1:")));
            } else {
                assert!(agent.path.is_some());
            }
        }
    }
}
