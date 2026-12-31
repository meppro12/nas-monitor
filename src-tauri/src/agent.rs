//! Talks to the NAS Agent (port 30580): one light poll every minute, the live stream only while the
//! window is open, fix actions, read only views and app icons. Applies the notification rules after each poll.

use crate::rules::{self, Check, Clock, Kind, Level, Rules};
use crate::{notice, prefs, secret, Shared};
use base64::Engine;
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::watch;

const ACTIONS: [&str; 25] = [
    // NAS Agent 3.2
    "update.all", "app.start", "app.stop", "limits.set", "limit.box", "heal.set",
    "container.start", "container.stop", "container.restart", "pool.scrub", "dataset.snapshot", "watchdog.run", "job.run",
    // NAS Agent 3.0
    "container.remove", "update.app", "update.container", "update.check", "update.ignore", "disk.short", "disk.long",
    "issue.ack", "issue.snooze", "issue.unack", "cleanup.apply", "cleanup.weekly",
];
/// What an action may carry besides its target.
const EXTRA: [&str; 5] = ["confirm", "mode", "snapshot", "confirm_name", "preview_id"];
const VIEWS: [(&str, &str); 15] = [
    // NAS Agent 3.2
    ("backup", "/api/backup"),
    ("moment", "/api/moment"),
    // NAS Agent 3.1
    ("performance", "/api/performance"),
    ("internet", "/api/internet"),
    ("clients", "/api/clients"),
    ("snapshots", "/api/snapshots"),
    ("updates", "/api/updates"),
    ("cleanup", "/api/cleanup"),
    ("remove", "/api/remove"),
    ("range", "/api/history"),
    ("tasks", "/api/tasks"),
    ("history", "/api/history"),
    ("apps", "/api/apps"),
    ("lostspace", "/api/lostspace"),
    ("logtail", "/api/logtail"),
];

fn http() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    // the access code goes to the typed address only: no redirect to another place, no proxy of an office in between
    C.get_or_init(|| reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).no_proxy().connect_timeout(Duration::from_secs(8)).build().expect("http client"))
}

fn stream_switch() -> &'static (watch::Sender<bool>, watch::Receiver<bool>) {
    static S: OnceLock<(watch::Sender<bool>, watch::Receiver<bool>)> = OnceLock::new();
    S.get_or_init(|| watch::channel(false))
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn clock() -> Clock {
    let l = chrono::Local::now();
    use chrono::Timelike;
    Clock { now_ms: now_ms(), local_minutes: l.hour() * 60 + l.minute(), local_day: l.format("%Y-%m-%d").to_string() }
}

fn key() -> Result<String, String> {
    // a missing key and a broken Credential Manager are different messages
    secret::get()?.ok_or_else(|| "Paste the NAS Agent key in Settings first.".to_string())
}

fn state_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("rules_state.json"))
}

async fn get_json(app: &AppHandle, path: &str, timeout_s: u64) -> Result<Value, String> {
    let url = format!("{}{}", prefs::agent_address(app), path);
    let r = http().get(url).bearer_auth(key()?).timeout(Duration::from_secs(timeout_s)).send().await.map_err(|e| e.to_string())?;
    match r.status().as_u16() {
        200 => r.json().await.map_err(|e| e.to_string()),
        401 => Err("The NAS Agent refused the key. Paste it again in Settings.".into()),
        s => Err(format!("NAS Agent answered HTTP {s}")),
    }
}

// ---------------------------------------------------------------- poll and rules
pub fn start(app: AppHandle) {
    prefs::init(&app);
    notice::start(&app);
    {
        // notice state survives a restart; a missing or corrupt file starts empty
        let shared = app.state::<Shared>();
        let loaded = state_path(&app).map(|p| rules::load_state(&p));
        if let (Some(l), Ok(mut st)) = (loaded, shared.rules.lock()) {
            *st = l;
        };
    }
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            poll_once(&a).await;
            let mins = prefs::load(&a).get("pollMinutes").and_then(Value::as_u64).unwrap_or(1).clamp(1, 60);
            tokio::time::sleep(Duration::from_secs(mins * 60)).await;
        }
    });
    tauri::async_runtime::spawn(stream_loop(app));
}

/// Agent issues become checks. Each has a level, a plain cause and where it comes from.
/// What the person ignores or put off on this laptop: until 0 is for ever.
pub fn muted(p: &Value, id: &str, now_ms: i64) -> bool {
    p["muted"].as_array().is_some_and(|a| a.iter().any(|m| m["id"].as_str() == Some(id) && m["until"].as_i64().is_some_and(|u| u == 0 || u > now_ms)))
}

