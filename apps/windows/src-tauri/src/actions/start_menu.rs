// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Resolve trusted Start Menu shortcuts once. Model input is only an index key.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        System::Com::*,
        UI::Shell::{IShellLinkW, ShellLink},
    },
};

fn blocked(value: &str) -> bool {
    let value = value.to_lowercase();
    if matches!(
        value.as_str(),
        "wt" | "reg"
            | "sh"
            | "csh"
            | "zsh"
            | "ksh"
            | "fish"
            | "java"
            | "javaw"
            | "csi"
            | "fsi"
            | "dotnet"
            | "msbuild"
            | "hh"
            | "conhost"
            | "cdb"
            | "windbg"
            | "control"
            | "mmc"
            | "wmic"
            | "regini"
            | "odbcconf"
            | "forfiles"
            | "installutil"
            | "iexpress"
    ) {
        return true;
    }
    [
        "cmd",
        "powershell",
        "pwsh",
        "terminal",
        "wscript",
        "cscript",
        "mshta",
        "regedit",
        "regedt32",
        "rundll32",
        "regsvr32",
        "msiexec",
        "install",
        "setup",
        "unins",
        "python",
        "node",
        "ruby",
        "perl",
        "bash",
        "wsl",
        "script",
        "command prompt",
        "símbolo del sistema",
    ]
    .iter()
    .any(|s| value.contains(s))
}

fn shortcut(path: &Path) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStrExt;
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        file.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;
        let mut args = [0u16; 4096];
        link.GetArguments(&mut args).ok()?;
        if args[0] != 0 {
            return None;
        } // Do not forward hidden shortcut arguments.
        let mut target = [0u16; 32768];
        link.GetPath(&mut target, std::ptr::null_mut(), 0).ok()?;
        let target = PathBuf::from(String::from_utf16_lossy(
            &target[..target.iter().position(|c| *c == 0)?],
        ));
        let target = target.canonicalize().ok()?;
        if target.extension()?.to_str()?.to_lowercase() != "exe"
            || !target.is_file()
            || blocked(target.file_stem()?.to_str()?)
        {
            return None;
        }
        Some(target)
    }
}

fn scan(dir: &Path, depth: usize, index: &mut BTreeMap<String, Option<PathBuf>>) {
    use std::os::windows::fs::MetadataExt;
    if depth > 12 {
        return;
    }
    let Ok(entries) = dir.read_dir() else {
        return;
    };
    for entry in entries.flatten().take(4096) {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_attributes() & 0x400 != 0 {
            continue;
        }
        if meta.is_dir() {
            scan(&path, depth + 1, index);
            continue;
        }
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_none_or(|s| !s.eq_ignore_ascii_case("lnk"))
        {
            continue;
        }
        let Some(name) = path
            .file_stem()
            .and_then(|n| n.to_str())
            .map(|s| s.to_lowercase())
        else {
            continue;
        };
        if blocked(&name) {
            continue;
        }
        let Some(target) = shortcut(&path) else {
            continue;
        };
        index
            .entry(name)
            .and_modify(|old| {
                if old.as_ref() != Some(&target) {
                    *old = None;
                }
            })
            .or_insert(Some(target));
    }
}

static INDEX: Mutex<Option<BTreeMap<String, Option<PathBuf>>>> = Mutex::new(None);

fn build_index() -> BTreeMap<String, Option<PathBuf>> {
    let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let mut index = BTreeMap::new();
    for (env, relative) in [
        ("APPDATA", "Microsoft/Windows/Start Menu/Programs"),
        ("ProgramData", "Microsoft/Windows/Start Menu/Programs"),
    ] {
        if let Some(root) = std::env::var_os(env) {
            scan(&PathBuf::from(root).join(relative), 0, &mut index);
        }
    }
    if initialized {
        unsafe {
            CoUninitialize();
        }
    }
    index
}

fn with_index<T>(refresh: bool, f: impl FnOnce(&BTreeMap<String, Option<PathBuf>>) -> T) -> T {
    let mut guard = INDEX.lock().unwrap_or_else(|e| e.into_inner());
    if refresh || guard.is_none() {
        *guard = Some(build_index());
    }
    f(guard.as_ref().expect("start menu index initialized"))
}

pub(crate) fn search_in_index(
    index: &BTreeMap<String, Option<PathBuf>>,
    query: &str,
    limit: usize,
) -> Vec<String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() || limit == 0 || q.contains(['/', '\\', ':']) || blocked(&q) {
        return Vec::new();
    }
    index
        .iter()
        .filter_map(|(name, target)| {
            // Skip ambiguous duplicates (None) and blocked entries; never expose raw paths.
            if target.is_none() || blocked(name) {
                return None;
            }
            name.contains(&q).then(|| name.clone())
        })
        .take(limit)
        .collect()
}

