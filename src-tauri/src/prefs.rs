//! Preferences remembered on this laptop (the app's "cookies"): server address, check interval, notices,
//! and the look: cards shown and their order, accent, density, motion, last page, filters, window size.
//! Kept with the store plugin in the app data folder; the agent key is not here (Credential Manager).

use serde_json::{json, Map, Value};
use std::net::Ipv4Addr;
use std::path::Path;
use tauri::{AppHandle, Manager};
use tauri_plugin_store::StoreExt;

const FILE: &str = "prefs.json";

/// Only a private or VPN address may be the agent: 10/8, 172.16/12, 192.168/16, 100.64/10, 127.0.0.1,
/// localhost, names ending in .ts.net or .local. Plain http or https, optional port, nothing after the host.
pub fn agent_allowed(a: &str) -> bool {
    let Some(rest) = a.strip_prefix("http://").or_else(|| a.strip_prefix("https://")) else { return false };
    if rest.is_empty() || rest.contains(['/', '?', '#', '@', '\\']) {
        return false;
    }
    let host = match rest.split_once(':') {
        Some((h, port)) => {
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) || !port.parse::<u16>().is_ok_and(|p| p != 0) {
                return false;
            }
            h
        }
        None => rest,
    };
    let host = host.to_ascii_lowercase();
    if host == "localhost" || host == "127.0.0.1" {
        return true;
    }
    for suffix in [".ts.net", ".local"] {
        if let Some(name) = host.strip_suffix(suffix) {
            return !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
        }
    }
    let Ok(ip) = host.parse::<Ipv4Addr>() else { return false };
    let o = ip.octets();
    o[0] == 10 || (o[0] == 172 && (16..=31).contains(&o[1])) || (o[0] == 192 && o[1] == 168) || (o[0] == 100 && (64..=127).contains(&o[1]))
}

pub fn defaults() -> Value {
    json!({
        "agent": "",
        "updateFolder": "",
        "laptopChecks": [],
        "quietChecks": [],
        "names": {},
        "pollMinutes": 1,
        "notifications": true,
        "repeatHours": 0,
        "noticeAfterMin": 10,
        "summaryAt": "08:30",
        "quietOn": false,
        "muted": [],
        "quietFrom": "22:00",
        "quietTo": "07:00",
        "noticeSound": true,
        "noticeFixed": true,
        "noticeSummary": true,
        "closeToTray": true,
        "minToTray": false,
        "trayHint": false,
        "trayClick": "panel",
        "ui": {
            "cards": ["system", "storage", "network", "services", "activity"],
            "hidden": [],
            "added": [],
            "rows": {},
            "pinned": [],
            "design": 43,
            "accent": "copper",
            "accentCustom": "",
            "density": "comfortable",
            "motion": "system",
            "mode": "system",
            "darkTheme": "graphite",
            "lightTheme": "daylight",
            "colors": {},
            "radius": "soft",
            "cardStyle": "outline",
            "background": "solid",
            "fontScale": 100,
            "uiIcons": "line",
            "svcIcons": "color",
            "iconTile": "square",
            "sidebar": "full",
            "sideWidth": 232,
            "layout": "overview",
            "spans": { "system": 2, "storage": 2, "network": 2, "services": 4, "activity": 2 },
            "grid": 6,
            "navOrder": [],
            "navHidden": [],
            "startPage": "last",
            "lastPage": "dashboard",
            "filters": {},
            "window": null
        }
    })
}

