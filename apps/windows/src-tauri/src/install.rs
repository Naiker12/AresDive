// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Unified, persistent progress & cancellation state for local model installations.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{Emitter, Manager};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InstallProgress {
    pub id: String,
    pub title: String,
    pub stage: String,
    pub percent: Option<u8>,
    pub bytes_done: Option<u64>,
    pub bytes_total: Option<u64>,
    pub eta_s: Option<u64>,
    pub state: String, // "running" | "done" | "error" | "cancelled"
    pub message: Option<String>,
}

#[derive(Default)]
pub struct InstallState {
    entries: Mutex<HashMap<String, InstallProgress>>,
    cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
    last_emit: Mutex<HashMap<String, Instant>>,
}

impl InstallState {
    pub fn begin(&self, id: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.cancels.lock() {
            map.insert(id.to_string(), flag.clone());
        }
        flag
    }

    pub fn publish<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        progress: InstallProgress,
        force: bool,
    ) {
        let id = progress.id.clone();
        if let Ok(mut entries) = self.entries.lock() {
            entries.insert(id.clone(), progress.clone());
        }
        if !force {
            let now = Instant::now();
            if let Ok(mut last) = self.last_emit.lock() {
                if let Some(prev) = last.get(&id) {
                    if now.duration_since(*prev).as_millis() < 200 {
                        return;
                    }
                }
                last.insert(id.clone(), now);
            }
        }
        if progress.state != "running" {
            if let Ok(mut cancels) = self.cancels.lock() {
                cancels.remove(&id);
            }
        }
        let _ = app.emit("install:progress", &progress);
    }

    pub fn get(&self, id: &str) -> Option<InstallProgress> {
        self.entries.lock().ok()?.get(id).cloned()
    }
}

#[tauri::command]
pub fn install_status(app: tauri::AppHandle, id: String) -> Option<InstallProgress> {
    app.state::<InstallState>().get(&id)
}

#[tauri::command]
pub fn cancel_install(app: tauri::AppHandle, id: String) -> bool {
    let state = app.state::<InstallState>();
    let flag = state.cancels.lock().ok().and_then(|m| m.get(&id).cloned());
    if let Some(f) = flag {
        f.store(true, Ordering::SeqCst);
        true
    } else {
        false
    }
}

/// Job Object guard that terminates the installer subprocess tree if dropped or cancelled.
pub struct InstallJob(windows::Win32::Foundation::HANDLE);

impl InstallJob {
    pub fn attach(child: &std::process::Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_BASIC_LIMIT_INFORMATION,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        let job = unsafe { CreateJobObjectW(None, windows::core::PCWSTR::null()) }.ok()?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation = JOBOBJECT_BASIC_LIMIT_INFORMATION {
            LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            ..Default::default()
        };
        let ok = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        }
        .is_ok();
        if !ok {
            let _ = unsafe { CloseHandle(job) };
            return None;
        }
        let proc_handle = windows::Win32::Foundation::HANDLE(child.as_raw_handle());
        if unsafe { AssignProcessToJobObject(job, proc_handle) }.is_err() {
            let _ = unsafe { CloseHandle(job) };
            return None;
        }
        Some(Self(job))
    }
}

impl Drop for InstallJob {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// Parse an Ollama NDJSON pull line into `(stage, percent, done, total)`.
pub fn parse_ollama_progress(line: &str) -> Option<(String, Option<u8>, Option<u64>, Option<u64>)> {
    let v: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let stage = v["status"].as_str()?.to_string();
    let total = v["total"].as_u64().filter(|n| *n > 0);
    let done = v["completed"].as_u64();
    let pct = match (done, total) {
        (Some(d), Some(t)) => Some(((d.saturating_mul(100)) / t).min(100) as u8),
        _ => None,
    };
    Some((stage, pct, done, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ollama_ndjson_progress_lines() {
        let line = r#"{"status":"pulling abc","digest":"sha256:x","total":1000,"completed":620}"#;
        let (stage, pct, done, total) = parse_ollama_progress(line).unwrap();
        assert_eq!(stage, "pulling abc");
        assert_eq!(pct, Some(62));
        assert_eq!(done, Some(620));
        assert_eq!(total, Some(1000));
        assert!(parse_ollama_progress("not json").is_none());
    }
}
