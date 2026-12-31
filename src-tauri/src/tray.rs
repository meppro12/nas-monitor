//! The icon beside the clock: a quick view on one click, the window on two, a menu that says the state.
//! Also: where the window was, start with Windows, and what "hidden" means.

use crate::{agent, extras, notice, prefs, rules, Shared};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow, Wry};
use tauri_plugin_autostart::ManagerExt;

const PANEL_W: f64 = 380.0;
const GAP: f64 = 12.0;
/// left, top, width, height in real pixels
type Area = (f64, f64, f64, f64);
static HIDDEN_AT: AtomicI64 = AtomicI64::new(0);
static MAIN_LEFT_AT: AtomicI64 = AtomicI64::new(0);
static QUIET_UNTIL: AtomicI64 = AtomicI64::new(0);
static ICON: Mutex<Area> = Mutex::new((0.0, 0.0, 0.0, 0.0));
static HEIGHT: Mutex<f64> = Mutex::new(560.0);
static LEVEL: Mutex<&'static str> = Mutex::new("");

struct Items {
    state: MenuItem<Wry>,
    resume: MenuItem<Wry>,
    auto: CheckMenuItem<Wry>,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}
fn panel(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("panel")
}
fn shown(w: &Option<WebviewWindow>) -> bool {
    w.as_ref().is_some_and(|w| w.is_visible().unwrap_or(false))
}
/// The live readings run only while something shows them.
fn stream(app: &AppHandle) {
    agent::set_streaming(app, shown(&main_window(app)) || shown(&panel(app)));
}

// ---------------------------------------------------------------- the window
pub fn show_main(app: &AppHandle) {
    hide_panel(app);
    if let Some(w) = main_window(app) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = app.emit("shown", ());
    }
    stream(app);
}
pub fn hide_main(app: &AppHandle) {
    remember(app);
    if let Some(w) = main_window(app) {
        let _ = w.hide();
    }
    stream(app);
    // said once in the life of the app, so nobody looks for a window that is gone
    if prefs::load(app)["trayHint"] != true {
        let _ = prefs::save(app, json!({ "trayHint": true }));
        notice::show(app, "info", "NAS Monitor keeps watching", "It is beside the clock. One click: a quick view. Two clicks: the window.", false);
    }
}
pub fn quit(app: &AppHandle) {
    remember(app);
    app.exit(0);
}

fn place_file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("window.json"))
}
fn remember(app: &AppHandle) {
    let (Some(w), Some(f)) = (main_window(app), place_file(app)) else { return };
    if extras::is_small() || !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) {
        return;
    }
    let mut v = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object).unwrap_or(json!({}));
    let max = w.is_maximized().unwrap_or(false);
    v["max"] = json!(max);
    if !max {
        if let (Ok(s), Ok(p)) = (w.inner_size(), w.outer_position()) {
            v["x"] = json!(p.x);
            v["y"] = json!(p.y);
            v["w"] = json!(s.width);
            v["h"] = json!(s.height);
        }
    }
    let _ = std::fs::write(f, v.to_string());
}
/// A screen may be gone since the last time: the top bar must be where a hand can reach it.
pub fn reachable(x: f64, y: f64, w: f64, screens: &[Area]) -> bool {
    screens.iter().any(|s| x + w - 80.0 > s.0 && x + 80.0 < s.0 + s.2 && y >= s.1 - 8.0 && y + 40.0 < s.1 + s.3)
}
fn bring_back(app: &AppHandle) {
    let (Some(w), Some(v)) = (main_window(app), place_file(app).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok())) else { return };
    let n = |k: &str| v[k].as_f64();
    if let (Some(x), Some(y), Some(ww), Some(h)) = (n("x"), n("y"), n("w"), n("h")) {
        let screens: Vec<Area> = w.available_monitors().unwrap_or_default().iter().map(|m| (m.position().x as f64, m.position().y as f64, m.size().width as f64, m.size().height as f64)).collect();
        if ww >= 400.0 && h >= 300.0 && ww < 20000.0 && h < 20000.0 && reachable(x, y, ww, &screens) {
            let _ = w.set_position(PhysicalPosition::new(x as i32, y as i32));
            let _ = w.set_size(PhysicalSize::new(ww as u32, h as u32));
        }
    }
    if v["max"] == true {
        let _ = w.maximize();
    }
}

