// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Opt-in local file index (`find_files` / `read_file` by opaque ID only).
//! Disabled by default until the user adds allowed folders in Settings -> Privacy.
use crate::observe;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};

const MAX_DEPTH: usize = 6;
const MAX_VISITED: usize = 5_000;
const MAX_READ_BYTES: usize = 65_536;
const MAX_CONTENT_CHARS: usize = 7_000;
const MAX_FILE_RESULTS: usize = 25;

static FILE_INDEX: Mutex<BTreeMap<String, PathBuf>> = Mutex::new(BTreeMap::new());
static NEXT_FILE_ID: AtomicU64 = AtomicU64::new(1);

const EXCLUDED_DIRS: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    ".git",
    "node_modules",
    "1password",
    "bitwarden",
    "keepass",
    "lastpass",
    "dashlane",
    "keychains",
    "credentials",
];

const EXCLUDED_BROWSER_SEGMENTS: &[(&str, &str)] = &[
    ("chrome", "user data"),
    ("edge", "user data"),
    ("brave-browser", "user data"),
    ("firefox", "profiles"),
    ("thunderbird", "profiles"),
];

const EXCLUDED_EXTENSIONS: &[&str] = &[
    "pem", "key", "pfx", "p12", "crt", "cer", "der", "kdbx", "kdb", "jks", "keystore", "sqlite",
    "db", "exe", "dll", "bat", "cmd", "ps1", "msi", "vbs", "js.map",
];

const ALLOWED_TEXT_EXTENSIONS: &[&str] = &[
    "txt", "md", "csv", "json", "toml", "yaml", "yml", "log", "html", "htm", "xml", "svg", "rs",
    "py", "js", "ts", "tsx", "jsx", "css", "ini", "cfg", "sql",
];

const EXCLUDED_NAME_SUBSTRINGS: &[&str] = &[
    "credential",
    "secret",
    "password",
    "contrasena",
    "contraseña",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
    "master.key",
    "key4.db",
    "logins.json",
    "wallet",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct FileMatch {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub size_bytes: u64,
}

pub(crate) fn valid_file_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix('f') else {
        return false;
    };
    !rest.is_empty() && !rest.starts_with('0') && rest.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn valid_indexed_folder(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 500
        || trimmed.chars().any(|c| c.is_control() || c == '\0')
    {
        return false;
    }
    let path = Path::new(trimmed);
    let mut non_root_parts = 0usize;
    let mut has_root = false;
    for comp in path.components() {
        match comp {
            Component::Prefix(_) | Component::RootDir => has_root = true,
            Component::Normal(_) => non_root_parts += 1,
            Component::ParentDir => return false,
            Component::CurDir => {}
        }
    }
    if !has_root || non_root_parts == 0 {
        return false;
    }
    let low = trimmed.to_ascii_lowercase().replace('/', "\\");
    !matches!(
        low.trim_end_matches('\\'),
        "c:\\windows"
            | "c:\\program files"
            | "c:\\program files (x86)"
            | "c:\\programdata"
            | "c:\\users"
    )
}

pub(crate) fn is_excluded_path(path: &Path) -> bool {
    let parts: Vec<String> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(os) => os.to_str().map(|s| s.to_ascii_lowercase()),
            _ => None,
        })
        .collect();
    for part in &parts {
        if EXCLUDED_DIRS.iter().any(|d| part == d) {
            return true;
        }
    }
    for (parent_tok, child_tok) in EXCLUDED_BROWSER_SEGMENTS {
        if parts.iter().any(|p| p.contains(parent_tok))
            && parts.iter().any(|p| p == child_tok)
        {
            return true;
        }
    }
    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
        let low = name.to_ascii_lowercase();
        if low == ".env" || low.starts_with(".env.") || low.ends_with(".env") {
            return true;
        }
        if EXCLUDED_NAME_SUBSTRINGS.iter().any(|s| low.contains(s)) {
            return true;
        }
    }
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        let low_ext = ext.to_ascii_lowercase();
        if EXCLUDED_EXTENSIONS.iter().any(|e| low_ext == *e) {
            return true;
        }
    }
    false
}

fn is_allowed_text_file(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            let low = ext.to_ascii_lowercase();
            ALLOWED_TEXT_EXTENSIONS.iter().any(|a| low == *a)
        })
}

fn canonical_roots(folders: &[String]) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for raw in folders {
        if !valid_indexed_folder(raw) {
            continue;
        }
        let path = Path::new(raw.trim());
        let Ok(meta) = fs::symlink_metadata(path) else {
            continue;
        };
        if (meta.file_attributes() & 0x400) != 0 || !meta.is_dir() {
            continue;
        }
        let Ok(canon) = path.canonicalize() else {
            continue;
        };
        if !is_excluded_path(&canon) && !roots.contains(&canon) {
            roots.push(canon);
        }
    }
    roots
}

