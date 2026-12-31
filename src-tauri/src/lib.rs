//! NAS Monitor 4, Rust core (Tauri 2). The core does all the work: polls the NAS Agent, keeps the live stream
//! while the window is open, applies the notification rules, runs the fix actions and remembers preferences.
//! The window only draws what the core sends.

#![recursion_limit = "256"]

mod agent;
mod extras;
mod fetch;
mod laptop;
mod notice;
mod prefs;
mod rules;
mod secret;
mod setup;
mod themes;
mod tray;
mod update;

use serde_json::Value;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

#[derive(Default)]
pub struct Shared {
    /// Everything the window draws: agent data, issues, checks, last notices.
    pub view: Mutex<Value>,
    pub rules: Mutex<rules::State>,
    /// Laptop lines (Windows only), shown on the Laptop and Settings pages, never notified.
    pub laptop: Mutex<Value>,
}

pub use tray::show_main;

// ---------------------------------------------------------------- commands for the window
/// The same whole picture for "view" and "refresh": without the laptop and the notices those pages went empty after a refresh.
fn whole(state: &Shared) -> Value {
    let mut v = state.view.lock().map(|v| v.clone()).unwrap_or(Value::Null);
    if let (Some(o), Ok(l)) = (v.as_object_mut(), state.laptop.lock()) {
        o.insert("laptop".into(), l.clone());
        o.insert("notices".into(), notice::list());
        o.insert("paused".into(), serde_json::json!(notice::paused(chrono::Utc::now().timestamp_millis())));
    }
    v
}

#[tauri::command]
fn view(state: tauri::State<'_, Shared>) -> Value {
    whole(&state)
}

#[tauri::command]
async fn refresh(app: AppHandle) -> Value {
    agent::poll_once(&app).await;
    whole(&app.state::<Shared>())
}

#[tauri::command]
async fn action(app: AppHandle, action: String, target: String, extra: Option<Value>) -> Value {
    agent::action(&app, &action, &target, extra).await
}

#[tauri::command]
async fn cleanup_preview(app: AppHandle, items: Vec<String>) -> Value {
    agent::cleanup_preview(&app, items).await
}

#[tauri::command]
async fn read_view(app: AppHandle, name: String, arg: Option<String>) -> Value {
    agent::read_view(&app, &name, arg.as_deref()).await
}

#[tauri::command]
async fn app_icon(app: AppHandle, name: String) -> Option<String> {
    agent::icon(&app, &name).await
}

#[tauri::command]
fn hide_to_tray(app: AppHandle) {
    tray::hide_main(&app);
}

#[tauri::command]
fn load_prefs(app: AppHandle) -> Value {
    prefs::load(&app)
}

#[tauri::command]
fn save_prefs(app: AppHandle, prefs: Value) -> Result<Value, String> {
    let r = prefs::save(&app, prefs);
    // the window and the quick view show the same choices
    let _ = app.emit("prefs", ());
    r
}

/// From the quick view: the window, on that page.
#[tauri::command]
fn open_main(app: AppHandle, page: String) {
    tray::show_main(&app);
    let _ = app.emit("goto", page);
}

#[tauri::command]
fn panel_fit(app: AppHandle, height: f64) {
    tray::fit_panel(&app, height);
}

#[tauri::command]
fn panel_hide(app: AppHandle) {
    tray::hide_panel(&app);
}

#[tauri::command]
fn autostart(app: AppHandle, on: Option<bool>) -> Result<bool, String> {
    match on {
        Some(on) => tray::set_start(&app, on),
        None => Ok(tray::starts_with_windows(&app)),
    }
}

#[tauri::command]
fn set_agent_key(key: String) -> Result<(), String> {
    secret::set(&key)
}

/// "test": shows one notice of every wanted kind. "clear": empties the history. "pause": minutes, 0 ends it.
#[tauri::command]
fn notices(app: AppHandle, what: String, arg: Option<i64>) -> Result<Value, String> {
    let now = chrono::Utc::now().timestamp_millis();
    match what.as_str() {
        "test" => {
            let sound = prefs::load(&app)["noticeSound"].as_bool().unwrap_or(true);
            notice::show(&app, "ok", "Notices work", "This is how NAS Monitor looks. A click opens the window.", sound);
        }
        "clear" => notice::clear(&app),
        "pause" => notice::pause_until(match arg.unwrap_or(0).clamp(0, 1440) { 0 => 0, m => now + m * 60_000 }),
        _ => return Err("unknown".into()),
    }
    tray::refresh(&app);
    let _ = app.emit("update", ());
    Ok(serde_json::json!({ "notices": notice::list(), "paused": notice::paused(now) }))
}

#[tauri::command]
fn small_window(app: AppHandle, on: bool) -> Result<(), String> {
    extras::small(&app, on)
}

#[tauri::command]
fn open_port(app: AppHandle, port: u16) -> Result<String, String> {
    extras::open_port(&app, port)
}

#[tauri::command]
fn save_report(app: AppHandle, name: String, text: String) -> Result<Value, String> {
    extras::save_report(&app, &name, &text)
}

#[tauri::command]
fn theme_list(app: AppHandle) -> Result<Vec<String>, String> {
    themes::list(&app)
}

#[tauri::command]
fn theme_save(app: AppHandle, name: String, text: String) -> Result<String, String> {
    themes::save(&app, &name, &text)
}

#[tauri::command]
fn theme_load(app: AppHandle, name: String) -> Result<String, String> {
    themes::load(&app, &name)
}

#[tauri::command]
async fn update_check(app: AppHandle) -> Result<Value, String> {
    setup::look(&app).await
}

#[tauri::command]
async fn update_start(app: AppHandle) -> Result<(), String> {
    setup::start(&app).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| if !args.iter().any(|a| a == "--hidden") { show_main(app) }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .manage(Shared::default())
        .setup(|app| {
            tray::build(app)?;
            agent::start(app.handle().clone());
            let h = app.handle().clone();
            tauri::async_runtime::spawn(laptop::run(app.handle().clone(), move |lines| {
                if let Ok(mut v) = h.state::<Shared>().laptop.lock() {
                    *v = lines;
                }
                let _ = h.emit("laptop", ());
            }));
            if !std::env::args().any(|a| a == "--hidden") {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let app = window.app_handle();
            match event {
                WindowEvent::CloseRequested { api, .. } if window.label() == "panel" => {
                    api.prevent_close();
                    tray::hide_panel(app);
                }
                // The close button hides to the tray unless that is turned off in Settings; then it ends the app.
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    if prefs::close_to_tray(app) { tray::hide_main(app) } else { tray::quit(app) }
                }
                WindowEvent::Focused(false) => tray::focus_lost(app, window.label()),
                WindowEvent::ScaleFactorChanged { .. } => tray::scale_changed(app),
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            view,
            refresh,
            action,
            cleanup_preview,
            read_view,
            app_icon,
            hide_to_tray,
            open_main,
            panel_fit,
            panel_hide,
            autostart,
            load_prefs,
            save_prefs,
            set_agent_key,
            notices,
            small_window,
            open_port,
            save_report,
            theme_list,
            theme_save,
            theme_load,
            update_check,
            update_start
        ])
        .run(tauri::generate_context!())
        .expect("NAS Monitor could not start");
}
