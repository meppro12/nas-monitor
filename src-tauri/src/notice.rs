//! Windows notices with the app's own picture for each state, their history, and the pause.
//! A click on a notice opens the window. The history stays on this laptop (notices.json, the last 200).

use crate::rules::{Kind, Note};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

const KEEP: usize = 200;
static LOG: Mutex<Vec<Value>> = Mutex::new(Vec::new());
/// Notices wait until this moment (ms); 0: no pause. A restart of the app ends a pause.
static PAUSED: AtomicI64 = AtomicI64::new(0);

const PICTURES: [(&str, &[u8]); 5] = [
    ("ok", include_bytes!("../notice/ok.png")),
    ("warn", include_bytes!("../notice/warn.png")),
    ("fail", include_bytes!("../notice/fail.png")),
    ("off", include_bytes!("../notice/off.png")),
    ("info", include_bytes!("../notice/info.png")),
];

pub fn face(k: Kind) -> &'static str {
    match k {
        Kind::New | Kind::Repeat => "fail",
        Kind::Cleared | Kind::Reachable => "ok",
        Kind::Unreachable => "off",
        Kind::Summary => "warn",
    }
}

fn dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok()
}

/// Windows shows a picture only from a file: written once per version, next to the settings.
pub fn start(app: &AppHandle) {
    let Some(d) = dir(app) else { return };
    let p = d.join("notice");
    if std::fs::create_dir_all(&p).is_ok() {
        for (name, bytes) in PICTURES {
            let f = p.join(format!("{name}.png"));
            if std::fs::read(&f).map(|b| b != bytes).unwrap_or(true) {
                let _ = std::fs::write(&f, bytes);
            }
        }
    }
    let old = std::fs::read_to_string(d.join("notices.json")).ok().and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok()).unwrap_or_default();
    if let Ok(mut l) = LOG.lock() {
        *l = old.into_iter().filter(Value::is_object).take(KEEP).collect();
    }
}

/// Newest first. `sent` is false for what stayed quiet (quiet hours, a pause, a kind that is turned off).
pub fn remember(list: &mut Vec<Value>, at: i64, n: &Note, sent: bool) {
    list.insert(0, json!({ "at": at, "kind": n.kind, "face": face(n.kind), "title": n.title, "body": n.body, "sent": sent }));
    list.truncate(KEEP);
}

pub fn add(app: &AppHandle, at: i64, items: &[(Note, bool)]) {
    if items.is_empty() {
        return;
    }
    let Ok(mut l) = LOG.lock() else { return };
    for (n, sent) in items {
        remember(&mut l, at, n, *sent);
    }
    if let (Some(d), Ok(t)) = (dir(app), serde_json::to_string(&*l)) {
        let tmp = d.join("notices.json.tmp");
        if std::fs::write(&tmp, t).is_ok() {
            let _ = std::fs::rename(tmp, d.join("notices.json"));
        }
    }
}

pub fn list() -> Value {
    LOG.lock().map(|l| json!(*l)).unwrap_or(Value::Null)
}

pub fn clear(app: &AppHandle) {
    if let Ok(mut l) = LOG.lock() {
        l.clear();
    }
    if let Some(d) = dir(app) {
        let _ = std::fs::write(d.join("notices.json"), "[]");
    }
}

pub fn pause_until(ms: i64) {
    PAUSED.store(ms.max(0), Ordering::Relaxed);
}
/// The end of the pause that runs now, else 0.
pub fn paused(now_ms: i64) -> i64 {
    let p = PAUSED.load(Ordering::Relaxed);
    if p > now_ms { p } else { 0 }
}

#[cfg(windows)]
fn toast(app: &AppHandle, face: &str, title: &str, body: &str, sound: bool) -> bool {
    use tauri_winrt_notification::{IconCrop, Sound, Toast};
    let a = app.clone();
    let mut t = Toast::new(&app.config().identifier)
        .title(title)
        .text1(body)
        .sound(if sound { Some(Sound::Default) } else { None })
        .on_activated(move |_| {
            let b = a.clone();
            let _ = a.run_on_main_thread(move || crate::show_main(&b));
            Ok(())
        });
    if let Some(f) = dir(app).map(|d| d.join("notice").join(format!("{face}.png"))).filter(|f| f.is_file()) {
        t = t.icon(&f, IconCrop::Square, "NAS Monitor");
    }
    t.show().is_ok()
}
#[cfg(not(windows))]
fn toast(_: &AppHandle, _: &str, _: &str, _: &str, _: bool) -> bool {
    false
}

pub fn show(app: &AppHandle, face: &str, title: &str, body: &str, sound: bool) {
    // the plain notice is the way back when Windows refuses the one with the picture
    if !toast(app, face, title, body, sound) {
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_is_newest_first_and_limited() {
        let n = |t: &str| Note { kind: Kind::New, title: t.into(), body: String::new() };
        let mut l = Vec::new();
        for i in 0..KEEP + 5 {
            remember(&mut l, i as i64, &n(&i.to_string()), i % 2 == 0);
        }
        assert_eq!(l.len(), KEEP);
        assert_eq!(l[0]["title"], (KEEP + 4).to_string());
        assert_eq!(l[0]["face"], "fail");
        assert_eq!(l[0]["sent"], true);
        assert_eq!(l[1]["kind"], "new");
    }
    #[test]
    fn a_pause_ends_by_itself() {
        pause_until(1000);
        assert_eq!(paused(999), 1000);
        assert_eq!(paused(1000), 0);
        pause_until(0);
        assert_eq!(paused(0), 0);
    }
    #[test]
    fn every_state_has_a_picture() {
        for k in [Kind::New, Kind::Repeat, Kind::Cleared, Kind::Unreachable, Kind::Reachable, Kind::Summary] {
            assert!(PICTURES.iter().any(|p| p.0 == face(k) && p.1.starts_with(b"\x89PNG")));
        }
    }
}