fn register_file_id(index: &mut BTreeMap<String, PathBuf>, canon_path: PathBuf) -> String {
    if let Some((existing_id, _)) = index.iter().find(|(_, p)| *p == &canon_path) {
        return existing_id.clone();
    }
    let id = format!("f{}", NEXT_FILE_ID.fetch_add(1, Ordering::Relaxed));
    index.insert(id.clone(), canon_path);
    id
}

fn walk_folder(
    root: &Path,
    dir: &Path,
    query_lower: &str,
    depth: usize,
    visited: &mut usize,
    index: &mut BTreeMap<String, PathBuf>,
    out: &mut Vec<FileMatch>,
    limit: usize,
) {
    if depth > MAX_DEPTH || *visited >= MAX_VISITED || out.len() >= limit {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if *visited >= MAX_VISITED || out.len() >= limit {
            break;
        }
        *visited += 1;
        let path = entry.path();
        if is_excluded_path(&path) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        // Never follow symlinks or directory junctions.
        if (meta.file_attributes() & 0x400) != 0 {
            continue;
        }
        if meta.is_dir() {
            walk_folder(root, &path, query_lower, depth + 1, visited, index, out, limit);
            continue;
        }
        if !meta.is_file() || !is_allowed_text_file(&path) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !query_lower.is_empty() && !name.to_lowercase().contains(query_lower) {
            continue;
        }
        let Ok(canon) = path.canonicalize() else {
            continue;
        };
        if !canon.starts_with(root) || is_excluded_path(&canon) {
            continue;
        }
        let folder_label = root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("carpeta")
            .to_string();
        let id = register_file_id(index, canon);
        out.push(FileMatch {
            id,
            name: observe::sanitize_element_name(name),
            folder: observe::sanitize_element_name(&folder_label),
            size_bytes: meta.len(),
        });
    }
}

pub(crate) fn find_files(folders: &[String], query: &str, max_chars: usize) -> String {
    let roots = canonical_roots(folders);
    if roots.is_empty() {
        return serde_json::json!({
            "kind": "files",
            "untrusted_data": true,
            "enabled": false,
            "truncated": false,
            "message": "Índice de archivos desactivado. Añade carpetas permitidas en Ajustes → Privacidad.",
            "items": [],
        })
        .to_string();
    }
    let query_lower = query.trim().to_lowercase();
    let mut visited = 0usize;
    let mut matches = Vec::new();
    {
        let mut index = FILE_INDEX.lock().unwrap_or_else(|e| e.into_inner());
        for root in &roots {
            walk_folder(
                root,
                root,
                &query_lower,
                0,
                &mut visited,
                &mut index,
                &mut matches,
                MAX_FILE_RESULTS,
            );
            if matches.len() >= MAX_FILE_RESULTS {
                break;
            }
        }
    }
    super::fit_budget_json(&matches, "files", max_chars)
}

fn sanitize_content_lines(raw: &str, max_chars: usize) -> (String, bool) {
    let mut out = String::with_capacity(raw.len().min(max_chars));
    let mut truncated = false;
    for line in raw.lines() {
        let sanitized = observe::sanitize_element_name(line);
        let needed = sanitized.chars().count() + usize::from(!out.is_empty());
        if out.chars().count() + needed > max_chars {
            truncated = true;
            break;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&sanitized);
    }
    if raw.chars().count() > max_chars {
        truncated = true;
    }
    (out, truncated)
}

pub(crate) fn read_file_by_id(folders: &[String], id: &str) -> Result<String, String> {
    if !valid_file_id(id) {
        return Err("ID de archivo inválido. Usa el identificador devuelto por find_files.".into());
    }
    let roots = canonical_roots(folders);
    if roots.is_empty() {
        return Err("El índice de archivos está desactivado.".into());
    }
    let path = {
        let index = FILE_INDEX.lock().unwrap_or_else(|e| e.into_inner());
        index
            .get(id)
            .cloned()
            .ok_or_else(|| "ID de archivo desconocido. Ejecuta find_files primero.".to_string())?
    };
    let meta = fs::symlink_metadata(&path)
        .map_err(|_| "El archivo ya no está disponible.".to_string())?;
    if (meta.file_attributes() & 0x400) != 0 || !meta.is_file() {
        return Err("No se permiten enlaces simbólicos ni directorios.".into());
    }
    let canon = path
        .canonicalize()
        .map_err(|_| "No se pudo verificar la ruta del archivo.".to_string())?;
    if !roots.iter().any(|r| canon.starts_with(r)) {
        return Err("El archivo ya no pertenece a las carpetas permitidas.".into());
    }
    if is_excluded_path(&canon) || !is_allowed_text_file(&canon) {
        return Err("Tipo de archivo excluido por seguridad.".into());
    }
    let file = fs::File::open(&canon).map_err(|_| "No se pudo abrir el archivo.".to_string())?;
    let mut buf = Vec::with_capacity(MAX_READ_BYTES.min(meta.len() as usize));
    file.take(MAX_READ_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|_| "No se pudo leer el archivo.".to_string())?;
    let size_truncated = buf.len() > MAX_READ_BYTES;
    if size_truncated {
        buf.truncate(MAX_READ_BYTES);
    }
    if buf.contains(&0) {
        return Err("El archivo parece binario y no se enviará al modelo.".into());
    }
    let text = String::from_utf8_lossy(&buf);
    let (content, line_truncated) = sanitize_content_lines(&text, MAX_CONTENT_CHARS);
    let name = canon
        .file_name()
        .and_then(|s| s.to_str())
        .map(observe::sanitize_element_name)
        .unwrap_or_else(|| "archivo".into());
    Ok(serde_json::json!({
        "kind": "file_content",
        "untrusted_data": true,
        "id": id,
        "name": name,
        "truncated": size_truncated || line_truncated,
        "content": content,
    })
    .to_string())
}