/// Keep only known keys with sane values, so a bad file or a bad message never breaks the app.
pub fn clean(input: &Value) -> Value {
    let mut out = defaults();
    let (Some(o), Some(i)) = (out.as_object_mut(), input.as_object()) else { return out };
    if let Some(a) = i.get("agent").and_then(Value::as_str) {
        let a = a.trim().trim_end_matches('/');
        if a.len() < 200 && !a.contains(char::is_whitespace) && agent_allowed(a) {
            o.insert("agent".into(), json!(a));
        }
    }
    clean_own(i, o);
    let num = |k: &str, lo: i64, hi: i64| i.get(k).and_then(Value::as_i64).map(|v| v.clamp(lo, hi));
    if let Some(v) = num("pollMinutes", 1, 60) { o.insert("pollMinutes".into(), json!(v)); }
    if let Some(v) = num("repeatHours", 0, 24) { o.insert("repeatHours".into(), json!(v)); }
    if let Some(v) = num("noticeAfterMin", 2, 60) { o.insert("noticeAfterMin".into(), json!(v)); }
    for k in ["notifications", "closeToTray", "minToTray", "trayHint", "quietOn", "noticeSound", "noticeFixed", "noticeSummary"] {
        if let Some(b) = i.get(k).and_then(Value::as_bool) { o.insert(k.into(), json!(b)); }
    }
    if let Some(c) = i.get("trayClick").and_then(Value::as_str).filter(|c| ["panel", "window"].contains(c)) { o.insert("trayClick".into(), json!(c)); }
    for k in ["summaryAt", "quietFrom", "quietTo"] {
        if let Some(t) = i.get(k).and_then(Value::as_str) {
            if summary_minutes(t).is_some() { o.insert(k.into(), json!(t)); }
        }
    }
    if let Some(a) = i.get("muted").and_then(Value::as_array) {
        let m: Vec<Value> = a.iter().filter_map(|x| {
            let id = x["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 300)?;
            let title: String = x["title"].as_str().unwrap_or(id).chars().take(200).collect();
            Some(json!({ "id": id, "title": title, "until": x["until"].as_i64()?.max(0) }))
        }).take(200).collect();
        o.insert("muted".into(), json!(m));
    }
    if let (Some(ui_in), Some(ui_out)) = (i.get("ui").and_then(Value::as_object), o.get_mut("ui").and_then(Value::as_object_mut)) {
        clean_ui(ui_in, ui_out);
    }
    out
}

/// A folder on this computer or on a share: `C:\\folder` or `\\\\server\\share`. Nothing that a command could read as more than a path.
pub fn folder_allowed(f: &str) -> bool {
    let b = f.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    let share = f.starts_with(r"\\") && f[2..].split('\\').filter(|p| !p.is_empty()).count() >= 2;
    (drive || share) && f.len() <= 260 && !f[2..].contains([':', '*', '?', '"', '<', '>', '|']) && !f.chars().any(char::is_control)
}

fn words(v: &Value, max: usize) -> Option<String> {
    let t: String = v.as_str()?.trim().chars().filter(|c| !c.is_control()).take(max).collect();
    (!t.is_empty()).then_some(t)
}

/// What belongs to one person: the update folder, own names, laptop checks, checks that stay quiet.
fn clean_own(i: &Map<String, Value>, o: &mut Map<String, Value>) {
    if let Some(f) = i.get("updateFolder").and_then(Value::as_str) {
        let f = f.trim().trim_end_matches('\\');
        if f.is_empty() || folder_allowed(f) { o.insert("updateFolder".into(), json!(f)); }
    }
    if let Some(n) = i.get("names").and_then(Value::as_object) {
        let keep: Map<String, Value> = n.iter()
            .filter(|(k, _)| !k.is_empty() && k.len() <= 80 && k.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)))
            .filter_map(|(k, v)| Some((k.to_lowercase(), json!(words(v, 120)?)))).take(300).collect();
        o.insert("names".into(), Value::Object(keep));
    }
    if let Some(q) = i.get("quietChecks").and_then(Value::as_array) {
        o.insert("quietChecks".into(), json!(q.iter().filter_map(|v| words(v, 80)).map(|t| t.to_lowercase()).take(60).collect::<Vec<_>>()));
    }
    if let Some(c) = i.get("laptopChecks").and_then(Value::as_array) {
        let keep: Vec<Value> = c.iter().filter_map(|x| {
            let kind = x["kind"].as_str().filter(|k| ["program", "folder", "task"].contains(k))?;
            let value = words(&x["value"], 260)?;
            let title = words(&x["title"], 60).unwrap_or_else(|| value.chars().take(60).collect());
            Some(json!({ "kind": kind, "value": value, "title": title,
                "minutes": x["minutes"].as_i64().unwrap_or(0).clamp(0, 10_080), "okTo": x["okTo"].as_i64().unwrap_or(0).clamp(0, 255) }))
        }).take(20).collect();
        o.insert("laptopChecks".into(), json!(keep));
    }
}