pub fn checks_from_issues(issues: &Value, p: &Value, now_ms: i64) -> Vec<Check> {
    issues
        .get("issues")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|i| {
                    let level = match i.get("level")?.as_str()? {
                        "fail" => Level::Fail,
                        "warn" => Level::Warn,
                        _ => return None,
                    };
                    // handled by the person: still on the list, but it sends no notice and the state is fine again
                    let quiet = i.get("ack").and_then(Value::as_bool).unwrap_or(false) || i.get("snoozed_until").is_some_and(Value::is_i64) || muted(p, i.get("id").and_then(Value::as_str).unwrap_or(""), now_ms);
                    let level = if quiet { Level::Ok } else { level };
                    Some(Check {
                        key: i.get("id")?.as_str()?.to_string(),
                        title: i.get("title").and_then(Value::as_str).unwrap_or("Problem").to_string(),
                        group: if quiet { rules::HANDLED.to_string() } else { i.get("source").and_then(Value::as_str).unwrap_or("").to_string() },
                        level,
                        detail: i.get("cause").and_then(Value::as_str).unwrap_or("").to_string(),
                        since: i.get("since").and_then(Value::as_i64).map(|s| s * 1000),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

static REQ: AtomicU64 = AtomicU64::new(0);
static COVERED: AtomicU64 = AtomicU64::new(0);
static SEQ: AtomicU64 = AtomicU64::new(0);
static APPLIED: AtomicU64 = AtomicU64::new(0);

fn poll_gate() -> &'static tokio::sync::Mutex<()> {
    static G: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    G.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// One poll at a time (timer, refresh, tray check, after an action). A caller that waited while a poll that
/// started after its request was running gets that result and does not poll again.
pub async fn poll_once(app: &AppHandle) {
    let req = REQ.fetch_add(1, Ordering::SeqCst) + 1;
    let _gate = poll_gate().lock().await;
    if COVERED.load(Ordering::SeqCst) >= req {
        return;
    }
    let upto = REQ.load(Ordering::SeqCst);
    let seq = SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    poll_inner(app, seq).await;
    COVERED.store(upto, Ordering::SeqCst);
}

async fn poll_inner(app: &AppHandle, seq: u64) {
    // no server chosen yet: nothing to ask, and nothing to warn about
    if prefs::agent_address(app).is_empty() {
        return;
    }
    let (all, issues) = tokio::join!(get_json(app, "/api/all?hours=1", 40), get_json(app, "/api/issues", 15));
    let p = prefs::load(app);
    let r = Rules {
        notice_after_min: p["noticeAfterMin"].as_i64().unwrap_or(10),
        repeat_hours: p["repeatHours"].as_i64().unwrap_or(0),
        summary_at: p["summaryAt"].as_str().and_then(prefs::summary_minutes).unwrap_or(510),
        quiet: if p["quietOn"].as_bool().unwrap_or(false) { p["quietFrom"].as_str().and_then(prefs::summary_minutes).zip(p["quietTo"].as_str().and_then(prefs::summary_minutes)) } else { None },
        paused: notice::paused(now_ms()) > 0,
        ..Rules::default()
    };
    // only a result newer than the one on screen may be applied
    if seq <= APPLIED.load(Ordering::SeqCst) {
        return;
    }
    APPLIED.store(seq, Ordering::SeqCst);
    // the data answered but the issue list failed: keep the last list and skip the rules for this poll,
    // otherwise an empty list would send a false "Fixed"
    let issues_missing = all.is_ok() && issues.is_err();
    let checks = match (&all, &issues) {
        (Ok(_), Ok(i)) => Some(checks_from_issues(i, &prefs::load(app), now_ms())),
        _ => None,
    };
    let shared = app.state::<Shared>();
    let prev_view = shared.view.lock().map(|v| v.clone()).unwrap_or(Value::Null);
    let notes = {
        let Ok(mut st) = shared.rules.lock() else { return };
        let clk = clock();
        let (next, notes) = if issues_missing {
            rules::answered_only(&st, &clk)
        } else {
            rules::evaluate(&st, checks.as_deref(), &clk, &r)
        };
        if next != *st {
            if let Some(path) = state_path(app) {
                let _ = rules::save_state(&path, &next);
            }
        }
        *st = next;
        notes
    };
    let (unreachable, slow) = shared.rules.lock().map(|s| (s.unreachable, s.slow)).unwrap_or_default();
    let kept = |k: &str| prev_view.get(k).cloned().unwrap_or(Value::Null);
    let issue_list = match &issues {
        Ok(i) => i.get("issues").cloned().unwrap_or(Value::Null),
        Err(_) if issues_missing => kept("issues"),
        Err(_) => Value::Null,
    };
    let job_list = match &issues {
        Ok(i) => i.get("jobs").cloned().unwrap_or(Value::Null),
        Err(_) if issues_missing => kept("jobs"),
        Err(_) => Value::Null,
    };
    if let Ok(mut v) = shared.view.lock() {
        *v = json!({
            "at": now_ms(),
            "agent": match &all { Ok(d) => json!({ "status": "ok", "data": d }), Err(e) => json!({ "status": "down", "error": e }) },
            "issues": issue_list,
            "jobs": job_list,
            "faults": shared.rules.lock().map(|s| json!(s.faults)).unwrap_or(Value::Null),
            "unreachable": unreachable,
            "slow": slow,
            "notes": notes,
        });
    }
    crate::tray::refresh(app);
    let on = |k: &str| p[k].as_bool().unwrap_or(true);
    // "Fixed" never wakes anyone up: during quiet hours it is only written in the history
    let hush = r.hush(clock().local_minutes);
    let wanted = |n: &rules::Note| on("notifications") && match n.kind {
        Kind::Cleared | Kind::Reachable => on("noticeFixed") && !hush,
        Kind::Summary => on("noticeSummary"),
        _ => true,
    };
    let marked: Vec<(rules::Note, bool)> = notes.iter().map(|n| (n.clone(), wanted(n))).collect();
    let due: Vec<rules::Note> = marked.iter().filter(|x| x.1).map(|x| x.0.clone()).collect();
    notice::add(app, now_ms(), &marked);
    // more than 3 due: 2 plus one line that counts the rest (all of them are already marked as noticed)
    for n in rules::to_send(&due).iter() {
        notice::show(app, notice::face(n.kind), &n.title, &n.body, on("noticeSound"));
    }
    let _ = app.emit("update", ());
}

/// Complete lines out of the byte buffer: split on the newline byte first, decode each whole line after,
/// so a multi-byte character cut between two chunks is never damaged. The unfinished tail stays in the buffer.
fn drain_lines(buf: &mut Vec<u8>) -> Vec<String> {
    let mut out = Vec::new();
    while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
        let line: Vec<u8> = buf.drain(..=pos).collect();
        let line = &line[..line.len() - 1];
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        out.push(String::from_utf8_lossy(line).into_owned());
    }
    out
}

// ---------------------------------------------------------------- live stream (window open only)
pub fn set_streaming(_app: &AppHandle, on: bool) {
    let _ = stream_switch().0.send(on);
}

async fn stream_loop(app: AppHandle) {
    let mut rx = stream_switch().1.clone();
    loop {
        while !*rx.borrow() {
            if rx.changed().await.is_err() {
                return;
            }
        }
        let url = format!("{}/api/stream", prefs::agent_address(&app));
        let k = match key() {
            Ok(k) => k,
            Err(_) => {
                tokio::time::sleep(Duration::from_secs(15)).await;
                continue;
            }
        };
        let connect = tokio::time::timeout(
            Duration::from_secs(10),
            http().get(url).bearer_auth(k).header("Accept", "text/event-stream").send(),
        );
        // the window hiding or showing while the connect is pending cancels it; the loop then starts over
        let res = tokio::select! {
            r = connect => r.ok().and_then(|r| r.ok()),
            changed = rx.changed() => {
                if changed.is_err() { return; }
                continue;
            }
        };
        if let Some(resp) = res.and_then(|r| r.error_for_status().ok()) {
            let _ = app.emit("stream", true);
            let mut body = resp.bytes_stream();
            let mut buf: Vec<u8> = Vec::new();
            loop {
                tokio::select! {
                    // the agent sends something every 5 s: 30 s of silence means the link is dead
                    chunk = tokio::time::timeout(Duration::from_secs(30), body.next()) => {
                        let Ok(Some(Ok(bytes))) = chunk else { break };
                        buf.extend_from_slice(&bytes);
                        for line in drain_lines(&mut buf) {
                            if let Some(data) = line.strip_prefix("data: ") {
                                if let Ok(v) = serde_json::from_str::<Value>(data) {
                                    let _ = app.emit("live", v);
                                }
                            }
                        }
                        if buf.len() > 1_000_000 { buf.clear(); }
                    }
                    changed = rx.changed() => {
                        if changed.is_err() || !*rx.borrow() { break; }
                    }
                }
            }
            let _ = app.emit("stream", false);
        }
        // the agent ends a stream after 30 min, or the link dropped: wait a little, then open it again
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

// ---------------------------------------------------------------- actions, views, icons
fn action_body(action: &str, target: &str, extra: Option<&Value>) -> Value {
    let mut b = json!({ "action": action, "target": target });
    for k in EXTRA {
        if let Some(v) = extra.and_then(|e| e.get(k)).filter(|v| v.is_boolean() || v.as_str().is_some_and(|s| s.len() <= 200)) {
            b[k] = v.clone();
        }
    }
    b
}

/// The list of what would be cleaned. Nothing changes on the server.
pub async fn cleanup_preview(app: &AppHandle, items: Vec<String>) -> Value {
    let key = match key() {
        Ok(k) => k,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    let url = format!("{}/api/cleanup/preview", prefs::agent_address(app));
    match http().post(url).bearer_auth(key).json(&json!({ "items": items })).timeout(Duration::from_secs(30)).send().await {
        Ok(r) => r.json().await.unwrap_or_else(|e| json!({ "ok": false, "error": e.to_string() })),
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    }
}

pub async fn action(app: &AppHandle, action: &str, target: &str, extra: Option<Value>) -> Value {
    if !ACTIONS.contains(&action) {
        return json!({ "ok": false, "text": "This action is not allowed." });
    }
    let target: String = target.chars().take(200).collect();
    let key = match key() {
        Ok(k) => k,
        Err(e) => return json!({ "ok": false, "text": e }),
    };
    let url = format!("{}/api/action", prefs::agent_address(app));
    let res = http()
        .post(url)
        .bearer_auth(key)
        .json(&action_body(action, &target, extra.as_ref()))
        .timeout(Duration::from_secs(320))
        .send()
        .await;
    let out = match res {
        Err(e) => json!({ "ok": false, "text": format!("The NAS Agent did not answer: {e}") }),
        Ok(r) => {
            let code = r.status().as_u16();
            let j: Value = r.json().await.unwrap_or_else(|_| json!({ "ok": false, "text": format!("HTTP {code}") }));
            let text = j.get("text").or_else(|| j.get("error")).and_then(Value::as_str).unwrap_or("").to_string();
            match code {
                429 => json!({ "ok": false, "wait": true, "text": if text.is_empty() { "Wait a minute and try again.".into() } else { text } }),
                403 => json!({ "ok": false, "oldAgent": true, "text": "The NAS Agent still asks for the old action code. Run Build 54 on the TrueNAS once." }),
                409 => json!({ "ok": false, "busy": true, "text": text }),
                _ => json!({ "ok": j.get("ok").and_then(Value::as_bool).unwrap_or(false), "text": text, "task": j.get("task").and_then(Value::as_bool).unwrap_or(false) }),
            }
        }
    };
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        poll_once(&a).await;
    });
    out
}

fn url_part(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn view_path(name: &str, path: &str, arg: Option<&str>) -> String {
    match (name, arg) {
        ("logtail" | "remove" | "snapshots", a) => format!("{path}?name={}", url_part(a.unwrap_or(""))),
        ("moment", a) => {
            let (t, m) = a.unwrap_or("").split_once('|').unwrap_or(("", ""));
            format!("{path}?t={}&minutes={}", url_part(t), url_part(m))
        }
        ("range", a) => format!("{path}?range={}", url_part(a.unwrap_or("1h"))),
        ("cleanup" | "backup", Some("again")) => format!("{path}?again=1"),
        _ => path.to_string(),
    }
}

pub async fn read_view(app: &AppHandle, name: &str, arg: Option<&str>) -> Value {
    let Some((_, path)) = VIEWS.iter().find(|(n, _)| *n == name) else {
        return json!({ "ok": false, "error": "unknown view" });
    };
    match get_json(app, &view_path(name, path, arg), if ["lostspace", "remove"].contains(&name) { 150 } else { 30 }).await {
        Ok(v) => v,
        Err(e) => json!({ "ok": false, "error": e }),
    }
}

/// App icon from the NAS (the agent keeps a copy of each app's own icon), as a data URL the window can show
/// without any internet link. None: the window draws the app's first letter.
pub async fn icon(app: &AppHandle, name: &str) -> Option<String> {
    // a found icon stays; a failed fetch is tried again after 10 minutes
    type Entry = (Option<String>, Instant);
    static CACHE: OnceLock<Mutex<HashMap<String, Entry>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    {
        let c = cache.lock().ok()?;
        if let Some((hit, at)) = c.get(name) {
            if hit.is_some() || at.elapsed() < Duration::from_secs(600) {
                return hit.clone();
            }
        }
    }
    let url = format!("{}/api/icon?name={}", prefs::agent_address(app), url_part(name));
    let got = async {
        let r = http().get(url).bearer_auth(key().ok()?).timeout(Duration::from_secs(10)).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        let mime = r.headers().get("content-type")?.to_str().ok()?.to_string();
        if !["image/png", "image/svg+xml", "image/webp", "image/jpeg"].contains(&mime.as_str()) {
            return None;
        }
        let bytes = r.bytes().await.ok()?;
        (bytes.len() < 300_000).then(|| format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
    }
    .await;
    if let Ok(mut c) = cache.lock() {
        c.insert(name.to_string(), (got.clone(), Instant::now()));
    }
    got
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_become_checks_and_bad_rows_are_dropped() {
        let v = json!({ "issues": [
            { "id": "doctor:Crawl4AI", "level": "fail", "title": "Crawl4AI", "cause": "Port refused", "source": "Doctor", "since": 1794000000 },
            { "id": "pool:data", "level": "warn", "title": "Pool data 81 % full" },
            { "level": "fail", "title": "no id" },
            { "id": "x", "level": "info", "title": "info only" },
            "not an object"
        ]});
        let c = checks_from_issues(&v, &Value::Null, 0);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].level, Level::Fail);
        assert_eq!(c[0].since, Some(1_794_000_000_000));
        assert_eq!(c[1].level, Level::Warn);
        assert!(checks_from_issues(&json!({}), &Value::Null, 0).is_empty());
    }

    #[test]
    fn handled_faults_leave_the_state_fine() {
        let c = checks_from_issues(&json!({ "issues": [
            { "id": "container:a", "level": "fail", "ack": true, "snoozed_until": null }, { "id": "container:b", "level": "fail", "ack": false, "snoozed_until": 1794000000 },
            { "id": "container:c", "level": "fail", "ack": false, "snoozed_until": null }, { "id": "d", "level": "fail" }, { "id": "e", "level": "warn" }, { "id": "f", "level": "fail" } ]}),
            &json!({ "muted": [{ "id": "d", "until": 0 }, { "id": "e", "until": 2000 }, { "id": "f", "until": 900 }] }), 1000);
        assert_eq!(c.iter().map(|x| x.level).collect::<Vec<_>>(), [Level::Ok, Level::Ok, Level::Fail, Level::Ok, Level::Ok, Level::Fail]);
    }

    #[test]
    fn only_known_fields_travel_with_an_action() {
        let b = action_body("container.remove", "web", Some(&json!({ "confirm": true, "mode": "all", "evil": 1, "confirm_name": "web", "preview_id": { "x": 1 } })));
        assert_eq!(b, json!({ "action": "container.remove", "target": "web", "confirm": true, "mode": "all", "confirm_name": "web" }));
        assert_eq!(view_path("range", "/api/history", Some("7d")), "/api/history?range=7d");
        assert_eq!(view_path("remove", "/api/remove", Some("a b")), "/api/remove?name=a%20b");
        assert_eq!(view_path("history", "/api/history", None), "/api/history");
    }

    #[test]
    fn stream_lines_split_on_bytes_before_decoding() {
        let text = "data: {\"a\":\"é\"}\n\n".as_bytes();
        let cut = text.iter().position(|b| *b == 0xC3).unwrap() + 1; // inside the two byte character
        let mut buf = Vec::new();
        buf.extend_from_slice(&text[..cut]);
        assert!(drain_lines(&mut buf).is_empty(), "no newline yet");
        buf.extend_from_slice(&text[cut..]);
        let lines = drain_lines(&mut buf);
        assert_eq!(lines[0], "data: {\"a\":\"é\"}");
        assert!(buf.is_empty());
        buf.extend_from_slice(b"data: 1\r\nrest");
        assert_eq!(drain_lines(&mut buf), vec!["data: 1".to_string()]);
        assert_eq!(buf, b"rest");
    }

    #[test]
    fn names_are_escaped_for_the_url() {
        assert_eq!(url_part("crawl4ai"), "crawl4ai");
        assert_eq!(url_part("a b&c=d"), "a%20b%26c%3Dd");
    }

    #[test]
    fn a_moment_and_a_new_look_at_the_backups() {
        assert_eq!(view_path("moment", "/api/moment", Some("1798480000|10")), "/api/moment?t=1798480000&minutes=10");
        assert_eq!(view_path("moment", "/api/moment", Some("1&x=2|3")), "/api/moment?t=1%26x%3D2&minutes=3");
        assert_eq!(view_path("backup", "/api/backup", Some("again")), "/api/backup?again=1");
        assert_eq!(view_path("backup", "/api/backup", None), "/api/backup");
    }
}
