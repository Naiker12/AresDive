// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! One writer per Windows user. The file can remain after a crash: only the
//! open handle owns the lock, so no stale PID or lock-file cleanup is needed.
use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use tauri::Manager;

fn acquire(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(path)
}

pub fn reserve(app: &tauri::AppHandle) -> Result<File, String> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    acquire(&dir.join("desktop-control.lock")).map_err(|err| {
        if err.raw_os_error() == Some(32) {
            "Otra tarea de AresDive controla el escritorio. Espera a que termine.".into()
        } else {
            format!("No pude reservar el escritorio. {err}")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_process_cannot_act_until_release() {
        const KEY: &str = "ARESDIVE_CONTROL_TEST_PATH";
        if let Some(path) = std::env::var_os(KEY) {
            assert_eq!(
                acquire(Path::new(&path)).unwrap_err().raw_os_error(),
                Some(32)
            );
            return;
        }
        let path = std::env::temp_dir().join(format!("aresdive-test-{}.lock", std::process::id()));
        let owner = acquire(&path).unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "desktop_control::tests::another_process_cannot_act_until_release",
            ])
            .env(KEY, &path)
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stdout)
        );
        drop(owner);
        drop(acquire(&path).unwrap());
        std::fs::remove_file(path).unwrap();
    }
}