// ---------------------------------------------------------------- the quick view
/// Centred on the icon, inside the free part of the screen, on the side where the taskbar is.
pub fn place(icon: Area, area: Area, w: f64, h: f64, gap: f64) -> (i32, i32) {
    let x = (icon.0 + icon.2 / 2.0 - w / 2.0).min(area.0 + area.2 - w - gap).max(area.0 + gap);
    let low = icon.1 + icon.3 / 2.0 > area.1 + area.3 / 2.0;
    let y = if low { (area.1 + area.3 - h - gap).max(area.1 + gap) } else { area.1 + gap };
    (x.round() as i32, y.round() as i32)
}
fn put_panel(app: &AppHandle) {
    let Some(w) = panel(app) else { return };
    let icon = ICON.lock().map(|i| *i).unwrap_or_default();
    let m = app.monitor_from_point(icon.0 + icon.2 / 2.0, icon.1 + icon.3 / 2.0).ok().flatten().or_else(|| app.primary_monitor().ok().flatten());
    let Some(m) = m else { return };
    let (k, a) = (m.scale_factor(), m.work_area());
    let area = (a.position.x as f64, a.position.y as f64, a.size.width as f64, a.size.height as f64);
    let h = (HEIGHT.lock().map(|h| *h).unwrap_or(560.0) * k).min(area.3 - 2.0 * GAP * k);
    let (x, y) = place(icon, area, PANEL_W * k, h, GAP * k);
    // first there, then the size: a screen with another scale changes the size on arrival
    let _ = w.set_position(PhysicalPosition::new(x, y));
    let _ = w.set_size(PhysicalSize::new((PANEL_W * k).round() as u32, h.round() as u32));
}
/// The page says how high it is, so the panel is never half empty.
pub fn fit_panel(app: &AppHandle, height: f64) {
    if !height.is_finite() {
        return;
    }
    if let Ok(mut h) = HEIGHT.lock() {
        *h = height.clamp(240.0, 820.0);
    }
    put_panel(app);
}
pub fn hide_panel(app: &AppHandle) {
    if let Some(w) = panel(app).filter(|w| w.is_visible().unwrap_or(false)) {
        let _ = w.hide();
        HIDDEN_AT.store(now(), Relaxed);
        let _ = app.emit("panel", false);
        stream(app);
    }
}
fn show_panel(app: &AppHandle) {
    put_panel(app);
    if let Some(w) = panel(app) {
        let _ = app.emit("panel", true);
        let _ = w.show();
        let _ = w.set_focus();
        stream(app);
        let a = app.clone();
        tauri::async_runtime::spawn(async move { agent::poll_once(&a).await });
    }
}
/// A click on the icon takes the focus away first, and that closes what is open: the click itself must not open it again.
pub fn just_now(then: i64, now: i64) -> bool {
    (0..300).contains(&(now - then))
}
fn click(app: &AppHandle) {
    let t = now();
    if t < QUIET_UNTIL.load(Relaxed) {
        return;
    }
    if prefs::load(app)["trayClick"] == "window" {
        if shown(&main_window(app)) && just_now(MAIN_LEFT_AT.load(Relaxed), t) { hide_main(app) } else { show_main(app) }
    } else if shown(&panel(app)) {
        hide_panel(app);
    } else if !just_now(HIDDEN_AT.load(Relaxed), t) {
        show_panel(app);
    }
}
pub fn focus_lost(app: &AppHandle, label: &str) {
    if label == "panel" { hide_panel(app) } else { MAIN_LEFT_AT.store(now(), Relaxed) }
}

// ---------------------------------------------------------------- start with Windows
pub fn starts_with_windows(app: &AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}
pub fn set_start(app: &AppHandle, on: bool) -> Result<bool, String> {
    let a = app.autolaunch();
    if on { a.enable() } else { a.disable() }.map_err(|e| e.to_string())?;
    let is = starts_with_windows(app);
    if let Some(i) = app.try_state::<Items>() {
        let _ = i.auto.set_checked(is);
    }
    Ok(is)
}