fn clean_ui(i: &Map<String, Value>, o: &mut Map<String, Value>) {
    const CARDS: [&str; 5] = ["system", "storage", "network", "services", "activity"];
    // cards that are on the dashboard only after they were added in Edit layout
    const EXTRA: [&str; 14] = [
        "issues", "disks", "updates", "snapshots", "top", "internet", "backups", "gpu", "cpu", "memory", "temperature", "apps", "containers", "jobs",
    ];
    let all: Vec<&str> = CARDS.iter().chain(EXTRA.iter()).copied().collect();
    let names = |k: &str, allowed: Option<&[&str]>| -> Option<Vec<String>> {
        let arr = i.get(k)?.as_array()?;
        let mut v: Vec<String> = Vec::new();
        for s in arr.iter().filter_map(Value::as_str).take(64) {
            let ok = allowed.map_or(s.len() < 80 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)), |a| a.contains(&s));
            if ok && !v.iter().any(|x| x == s) { v.push(s.to_string()); }
        }
        Some(v)
    };
    if let Some(mut order) = names("cards", Some(&all)) {
        for c in CARDS { if !order.iter().any(|x| x == c) { order.push(c.to_string()); } }
        o.insert("cards".into(), json!(order));
    }
    if let Some(h) = names("hidden", Some(&CARDS)) { o.insert("hidden".into(), json!(h)); }
    if let Some(h) = names("added", Some(&EXTRA)) { o.insert("added".into(), json!(h)); }
    if let Some(p) = names("pinned", None) { o.insert("pinned".into(), json!(p)); }
    let pick = |k: &str, allowed: &[&str]| i.get(k).and_then(Value::as_str).filter(|s| allowed.contains(s)).map(|s| json!(s));
    const PAGES: [&str; 14] = ["dashboard", "issues", "performance", "storage", "backups", "containers", "network", "jobs", "lost", "cleanup", "updates", "laptop", "log", "settings"];
    let choices: [(&str, &[&str]); 15] = [
        ("background", &["solid", "gradient"]),
        ("accent", &["copper", "violet", "blue", "teal", "green", "orange", "rose", "neutral", "custom"]),
        ("density", &["comfortable", "compact", "spacious"]),
        ("motion", &["system", "full", "reduced"]),
        ("mode", &["system", "light", "dark"]),
        ("darkTheme", &["graphite", "midnight", "contrast", "ocean", "forest"]),
        ("lightTheme", &["daylight", "mist", "sand"]),
        ("radius", &["sharp", "soft", "round"]),
        ("cardStyle", &["outline", "raised", "flat"]),
        ("uiIcons", &["line", "bold"]),
        ("svcIcons", &["color", "mono"]),
        ("iconTile", &["square", "round", "none"]),
        ("sidebar", &["full", "icons"]),
        ("layout", &["overview", "focus", "compact", "custom"]),
        ("startPage", &["last", "dashboard", "issues", "performance", "storage", "backups", "containers", "network", "jobs", "lost", "cleanup", "updates", "laptop", "log", "settings"]),
    ];
    for (k, allowed) in choices {
        if let Some(v) = pick(k, allowed) { o.insert(k.into(), v); }
    }
    // the violet of the versions before 4.3 was the default, not a choice; chosen again after that it stays
    if i.get("design").and_then(Value::as_i64).unwrap_or(0) < 43 && o["accent"] == "violet" { o.insert("accent".into(), json!("copper")); }
    if let Some(s) = i.get("accentCustom").and_then(Value::as_str).filter(|s| s.is_empty() || is_hex(s)) {
        o.insert("accentCustom".into(), json!(s.to_ascii_lowercase()));
    }
    if let Some(n) = i.get("sideWidth").and_then(Value::as_i64) {
        o.insert("sideWidth".into(), json!(n.clamp(180, 340)));
    }
    if let Some(n) = i.get("fontScale").and_then(Value::as_i64).filter(|n| [90, 100, 110, 120].contains(n)) {
        o.insert("fontScale".into(), json!(n));
    }
    if let Some(c) = i.get("colors").and_then(Value::as_object) {
        let mut out = Map::new();
        for mode in ["dark", "light"] {
            if let Some(m) = c.get(mode).and_then(Value::as_object) {
                let keep: Map<String, Value> = m
                    .iter()
                    .filter_map(|(k, v)| {
                        let s = v.as_str()?;
                        (["bg", "side", "card", "line", "text", "muted"].contains(&k.as_str()) && is_hex(s)).then(|| (k.clone(), json!(s.to_ascii_lowercase())))
                    })
                    .collect();
                out.insert(mode.into(), Value::Object(keep));
            }
        }
        o.insert("colors".into(), Value::Object(out));
    }
    // The dashboard has 6 columns and fine rows since 4.3.2. A layout saved before that has no "grid": its 3 columns
    // become 6 and each old row becomes 3 fine rows, so every card keeps its size.
    let fine = i.get("grid").and_then(Value::as_i64) == Some(6);
    for (key, times, low, high) in [("spans", 2_i64, 1_i64, 6_i64), ("rows", 3, 2, 9)] {
        let Some(s) = i.get(key).and_then(Value::as_object) else { continue };
        let keep: Map<String, Value> = s
            .iter()
            .filter(|(k, _)| all.contains(&k.as_str()))
            .filter_map(|(k, v)| {
                let n = v.as_i64()?;
                let size = if fine { (low..=high).contains(&n).then_some(n) } else { (1..=3).contains(&n).then_some(n * times) }?;
                Some((k.clone(), json!(size)))
            })
            .collect();
        o.insert(key.into(), Value::Object(keep));
    }
    o.insert("grid".into(), json!(6));
    if let Some(v) = names("navOrder", Some(&PAGES)) { o.insert("navOrder".into(), json!(v)); }
    if let Some(v) = names("navHidden", Some(&PAGES)) {
        // Settings stays reachable whatever is saved
        o.insert("navHidden".into(), json!(v.into_iter().filter(|p| p != "settings").collect::<Vec<_>>()));
    }
    if let Some(v) = pick("lastPage", &PAGES) {
        o.insert("lastPage".into(), v);
    }
    if let Some(f) = i.get("filters").and_then(Value::as_object) {
        let small: Map<String, Value> = f.iter().take(20).filter(|(k, v)| k.len() < 40 && v.as_str().is_some_and(|s| s.len() < 80)).map(|(k, v)| (k.clone(), v.clone())).collect();
        o.insert("filters".into(), Value::Object(small));
    }
    if let Some(w) = i.get("window").and_then(Value::as_object) {
        let wv = w.get("w").and_then(Value::as_i64).map(|x| x.clamp(1024, 7680));
        let hv = w.get("h").and_then(Value::as_i64).map(|x| x.clamp(680, 4320));
        if let (Some(wv), Some(hv)) = (wv, hv) { o.insert("window".into(), json!({ "w": wv, "h": hv })); }
    }
}

