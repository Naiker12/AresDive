// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Phase 1 ContextService: local index for visible windows and Start Menu apps.
//! Bounded response size (~2,000 tokens / 8,000 chars) so context stays small and safe.
pub(crate) mod apps;
pub(crate) mod files;
pub(crate) mod memory;
pub(crate) mod windows;

use crate::executor::Target;
use serde::Serialize;
use tauri::Runtime;

pub(crate) const MAX_CONTEXT_CHARS: usize = 8_000;
const MAX_APPS: usize = 20;
const MAX_WINDOWS: usize = 30;

pub(crate) enum FocusOutcome {
    AlreadyFocused(String),
    Focused(Target),
}

pub(crate) fn is_query_command(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed == "list_windows"
        || parse_string_command(trimmed, "find_app").is_some()
        || parse_string_command(trimmed, "find_files").is_some()
}

pub(crate) fn is_read_file_command(line: &str) -> bool {
    parse_string_command(line.trim(), "read_file").is_some_and(|id| files::valid_file_id(&id))
}

pub(crate) fn is_memory_command(line: &str) -> bool {
    let trimmed = line.trim();
    parse_string_command(trimmed, "remember").is_some()
        || parse_string_command(trimmed, "forget").is_some()
}

pub(crate) fn is_focus_command(line: &str) -> bool {
    parse_string_command(line.trim(), "focus_window").is_some()
}

pub(crate) fn is_context_command(line: &str) -> bool {
    is_query_command(line)
        || is_focus_command(line)
        || is_read_file_command(line)
        || is_memory_command(line)
}

pub(crate) fn parse_string_command(line: &str, verb: &str) -> Option<String> {
    let (head, raw) = line.trim().split_once(' ')?;
    if head != verb {
        return None;
    }
    let decoded: String = serde_json::from_str(raw.trim()).ok()?;
    (!decoded.trim().is_empty()).then_some(decoded)
}

pub(crate) fn fit_budget_json<T: Serialize>(items: &[T], kind: &str, max_chars: usize) -> String {
    let mut count = items.len();
    loop {
        let truncated = count < items.len();
        let payload = serde_json::json!({
            "kind": kind,
            "untrusted_data": true,
            "truncated": truncated,
            "items": &items[..count],
        });
        let serialized = payload.to_string();
        if serialized.chars().count() <= max_chars || count == 0 {
            return serialized;
        }
        count = count.saturating_sub(1);
    }
}

pub(crate) fn execute_query<R: Runtime>(
    app: &tauri::AppHandle<R>,
    line: &str,
) -> Result<String, String> {
    let trimmed = line.trim();
    if trimmed == "list_windows" {
        let prefs = crate::settings::load_preferences(app.clone())?;
        let items = windows::list_visible(&prefs.excluded_apps, MAX_WINDOWS);
        return Ok(fit_budget_json(&items, "windows", MAX_CONTEXT_CHARS));
    }
    if let Some(query) = parse_string_command(trimmed, "find_app") {
        // Refresh when searching so newly installed apps appear without restarting.
        let items = apps::find_apps(&query, true, MAX_APPS);
        return Ok(fit_budget_json(&items, "apps", MAX_CONTEXT_CHARS));
    }
    if let Some(query) = parse_string_command(trimmed, "find_files") {
        let prefs = crate::settings::load_preferences(app.clone())?;
        return Ok(files::find_files(&prefs.indexed_folders, &query, MAX_CONTEXT_CHARS));
    }
    Err("Consulta de contexto no soportada.".into())
}

pub(crate) fn read_file<R: Runtime>(
    app: &tauri::AppHandle<R>,
    line: &str,
) -> Result<String, String> {
    let id = parse_string_command(line, "read_file")
        .ok_or_else(|| "Comando read_file inválido.".to_string())?;
    let prefs = crate::settings::load_preferences(app.clone())?;
    files::read_file_by_id(&prefs.indexed_folders, &id)
}

pub(crate) fn execute_memory<R: Runtime>(
    app: &tauri::AppHandle<R>,
    line: &str,
) -> Result<String, String> {
    if let Some(fact) = parse_string_command(line, "remember") {
        return memory::execute_remember(app, &fact);
    }
    if let Some(query) = parse_string_command(line, "forget") {
        return memory::execute_forget(app, &query);
    }
    Err("Comando de memoria inválido.".into())
}

pub(crate) fn focus_window<R: Runtime>(
    app: &tauri::AppHandle<R>,
    line: &str,
    current_hwnd: Option<isize>,
) -> Result<FocusOutcome, String> {
    let query = parse_string_command(line, "focus_window")
        .ok_or_else(|| "Comando focus_window inválido.".to_string())?;
    let prefs = crate::settings::load_preferences(app.clone())?;
    match windows::focus_match(&query, &prefs.excluded_apps, current_hwnd)? {
        Some(target) => Ok(FocusOutcome::Focused(target)),
        None => Ok(FocusOutcome::AlreadyFocused(
            "Ya estás en esa ventana.".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_phase1_context_commands_strictly() {
        assert!(is_query_command("list_windows"));
        assert!(!is_query_command("list_windows extra"));
        assert!(is_query_command(r#"find_app "calc""#));
        assert!(!is_query_command(r#"find_app """#));
        assert!(!is_query_command("find_app calc"));
        assert!(is_focus_command(r#"focus_window "navegador""#));
        assert!(!is_focus_command(r#"focus_window """#));
        assert!(is_query_command(r#"find_files "cv""#));
        assert!(is_read_file_command(r#"read_file "f1""#));
        assert!(!is_read_file_command(r#"read_file "C:\\Windows\\win.ini""#));
        assert!(!is_read_file_command(r#"read_file "1""#));
        assert!(is_context_command(r#"read_file "f1""#));
        assert!(!is_context_command(r#"read_file "1""#));
        assert!(is_memory_command(r#"remember "Prefiero modo oscuro""#));
        assert!(is_memory_command(r#"forget "modo oscuro""#));
        assert!(is_context_command(r#"remember "nota""#));
    }

    #[test]
    fn fit_budget_truncates_cleanly_to_limit() {
        let items: Vec<String> = (0..50).map(|i| format!("ventana-{i}-{}", "x".repeat(40))).collect();
        let bounded = fit_budget_json(&items, "windows", 300);
        assert!(bounded.chars().count() <= 300);
        let parsed: serde_json::Value = serde_json::from_str(&bounded).unwrap();
        assert_eq!(parsed["truncated"], true);
        assert_eq!(parsed["untrusted_data"], true);
        assert!(parsed["items"].as_array().unwrap().len() < items.len());
    }
}
