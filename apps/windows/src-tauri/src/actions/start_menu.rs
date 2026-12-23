//! Resolve trusted Start Menu shortcuts once. Model input is only an index key.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::OnceLock,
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

pub(crate) fn lookup(name: &str) -> Option<PathBuf> {
    static INDEX: OnceLock<BTreeMap<String, Option<PathBuf>>> = OnceLock::new();
    if name.contains(['/', '\\', ':']) || blocked(name) {
        return None;
    }
    INDEX
        .get_or_init(|| {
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
        })
        .get(&name.trim().to_lowercase())
        .cloned()
        .flatten()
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
