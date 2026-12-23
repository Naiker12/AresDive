#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
mod accelerators;
mod actions;
mod annotations;
#[path = "perception/app_context.rs"]
mod app_context;
#[path = "safety/binding.rs"]
mod binding;
mod brain_ipc;
#[path = "perception/capture.rs"]
mod capture;
mod context;
#[path = "actions/start_menu.rs"]
mod start_menu;
#[path = "actions/create_file.rs"]
mod create_file;
#[path = "perception/frame_map.rs"]
mod frame_map;
#[path = "actions/desktop.rs"]
mod desktop;
#[path = "actions/desktop_control.rs"]
mod desktop_control;
mod dock;
#[path = "voice/dictate.rs"]
mod dictate;
#[path = "actions/executor.rs"]
mod executor;
mod gestures;
mod history;
#[path = "actions/input.rs"]
mod input;
#[path = "actions/open.rs"]
mod open;
mod install;
mod updater;
mod local_agents;
mod notifications;
mod notice;
#[path = "perception/observe.rs"]
mod observe;
#[path = "safety/privacy.rs"]
mod privacy;
mod providers;
#[path = "perception/redact.rs"]
mod redact;
mod settings;
#[path = "safety/stop_hook.rs"]
mod stop_hook;
mod telemetry;
#[path = "voice/whisper.rs"]
mod whisper;
mod ui_state;
#[path = "safety/confirmation.rs"]
mod confirmation;
mod visual_windows;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, Runtime, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tungstenite::Message;

#[derive(Debug)]
enum Control {
    Stop,
    Confirm(String, bool, bool),
}
#[derive(Default)]
struct Session(Mutex<Option<mpsc::Sender<Control>>>);
static START: OnceLock<Instant> = OnceLock::new();
static IDS: AtomicU64 = AtomicU64::new(1);
static CANCELLED: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static INSPECTING: AtomicBool = AtomicBool::new(false);
static INSPECT_CANCELLED: AtomicBool = AtomicBool::new(false);
static BAR_BUBBLE: AtomicBool = AtomicBool::new(false);
mod live_client;
mod session;
use session::*;
#[path = "perception/windows_ui.rs"]
mod windows_ui;
use windows_ui::*;
mod shortcuts;
use shortcuts::*;
mod startup;
#[cfg(test)]
mod tests;

fn main() {
    startup::run();
}
