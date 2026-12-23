#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod accelerators;
mod actions;
mod annotations;
mod app_context;
mod binding;
mod brain_ipc;
mod capture;
mod start_menu;
mod create_file;
mod frame_map;
mod desktop;
mod desktop_control;
mod dock;
mod dictate;
mod executor;
mod gestures;
mod history;
mod input;
mod open;
mod install;
mod local_agents;
mod notifications;
mod notice;
mod observe;
mod privacy;
mod providers;
mod redact;
mod settings;
mod stop_hook;
mod telemetry;
mod whisper;
mod ui_state;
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
