use crate::dictate::{self, SafeApp};

enum Destination {
    App(SafeApp),
    Web(tauri::Url),
}

fn parse(line: &str) -> Option<Destination> {
    let (verb, raw) = line.split_once(' ')?;
    let name: String = serde_json::from_str(raw).ok()?;
    match verb {
        "open_app" => Some(Destination::App(
            match name.trim().to_lowercase().as_str() {
                "bloc de notas" | "notepad" => SafeApp::Notepad,
                "calculadora" | "calculator" => SafeApp::Calculator,
                "explorador" | "explorador de archivos" | "file explorer" => SafeApp::Explorer,
                "navegador" | "browser" => SafeApp::Browser,
                _ => return None,
            },
        )),
        "open_url"
            if !name.contains(['\\', '"'])
                && !name.chars().any(char::is_whitespace)
                && !name.chars().any(char::is_control) =>
        {
            let url = tauri::Url::parse(&name).ok()?;
            (matches!(url.scheme(), "https" | "http")
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
                && name.contains("://"))
            .then_some(Destination::Web(url))
        }
        _ => None,
    }
}

pub fn is_launch(line: &str) -> bool {
    parse(line).is_some()
}

pub fn launch(line: &str) -> Result<(), &'static str> {
    match parse(line).ok_or("Destino no permitido.")? {
        Destination::App(app) => dictate::launch_safe_app(app).map(|_| ()),
        Destination::Web(url) => dictate::open_web_url(url.as_str()),
    }
    .map_err(|_| "Windows no pudo abrir el destino.")
}

#[test]
fn desktop_launch_policy() {
    assert!(is_launch(r#"open_app "Bloc de notas""#));
    assert!(is_launch(r#"open_url "https://www.youtube.com""#));
    for bad in [
        r#"open_app "cmd.exe""#,
        r#"open_url "file:///C:/temp""#,
        r#"open_url "https://x@y.com""#,
        r#"open_app "notepad" foo"#,
    ] {
        assert!(!is_launch(bad));
    }
}