#[tauri::command]
pub(crate) fn clear_file_index() -> usize {
    let mut index = FILE_INDEX.lock().unwrap_or_else(|e| e.into_inner());
    let removed = index.len();
    index.clear();
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_secrets_ssh_browsers_and_password_managers() {
        for bad in [
            r"C:\Users\demo\.env",
            r"C:\Users\demo\app\.env.local",
            r"C:\Users\demo\.ssh\id_rsa",
            r"C:\Users\demo\cert.pem",
            r"C:\Users\demo\vault.kdbx",
            r"C:\Users\demo\AppData\Local\Google\Chrome\User Data\Default\History",
            r"C:\Users\demo\AppData\Roaming\Mozilla\Firefox\Profiles\abc\logins.json",
            r"C:\Users\demo\KeePass\passwords.txt",
            r"C:\Users\demo\docs\secret_notes.md",
        ] {
            assert!(is_excluded_path(Path::new(bad)), "debió excluirse: {bad}");
        }
        assert!(!is_excluded_path(Path::new(r"C:\Users\demo\Documents\mi_cv.md")));
        assert!(valid_file_id("f1"));
        assert!(valid_file_id("f42"));
        assert!(!valid_file_id("f0"));
        assert!(!valid_file_id(r"C:\Users\demo\cv.md"));
        assert!(!valid_file_id("../secret"));
        assert!(!valid_indexed_folder(r"C:\"));
        assert!(!valid_indexed_folder(r"C:\Windows"));
        assert!(!valid_indexed_folder(r"C:\Users\demo\..\Windows"));
        assert!(valid_indexed_folder(r"C:\Users\demo\Documents"));
    }

    #[test]
    fn find_and_read_respect_allowed_folders_and_exclusions() {
        let dir = std::env::temp_dir().join(format!("ares-files-phase3-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cv = dir.join("mi_cv.md");
        let env_file = dir.join(".env");
        let pem_file = dir.join("private.pem");
        fs::write(&cv, "Hola correo@example.com token sk-1234567890abcdef").unwrap();
        fs::write(&env_file, "API_KEY=nope").unwrap();
        fs::write(&pem_file, "PRIVATE KEY").unwrap();

        let root_str = dir.to_string_lossy().to_string();
        // Disabled when no folders configured
        let disabled: serde_json::Value =
            serde_json::from_str(&find_files(&[], "cv", 4000)).unwrap();
        assert_eq!(disabled["enabled"], false);
        assert!(disabled["items"].as_array().unwrap().is_empty());

        // Enabled for allowed folder: finds mi_cv.md, skips .env and .pem, never leaks path
        let raw_list = find_files(&[root_str.clone()], "", 4000);
        assert!(!raw_list.contains(&root_str));
        let listed: serde_json::Value = serde_json::from_str(&raw_list).unwrap();
        let items = listed["items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["name"], "mi_cv.md");
        let file_id = items[0]["id"].as_str().unwrap();

        // Reading by ID returns sanitized untrusted content
        let read_raw = read_file_by_id(&[root_str], file_id).unwrap();
        let read_val: serde_json::Value = serde_json::from_str(&read_raw).unwrap();
        assert_eq!(read_val["untrusted_data"], true);
        let content = read_val["content"].as_str().unwrap();
        assert!(!content.contains("correo@example.com"));
        assert!(!content.contains("sk-1234567890abcdef"));
        assert!(content.contains("[correo]"));
        assert!(content.contains("[token]"));

        // Removing folder immediately blocks further reads by old ID
        assert!(read_file_by_id(&[], file_id).is_err());
        assert!(read_file_by_id(&[dir.to_string_lossy().to_string()], r"C:\Windows\win.ini").is_err());

        clear_file_index();
        assert!(read_file_by_id(&[dir.to_string_lossy().to_string()], file_id).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
