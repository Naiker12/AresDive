// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Safe Start Menu app lookup reusing `crate::start_menu` without exposing filesystem paths.
use serde::Serialize;

const BUILTIN_APPS: [(&str, &[&str]); 4] = [
    ("Bloc de notas", &["bloc de notas", "notepad"]),
    ("Calculadora", &["calculadora", "calculator", "calc"]),
    (
        "Explorador",
        &["explorador", "explorador de archivos", "file explorer", "explorer"],
    ),
    ("Navegador", &["navegador", "browser", "web"]),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct AppMatch {
    pub name: String,
    pub source: &'static str,
}

pub(crate) fn find_apps(query: &str, refresh: bool, limit: usize) -> Vec<AppMatch> {
    let q = query.trim().to_lowercase();
    if q.is_empty() || limit == 0 || q.contains(['/', '\\', ':']) {
        return Vec::new();
    }
    let mut matches = Vec::new();
    for (display, aliases) in BUILTIN_APPS {
        if aliases.iter().any(|alias| alias.contains(&q) || q.contains(alias)) {
            matches.push(AppMatch {
                name: display.to_string(),
                source: "builtin",
            });
            if matches.len() >= limit {
                return matches;
            }
        }
    }
    let remaining = limit - matches.len();
    for name in crate::start_menu::search(&q, refresh, remaining) {
        if matches.iter().any(|m| m.name.eq_ignore_ascii_case(&name)) {
            continue;
        }
        matches.push(AppMatch {
            name,
            source: "start_menu",
        });
        if matches.len() >= limit {
            break;
        }
    }
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_builtin_aliases_and_rejects_paths() {
        let calc = find_apps("calc", false, 5);
        assert!(calc.iter().any(|m| m.name == "Calculadora" && m.source == "builtin"));
        assert!(find_apps(r"C:\Windows\notepad.exe", false, 5).is_empty());
        assert!(find_apps("../secret", false, 5).is_empty());
        assert!(find_apps("   ", false, 5).is_empty());
    }
}
