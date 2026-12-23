// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Real backend telemetry state and on-demand performance event streaming.
use serde::Serialize;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, Manager};

#[derive(Clone, Default, Serialize)]
pub struct TelemetrySnapshot {
    pub timings_ms: Option<Value>,
    pub usage: Option<Value>,
    pub transcription_ms: Option<u64>,
}

#[derive(Default)]
pub struct TelemetryState {
    data: Mutex<TelemetrySnapshot>,
    streaming: Arc<AtomicBool>,
}

impl TelemetryState {
    pub fn record_task_metrics<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        timings_ms: Option<Value>,
        usage: Option<Value>,
    ) {
        let snapshot = if let Ok(mut guard) = self.data.lock() {
            if timings_ms.is_some() {
                guard.timings_ms = timings_ms;
            }
            if usage.is_some() {
                guard.usage = usage;
            }
            guard.clone()
        } else {
            return;
        };
        let _ = app.emit("telemetry:updated", &snapshot);
    }

    pub fn record_transcription_ms<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>, ms: u64) {
        let snapshot = if let Ok(mut guard) = self.data.lock() {
            guard.transcription_ms = Some(ms);
            guard.clone()
        } else {
            return;
        };
        let _ = app.emit("telemetry:updated", &snapshot);
    }

    pub fn snapshot(&self) -> TelemetrySnapshot {
        self.data.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

#[tauri::command]
pub fn telemetry_snapshot(app: tauri::AppHandle) -> TelemetrySnapshot {
    app.state::<TelemetryState>().snapshot()
}

/// Start or stop the 1 Hz Rust performance sample stream (`perf-sample` event).
/// Only runs while the user is actively viewing the Rendimiento tab.
#[tauri::command]
pub fn set_perf_streaming(app: tauri::AppHandle, enabled: bool, low_power: Option<bool>) {
    let flag = app.state::<TelemetryState>().streaming.clone();
    if !enabled {
        flag.store(false, Ordering::SeqCst);
        return;
    }
    if flag.swap(true, Ordering::SeqCst) {
        return; // already running
    }
    let sleep_ticks = if low_power.unwrap_or(false) { 25 } else { 10 };
    std::thread::spawn(move || {
        let mut prev: Option<(u64, u64, u64)> = None;
        while flag.load(Ordering::SeqCst) {
            let sys = crate::settings::system_sample().ok();
            let proc_s = crate::settings::process_sample().ok();
            let accel = crate::accelerators::sample();
            if let (Some([idle, time, used, total]), Some([pticks, working, private, threads])) = (sys, proc_s) {
                let (cpu, app_cpu) = match prev {
                    Some((pi, pt, pp)) if time > pt => {
                        let dt = (time - pt) as f64;
                        let c = (100.0 * (1.0 - (idle.saturating_sub(pi) as f64) / dt)).clamp(0.0, 100.0);
                        let ac = if pticks >= pp {
                            (100.0 * ((pticks - pp) as f64) / dt).clamp(0.0, 100.0)
                        } else {
                            0.0
                        };
                        (Some(c), Some(ac))
                    }
                    _ => (None, None),
                };
                prev = Some((idle, time, pticks));
                let payload = serde_json::json!({
                    "cpu": cpu,
                    "appCpu": app_cpu,
                    "appWorking": working,
                    "appPrivate": private,
                    "appThreads": threads,
                    "used": used,
                    "total": total,
                    "ram": if total > 0 { 100.0 * (used as f64) / (total as f64) } else { 0.0 },
                    "gpu": accel.gpu,
                    "npu": accel.npu,
                    "detected": accel.detected,
                    "gpuName": accel.gpu_name,
                    "npuName": accel.npu_name,
                });
                let _ = app.emit("perf-sample", &payload);
            }
            for _ in 0..sleep_ticks {
                if !flag.load(Ordering::SeqCst) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    });
}