pub(crate) fn search(query: &str, refresh: bool, limit: usize) -> Vec<String> {
    if query.contains(['/', '\\', ':']) || blocked(query) {
        return Vec::new();
    }
    with_index(refresh, |index| search_in_index(index, query, limit))
}

pub(crate) fn lookup(name: &str) -> Option<PathBuf> {
    if name.contains(['/', '\\', ':']) || blocked(name) {
        return None;
    }
    let key = name.trim().to_lowercase();
    with_index(false, |index| index.get(&key).cloned().flatten())
}

pub(crate) fn launch(
    path: &Path,
    cancelled: impl Fn() -> bool,
) -> Result<crate::executor::Target, &'static str> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let old = unsafe { GetForegroundWindow() };
    if cancelled() {
        return Err("Apertura cancelada.");
    }
    // The path came from the index, never from a model-provided filesystem path.
    std::process::Command::new(path)
        .spawn()
        .map_err(|_| "No se pudo abrir la app del menú Inicio.")?;
    let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while std::time::Instant::now() < until {
        if cancelled() {
            return Err("Apertura cancelada.");
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd == old || hwnd.0.is_null() {
            continue;
        }
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if !same_process_path(pid, path) {
            continue;
        }
        if let Ok(target) = crate::executor::Target::bind(hwnd.0 as isize, pid) {
            target.verify()?;
            return Ok(target);
        }
    }
    Err("No se identificó una ventana de la aplicación indexada.")
}

fn same_process_path(pid: u32, path: &Path) -> bool {
    use windows::{
        core::PWSTR,
        Win32::{
            Foundation::CloseHandle,
            System::Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
    };
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut buffer = [0u16; 32768];
        let mut len = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        ok && PathBuf::from(String::from_utf16_lossy(&buffer[..len as usize]))
            .canonicalize()
            .is_ok_and(|p| p == path)
    }
}

#[test]
fn search_filters_blocked_and_ambiguous_entries() {
    let mut index = BTreeMap::new();
    index.insert("calculadora plus".into(), Some(PathBuf::from(r"C:\Apps\calcplus.exe")));
    index.insert("calculadora dup".into(), None);
    index.insert("calendario".into(), Some(PathBuf::from(r"C:\Apps\calendar.exe")));
    index.insert("cmd".into(), Some(PathBuf::from(r"C:\Windows\System32\cmd.exe")));
    let found = search_in_index(&index, "cal", 10);
    assert_eq!(found, vec!["calculadora plus", "calendario"]);
    assert!(search_in_index(&index, "cmd", 10).is_empty());
    assert!(search_in_index(&index, r"C:\Apps", 10).is_empty());
    assert_eq!(search_in_index(&index, "cal", 1).len(), 1);
}

#[test]
fn rejects_system_tools_and_model_paths() {
    for name in [
        "cmd",
        "Windows PowerShell",
        "Terminal",
        "regedit",
        "setup",
        "wt",
        "javaw",
        "msbuild",
        "C:\\apps\\safe.exe",
        "../safe",
    ] {
        assert!(lookup(name).is_none());
    }
}

#[test]
fn indexes_shortcut_target_and_rejects_hidden_arguments() {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::w;
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
    }
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe {
                CoUninitialize();
            }
        }
    }
    let _com = Com;
    let dir = std::env::temp_dir().join(format!("ares-index-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("viewer.exe");
    std::fs::write(&target, b"fixture; never executed").unwrap();
    let save = |name: &str, arguments: bool| {
        let path = dir.join(name);
        let wide: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
        let dest: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(PCWSTR(wide.as_ptr())).unwrap();
            if arguments {
                link.SetArguments(w!("--hidden-command")).unwrap();
            }
            let file: IPersistFile = link.cast().unwrap();
            file.Save(PCWSTR(dest.as_ptr()), true).unwrap();
        }
        path
    };
    let good = save("Viewer.lnk", false);
    let bad = save("With arguments.lnk", true);
    assert_eq!(shortcut(&good), Some(target.canonicalize().unwrap()));
    assert!(shortcut(&bad).is_none());
    let mut index = BTreeMap::new();
    scan(&dir, 0, &mut index);
    assert_eq!(index["viewer"], Some(target.canonicalize().unwrap()));
    assert!(!index.contains_key("with arguments"));
    for path in [good, bad, target] {
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}