/// #rrggbb only.
fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn summary_minutes(t: &str) -> Option<u32> {
    let (h, m) = t.split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// A corrupt prefs file is copied to prefs.json.bad and removed, so defaults are written clean.
/// Returns true when it was corrupt. Run once at start, before the store is opened.
pub fn backup_if_corrupt(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        // unreadable as text: corrupt only if the file exists
        if path.exists() {
            return copy_bad(path);
        }
        return false;
    };
    if serde_json::from_str::<Value>(&text).is_ok() {
        return false;
    }
    copy_bad(path)
}

fn copy_bad(path: &Path) -> bool {
    let mut bad = path.as_os_str().to_owned();
    bad.push(".bad");
    if std::fs::copy(path, std::path::PathBuf::from(bad)).is_ok() {
        let _ = std::fs::remove_file(path);
    }
    true
}

pub fn init(app: &AppHandle) {
    if let Ok(dir) = app.path().app_data_dir() {
        backup_if_corrupt(&dir.join(FILE));
    }
}

/// Merge a saved change into the current prefs: the ui object is merged key by key, the rest replaced.
pub fn merge_prefs(cur: &mut Value, input: &Value) {
    let (Some(c), Some(i)) = (cur.as_object_mut(), input.as_object()) else { return };
    for (k, v) in i {
        if k == "ui" {
            if let (Some(Value::Object(cu)), Some(vi)) = (c.get_mut("ui"), v.as_object()) {
                for (uk, uv) in vi {
                    cu.insert(uk.clone(), uv.clone());
                }
                continue;
            }
        }
        c.insert(k.clone(), v.clone());
    }
}