// ---------------------------------------------------------------- icon, tooltip, menu
macro_rules! pictures {
    ($k:literal) => {
        [
            (16, include_bytes!(concat!("../icons/tray-", $k, "-16.png")) as &[u8]),
            (20, include_bytes!(concat!("../icons/tray-", $k, "-20.png"))),
            (24, include_bytes!(concat!("../icons/tray-", $k, "-24.png"))),
            (32, include_bytes!(concat!("../icons/tray-", $k, "-32.png"))),
            (48, include_bytes!(concat!("../icons/tray-", $k, "-48.png"))),
        ]
    };
}
/// The picture drawn for this size of the taskbar: 16 at 100 %, 20 at 125 %, 24 at 150 %. A shrunk one is a blur.
pub fn picture(level: &str, scale: f64) -> &'static [u8] {
    let all = match level { "fail" => pictures!("fail"), "warn" => pictures!("warn"), "off" => pictures!("off"), _ => pictures!("ok") };
    let px = (16.0 * scale).round() as i32;
    all.iter().find(|x| x.0 >= px).unwrap_or(&all[4]).1
}
fn image(app: &AppHandle, level: &str) -> Option<tauri::image::Image<'static>> {
    let k = app.primary_monitor().ok().flatten().map_or(1.0, |m| m.scale_factor());
    tauri::image::Image::from_bytes(picture(level, k)).ok()
}
pub fn set_level(app: &AppHandle, level: &'static str) {
    let Ok(mut last) = LEVEL.lock() else { return };
    if *last == level {
        return;
    }
    if let (Some(t), Some(img)) = (app.tray_by_id("nas"), image(app, level)) {
        if t.set_icon(Some(img)).is_ok() {
            *last = level;
        }
    }
}
/// Another screen or another scale: draw the icon again in its new size.
pub fn scale_changed(app: &AppHandle) {
    let was = LEVEL.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or("");
    if !was.is_empty() {
        set_level(app, was);
    }
}
/// What the tooltip and the first line of the menu say. Windows shows 127 characters.
pub fn words(st: &rules::State, live: &Value, paused: &str) -> (String, String) {
    let f = st.faults.iter().filter(|f| f.level == rules::Level::Fail).count();
    let head = rules::tray_tip(f, st.faults.len() - f, st.unreachable, st.slow);
    let mut tip = head.clone();
    if !st.unreachable {
        let mut names: Vec<&str> = st.faults.iter().filter(|x| x.level == rules::Level::Fail).chain(st.faults.iter().filter(|x| x.level != rules::Level::Fail)).map(|x| x.title.as_str()).collect();
        let more = names.len().saturating_sub(2);
        names.truncate(2);
        for n in names { tip.push_str(&format!("\n{}", n.chars().take(34).collect::<String>())); }
        if more > 0 { tip.push_str(&format!("\nand {more} more")); }
        if let Some(c) = live["cpu"].as_f64() { tip.push_str(&format!("\nCPU {c:.0} %")); if let Some(t) = live["temp"].as_f64() { tip.push_str(&format!(", {t:.0} C")); } }
    }
    if !paused.is_empty() { tip.push_str("\nNotices paused"); }
    let line = head.trim_start_matches("NAS Monitor: ").to_string();
    let mut c = line.chars();
    (tip.chars().take(126).collect(), c.next().map_or(String::new(), |a| a.to_uppercase().collect::<String>() + c.as_str()))
}
fn paused_until() -> String {
    let p = notice::paused(now());
    chrono::DateTime::from_timestamp_millis(p).filter(|_| p > 0).map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default()
}
/// After every reading and every change of the pause.
pub fn refresh(app: &AppHandle) {
    let s = app.state::<Shared>();
    let st = s.rules.lock().map(|s| s.clone()).unwrap_or_default();
    let (seen, live) = s.view.lock().map(|v| (v.get("at").is_some(), v["agent"]["data"]["resources"]["live"].clone())).unwrap_or((false, Value::Null));
    let p = paused_until();
    if seen {
        let (tip, line) = words(&st, &live, &p);
        if let Some(t) = app.tray_by_id("nas") { let _ = t.set_tooltip(Some(tip)); }
        let f = st.faults.iter().filter(|f| f.level == rules::Level::Fail).count();
        set_level(app, rules::tray_level(f, st.faults.len() - f, st.unreachable, st.slow));
        if let Some(i) = app.try_state::<Items>() { let _ = i.state.set_text(line); }
    }
    if let Some(i) = app.try_state::<Items>() {
        let _ = i.resume.set_enabled(!p.is_empty());
        let _ = i.resume.set_text(if p.is_empty() { "Notices are on".into() } else { format!("Paused until {p}, turn on") });
    }
}
/// Minutes from now to the next morning at 8.
pub fn to_morning(minutes: i64) -> i64 {
    if minutes < 480 { 480 - minutes } else { 1440 - minutes + 480 }
}
fn check(app: &AppHandle) {
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        agent::poll_once(&a).await;
        // asked for by hand, so it answers, also when all is well
        let st = a.state::<Shared>().rules.lock().map(|s| s.clone()).unwrap_or_default();
        let ok = a.state::<Shared>().view.lock().map(|v| v["agent"]["status"] == "ok").unwrap_or(false);
        if !ok { notice::show(&a, "off", "No answer from the server", "Away from home without the VPN, or the server is off.", false); return; }
        let f = st.faults.iter().filter(|f| f.level == rules::Level::Fail).count();
        let names: Vec<&str> = st.faults.iter().take(4).map(|x| x.title.as_str()).collect();
        notice::show(&a, rules::tray_level(f, st.faults.len() - f, false, false), &words(&st, &Value::Null, "").1, &if names.is_empty() { "Checked just now.".to_string() } else { names.join(", ") }, false);
    });
}
fn pause(app: &AppHandle, minutes: i64) {
    notice::pause_until(if minutes > 0 { now() + minutes * 60_000 } else { 0 });
    refresh(app);
    let _ = app.emit("update", ());
}
fn chosen(app: &AppHandle, id: &str) {
    use chrono::Timelike;
    match id {
        "state" | "open" => show_main(app),
        "small" => { show_main(app); let _ = app.emit("small", ()); }
        "settings" => { show_main(app); let _ = app.emit("goto", "settings"); }
        "check" => check(app),
        "p1" => pause(app, 60),
        "p8" => pause(app, 480),
        "pm" => { let t = chrono::Local::now(); pause(app, to_morning(i64::from(t.hour() * 60 + t.minute()))) }
        "resume" => pause(app, 0),
        "auto" => { let _ = set_start(app, !starts_with_windows(app)); let _ = app.emit("prefs", ()); }
        "quit" => quit(app),
        _ => {}
    }
}
pub fn build(app: &tauri::App) -> tauri::Result<()> {
    let h = app.handle();
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let line = || PredefinedMenuItem::separator(app);
    let state = item("state", "Reading the server")?;
    let resume = MenuItem::with_id(app, "resume", "Notices are on", false, None::<&str>)?;
    let auto = CheckMenuItem::with_id(app, "auto", "Start with Windows", true, starts_with_windows(h), None::<&str>)?;
    let pause = Submenu::with_id_and_items(app, "pause", "Pause notices", true, &[&item("p1", "For 1 hour")?, &item("p8", "For 8 hours")?, &item("pm", "Until 08:00")?])?;
    let menu = Menu::with_items(app, &[&state, &line()?, &item("open", "Open NAS Monitor")?, &item("small", "Small window")?, &item("check", "Check now")?, &line()?, &pause, &resume, &line()?, &auto, &item("settings", "Settings")?, &line()?, &item("quit", "Quit")?])?;
    let mut tray = TrayIconBuilder::with_id("nas").tooltip("NAS Monitor: checking").menu(&menu).show_menu_on_left_click(false).on_menu_event(|app, ev| chosen(app, ev.id().as_ref())).on_tray_icon_event(|tray, ev| {
        let app = tray.app_handle();
        match ev {
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } => {
                if let Ok(mut i) = ICON.lock() {
                    let (p, s) = (rect.position.to_physical::<f64>(1.0), rect.size.to_physical::<f64>(1.0));
                    *i = (p.x, p.y, s.width, s.height);
                }
                click(app);
            }
            // the second press ends with one more click: that one opens nothing
            TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => {
                QUIET_UNTIL.store(now() + 600, Relaxed);
                show_main(app);
            }
            _ => {}
        }
    });
    if let Some(i) = image(h, "ok").or_else(|| app.default_window_icon().cloned()) {
        tray = tray.icon(i);
    }
    tray.build(app)?;
    if let Ok(mut l) = LEVEL.lock() { *l = "ok"; }
    app.manage(Items { state, resume, auto });
    bring_back(h);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const DESK: Area = (0.0, 0.0, 1920.0, 1032.0);
    #[test]
    fn the_quick_view_stays_on_the_screen_beside_the_icon() {
        assert_eq!(place((1700.0, 1040.0, 24.0, 40.0), DESK, 380.0, 560.0, 12.0), (1522, 460), "taskbar below");
        assert_eq!(place((1890.0, 1040.0, 24.0, 40.0), DESK, 380.0, 560.0, 12.0), (1528, 460), "not over the edge");
        assert_eq!(place((1700.0, 4.0, 24.0, 40.0), (0.0, 48.0, 1920.0, 1032.0), 380.0, 560.0, 12.0), (1522, 60), "taskbar above");
        assert_eq!(place((4.0, 1000.0, 40.0, 24.0), (48.0, 0.0, 1872.0, 1080.0), 380.0, 560.0, 12.0), (60, 508), "taskbar on the left");
        assert_eq!(place((-300.0, 1040.0, 24.0, 40.0), (-1920.0, 0.0, 1920.0, 1032.0), 380.0, 560.0, 12.0), (-478, 460), "second screen");
        assert_eq!(place((1700.0, 700.0, 24.0, 40.0), (0.0, 0.0, 1920.0, 500.0), 380.0, 560.0, 12.0).1, 12, "a low screen: the top stays in view");
    }
    #[test]
    fn a_window_is_not_brought_back_to_a_screen_that_is_gone() {
        let s = [DESK];
        assert!(reachable(100.0, 50.0, 1440.0, &s) && reachable(-8.0, -8.0, 1936.0, &s));
        assert!(!reachable(2000.0, 50.0, 1440.0, &s) && !reachable(100.0, 1100.0, 1440.0, &s) && !reachable(-1430.0, 50.0, 1440.0, &s));
    }
    #[test]
    fn one_click_does_not_close_and_open() {
        assert!(just_now(1000, 1100) && !just_now(1000, 1400) && !just_now(0, 1_800_000_000_000));
        assert_eq!((to_morning(22 * 60), to_morning(60), to_morning(480)), (600, 420, 1440));
    }
    #[test]
    fn sharp_at_every_scale() {
        let px = |b: &[u8]| u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
        for (k, want) in [(1.0, 16), (1.25, 20), (1.5, 24), (1.75, 32), (2.0, 32), (2.5, 48), (4.0, 48)] {
            for l in ["ok", "warn", "fail", "off"] { assert_eq!(px(picture(l, k)), want, "{l} at {k}"); }
        }
    }
    #[test]
    fn the_tooltip_names_the_problems() {
        let f = |t: &str, l| rules::Fault { key: t.into(), title: t.into(), group: String::new(), level: l, detail: String::new(), first_seen: 0, noticed: false, last_notice: None };
        let mut st = rules::State { faults: vec![f("Pool data is 86 % full", rules::Level::Warn), f("Webshop", rules::Level::Fail)], ..Default::default() };
        let (tip, line) = words(&st, &json!({ "cpu": 21.4, "temp": 28 }), "");
        assert_eq!((tip.as_str(), line.as_str()), ("NAS Monitor: 1 problem\nWebshop\nPool data is 86 % full\nCPU 21 %, 28 C", "1 problem"));
        for i in 0..9 { st.faults.push(f(&format!("a very long name of a service that failed {i}"), rules::Level::Fail)); }
        assert!(words(&st, &json!({ "cpu": 100, "temp": 100 }), "21:00").0.chars().count() <= 126);
        assert_eq!(words(&rules::State::default(), &Value::Null, "21:00"), ("NAS Monitor: all running\nNotices paused".into(), "All running".into()));
    }
}