pub fn load(app: &AppHandle) -> Value {
    match app.store(FILE) {
        Ok(s) => {
            let p = clean(&s.get("prefs").unwrap_or(Value::Null));
            crate::rules::set_quiet(p["quietChecks"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default());
            p
        }
        Err(_) => defaults(),
    }
}

pub fn save(app: &AppHandle, input: Value) -> Result<Value, String> {
    let before = load(app);
    let merged = {
        let mut cur = before.clone();
        merge_prefs(&mut cur, &input);
        clean(&cur)
    };
    let s = app.store(FILE).map_err(|e| e.to_string())?;
    s.set("prefs", merged.clone());
    s.save().map_err(|e| e.to_string())?;
    // a new agent address needs its own key: the old key must not travel to another host
    if merged["agent"] != before["agent"] {
        crate::secret::clear()?;
    }
    Ok(merged)
}

pub fn close_to_tray(app: &AppHandle) -> bool {
    load(app).get("closeToTray").and_then(Value::as_bool).unwrap_or(true)
}

pub fn agent_address(app: &AppHandle) -> String {
    load(app).get("agent").and_then(Value::as_str).unwrap_or("").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handled_alerts_are_kept_and_checked() {
        let p = clean(&json!({ "muted": [{ "id": "container:web", "title": "x", "until": 0 }, { "id": "", "until": 0 }, { "id": "a" }, 5, { "id": "b", "until": -4 }] }));
        assert_eq!(p["muted"], json!([{ "id": "container:web", "title": "x", "until": 0 }, { "id": "b", "title": "b", "until": 0 }]));
        assert_eq!(clean(&json!({}))["muted"], json!([]));
    }
    #[test]
    fn bad_values_fall_back_and_good_ones_stay() {
        let p = clean(&json!({
            "agent": "ftp://x", "pollMinutes": 0, "repeatHours": 99, "closeToTray": false,
            "ui": { "cards": ["network", "evil", "system"], "accent": "pink", "density": "compact",
                    "window": { "w": 50, "h": 900 }, "filters": { "issues": "fail" } }
        }));
        assert_eq!(p["agent"], "");
        assert_eq!(p["pollMinutes"], 1);
        assert_eq!(p["repeatHours"], 24);
        assert_eq!(p["closeToTray"], false);
        assert_eq!(p["ui"]["cards"], json!(["network", "system", "storage", "services", "activity"]));
        assert_eq!(p["ui"]["accent"], "copper");
        assert_eq!(p["ui"]["density"], "compact");
        assert_eq!(p["ui"]["window"], json!({ "w": 1024, "h": 900 }));
        assert_eq!(p["ui"]["filters"]["issues"], "fail");
    }

    #[test]
    fn theme_and_layout_keys_are_checked() {
        let p = clean(&json!({ "ui": { "mode": "dark", "darkTheme": "midnight", "lightTheme": "neon", "accent": "custom", "accentCustom": "#AABBCC",
            "fontScale": 115, "colors": { "dark": { "bg": "#000000", "text": "red", "evil": "#ffffff" } }, "spans": { "services": 2, "system": 9, "x": 1 },
            "navOrder": ["log", "dashboard", "nope"], "navHidden": ["settings", "jobs"], "startPage": "storage", "radius": "round", "accentCustomX": 1 } }));
        let u = &p["ui"];
        assert_eq!(u["mode"], "dark");
        assert_eq!(u["darkTheme"], "midnight");
        assert_eq!(u["lightTheme"], "daylight");
        assert_eq!(u["accentCustom"], "#aabbcc");
        assert_eq!(u["fontScale"], 100);
        assert_eq!(u["colors"], json!({ "dark": { "bg": "#000000" } }));
        assert_eq!(u["spans"], json!({ "services": 4 }));
        assert_eq!(u["navOrder"], json!(["log", "dashboard"]));
        assert_eq!(u["navHidden"], json!(["jobs"]));
        assert_eq!(u["startPage"], "storage");
        assert_eq!(u["radius"], "round");
        assert!(u.get("accentCustomX").is_none());
    }

    #[test]
    fn own_settings_are_kept_and_checked() {
        let p = clean(&json!({ "updateFolder": r"\\nas\share\setups\", "names": { "Web-1": " My site | Shop ", "bad name": "x", "a": "" },
            "quietChecks": ["Memory Index", 5, ""], "laptopChecks": [{ "kind": "program", "value": "backup" }, { "kind": "script", "value": "x" },
            { "kind": "task", "value": "Copy", "title": "Nightly copy", "minutes": 99999, "okTo": 7 }] }));
        assert_eq!(p["updateFolder"], r"\\nas\share\setups");
        assert_eq!(p["names"], json!({ "web-1": "My site | Shop" }));
        assert_eq!(p["quietChecks"], json!(["memory index"]));
        assert_eq!(p["laptopChecks"], json!([{ "kind": "program", "value": "backup", "title": "backup", "minutes": 0, "okTo": 0 },
            { "kind": "task", "value": "Copy", "title": "Nightly copy", "minutes": 10080, "okTo": 7 }]));
        assert_eq!(clean(&p), p);
        for bad in ["relative\\x", "C:", r"\\nas", r"C:\a|b", "http://x", "C:\\a\nb"] {
            assert!(!folder_allowed(bad), "{bad}");
        }
        assert!(folder_allowed(r"D:\setups") && folder_allowed(r"\\192.168.1.10\share"));
        assert_eq!(clean(&json!({}))["agent"], "", "a new installation asks for the address");
    }

    #[test]
    fn fine_grid_is_stable() {
        let p = clean(&json!({ "ui": { "grid": 6, "added": ["gpu"], "cards": ["gpu"], "spans": { "gpu": 1, "cpu": 6, "apps": 7 },
            "rows": { "gpu": 2, "cpu": 1, "apps": 9 }, "darkTheme": "ocean", "lightTheme": "sand" } }));
        let u = &p["ui"];
        assert_eq!(u["spans"], json!({ "gpu": 1, "cpu": 6 }));
        assert_eq!(u["rows"], json!({ "gpu": 2, "apps": 9 }));
        assert_eq!((u["darkTheme"].as_str(), u["lightTheme"].as_str()), (Some("ocean"), Some("sand")));
        assert_eq!(u["added"], json!(["gpu"]));
        assert_eq!(u["grid"], 6);
        assert_eq!(clean(&p), p);
        // an old layout is converted once, never twice
        let old = clean(&json!({ "ui": { "spans": { "system": 1 }, "rows": { "system": 2 } } }));
        assert_eq!((&old["ui"]["spans"], &old["ui"]["rows"]), (&json!({ "system": 2 }), &json!({ "system": 6 })));
        assert_eq!(clean(&old), old);
    }

    #[test]
    fn dashboard_layout_is_kept_and_checked() {
        let p = clean(&json!({ "ui": { "cards": ["disks", "network", "evil"], "added": ["disks", "system", "x"], "layout": "custom",
            "spans": { "disks": 3, "network": 4 }, "rows": { "services": 3, "disks": 0, "top": 2 } } }));
        let u = &p["ui"];
        assert_eq!(u["cards"], json!(["disks", "network", "system", "storage", "services", "activity"]));
        assert_eq!(u["added"], json!(["disks"]));
        assert_eq!(u["spans"], json!({ "disks": 6 }));
        assert_eq!(u["rows"], json!({ "services": 9, "top": 6 }));
        assert_eq!(clean(&json!({}))["ui"]["added"], json!([]));
        assert_eq!(clean(&json!({ "ui": { "sideWidth": 900 } }))["ui"]["sideWidth"], 340);
        assert_eq!(clean(&json!({ "ui": { "sideWidth": "x" } }))["ui"]["sideWidth"], 232);
    }

    #[test]
    fn new_pages_and_background_are_kept() {
        let p = clean(&json!({ "ui": { "lastPage": "cleanup", "startPage": "updates", "background": "gradient" } }));
        assert_eq!(p["ui"]["lastPage"], "cleanup");
        assert_eq!(p["ui"]["startPage"], "updates");
        assert_eq!(p["ui"]["background"], "gradient");
        assert_eq!(clean(&json!({ "ui": { "background": "x" } }))["ui"]["background"], "solid");
    }

    #[test]
    fn saving_one_ui_key_keeps_the_others() {
        let mut cur = clean(&json!({ "ui": { "accent": "teal", "cards": ["network"], "hidden": ["activity"],
            "pinned": ["webshop"], "window": { "w": 1600, "h": 1000 } } }));
        merge_prefs(&mut cur, &json!({ "ui": { "lastPage": "issues" } }));
        let p = clean(&cur);
        assert_eq!(p["ui"]["lastPage"], "issues");
        assert_eq!(p["ui"]["accent"], "teal");
        assert_eq!(p["ui"]["cards"][0], "network");
        assert_eq!(p["ui"]["hidden"], json!(["activity"]));
        assert_eq!(p["ui"]["pinned"], json!(["webshop"]));
        assert_eq!(p["ui"]["window"], json!({ "w": 1600, "h": 1000 }));
    }

    #[test]
    fn corrupt_prefs_file_is_copied_to_bad() {
        let dir = std::env::temp_dir().join(format!("nasmon_prefs_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("prefs.json");
        assert!(!backup_if_corrupt(&f), "missing file is not corrupt");
        std::fs::write(&f, r#"{"prefs": {"agent": "http://10.0.0.5"}}"#).unwrap();
        assert!(!backup_if_corrupt(&f), "good file untouched");
        assert!(f.exists());
        std::fs::write(&f, "{ broken").unwrap();
        assert!(backup_if_corrupt(&f));
        assert_eq!(std::fs::read_to_string(dir.join("prefs.json.bad")).unwrap(), "{ broken");
        assert!(!f.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn agent_address_must_be_private_or_vpn() {
        for ok in [
            "http://192.168.1.10:30580", "https://10.1.2.3", "http://172.16.0.1:80", "http://172.31.255.1",
            "http://100.64.0.1", "http://100.127.9.9:5", "http://127.0.0.1:30580", "http://localhost:3000",
            "https://nas.tail1234.ts.net", "http://truenas.local:30580",
        ] {
            assert!(agent_allowed(ok), "{ok}");
            assert_eq!(clean(&json!({ "agent": ok }))["agent"], ok);
        }
        for bad in [
            "http://8.8.8.8", "https://example.com", "http://172.32.0.1", "http://172.15.0.1", "http://100.128.0.1",
            "http://100.63.0.1", "http://192.169.1.1", "http://11.0.0.1", "ftp://192.168.1.1", "192.168.1.1",
            "http://192.168.1.10@evil.com", "http://evil.com/192.168.1.10", "http://192.168.1.10.evil.com",
            "http://evil.ts.net.com", "http://.local", "http://192.168.1.10:99999", "http://192.168.1.10:", "http://",
        ] {
            assert!(!agent_allowed(bad), "{bad}");
            assert_eq!(clean(&json!({ "agent": bad }))["agent"], "", "{bad}");
        }
    }

    #[test]
    fn summary_time_parsed() {
        assert_eq!(summary_minutes("08:30"), Some(510));
        assert_eq!(summary_minutes("25:00"), None);
        assert_eq!(summary_minutes("x"), None);
    }
}
