//! Backup safety, what happened at a moment, the person's own limits, and the automatic restart. Only the restart changes anything,
//! and only for containers the person turned it on for.
use crate::util::*;
use crate::{cache, conf, re, sample, server};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

type R = Result<Value, String>;
const H: i64 = 3600;

// ---------------------------------------------------------------- backup safety
/// A folder with dated copies: at least 3 of the same name, apart from its numbers, on different days. Anything else is a copy made once by hand.
/// A data base and its files side by side are two rows of copies: the newest counts, and of those made together the biggest.
pub fn dumps(files: &[(String, u64, i64)], t: i64) -> Option<Value> {
    type F = (String, u64, i64);
    let ends = re!(r"(?i)\.(sql|tar|dump|bak|zip|7z|tgz|db|sqlite3?|json|pgdump|gz|zst|xz|bz2|gpg|enc|/)$");
    let mut by: HashMap<String, Vec<&F>> = HashMap::new();
    for f in files.iter().filter(|f| t - f.2 < 90 * 24 * H && hit(ends, &f.0)) { by.entry(re!(r"\d+").replace_all(&f.0, "#").into_owned()).or_default().push(f); }
    let mut rows: Vec<Vec<&F>> = by.into_values().filter(|v| { let mut d: Vec<i64> = v.iter().map(|f| f.2 / 86400).collect(); d.sort_unstable(); d.dedup(); d.len() >= 3 }).collect();
    for v in rows.iter_mut() { v.sort_by_key(|f| -f.2); }
    let newest = rows.iter().map(|v| v[0].2).max()?;
    let best = rows.into_iter().filter(|v| newest - v[0].2 < 2 * H).max_by_key(|v| v.iter().map(|f| f.1).max())?;
    let mut days: Vec<i64> = best.iter().map(|f| f.2 / 86400).collect();
    days.dedup();
    let mut gaps: Vec<i64> = days.windows(2).map(|w| (w[0] - w[1]) * 24).collect();
    gaps.sort_unstable();
    let every = gaps[gaps.len() / 2].max(24);
    let (new, before) = (best[0], best[1]);
    let age = (t - new.2) / H;
    let state = if new.1 < 200 { "empty" } else if age > every * 2 + 6 { "old" } else if before.1 > 10_000 && new.1 * 2 < before.1 { "small" } else { "ok" };
    Some(json!({ "newest": new.2, "name": new.0.trim_end_matches("./"), "size": new.1, "size_before": before.1, "count": best.len(), "every_h": every, "state": state }))
}
fn files(d: &Path) -> Vec<(String, u64, i64)> {
    let row = |e: std::fs::DirEntry| -> Option<(String, u64, i64)> {
        let m = e.metadata().ok()?;
        let at = |m: &std::fs::Metadata| m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|x| x.as_secs() as i64);
        let n = e.file_name().to_string_lossy().into_owned();
        if m.is_file() { return Some((n, m.len(), at(&m)?)); }
        // one folder per day: it counts as one copy
        if !m.is_dir() || !n.contains(|c: char| c.is_ascii_digit()) { return None; }
        let inside: Vec<std::fs::Metadata> = std::fs::read_dir(e.path()).ok()?.flatten().take(500).filter_map(|x| x.metadata().ok().filter(|m| m.is_file())).collect();
        Some((format!("{n}./"), inside.iter().map(|m| m.len()).sum(), inside.iter().filter_map(at).max()?))
    };
    std::fs::read_dir(d).into_iter().flatten().flatten().take(5000).filter_map(row).collect()
}
fn dirs(d: &Path) -> Vec<String> {
    std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path().to_string_lossy().into_owned()).collect()
}
/// "/mnt/tank/backups/web" is "backups/web" for a person.
fn short_path(f: &str) -> String {
    f.strip_prefix("/mnt/").and_then(|x| x.split_once('/')).map_or(f, |x| x.1).to_string()
}
pub fn backup() -> R {
    let t = now() as i64;
    let mut look: Vec<String> = vec![];
    let aside = conf::file("set_aside_folder").map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    for a in conf::folders("backup_folders").iter().flat_map(|d| dirs(&p(d))).filter(|a| *a != aside) { look.extend(dirs(Path::new(&a))); look.push(a); }
    for a in conf::file("apps_folder").map(|f| dirs(&f)).unwrap_or_default() { for b in ["backups", "backup"] { let d = format!("{a}/{b}"); if Path::new(&d).is_dir() { look.push(d); } } }
    look.sort();
    look.dedup();
    let root = p("").to_string_lossy().into_owned();
    let copies: Vec<Value> = look.iter().filter_map(|d| { let mut v = dumps(&files(Path::new(d)), t)?; v["folder"] = json!(d.strip_prefix(&root).unwrap_or(d)); Some(v) }).collect();
    let s = cache::get("storage", 300.0, server::storage);
    let sets: Vec<Value> = arr(&s, "datasets").iter().filter(|d| { let n = st(d, "name"); n.contains('/') && !n.starts_with("boot-pool") && !n.contains("/.") && !n.contains("ix-apps") }).map(|d| {
        let n = d["snapshots"]["newest"].as_i64();
        json!({ "name": d["name"], "used": d["used"], "newest": n, "count": d["snapshots"]["count"], "state": match n { None => "none", Some(x) if t - x > 48 * H => "old", _ => "ok" } })
    }).collect();
    let ms = |v: &Value| v["$date"].as_i64().map(|x| x / 1000);
    let q = midclt("cloudsync.query", &[], 30)?;
    let cloud = q.as_array().into_iter().flatten().map(|c| {
            let (state, end) = (st(&c["job"], "state"), ms(&c["job"]["time_finished"]));
            json!({ "id": c["id"], "name": c["description"], "enabled": c["enabled"], "direction": c["direction"], "path": c["path"], "last": end, "result": state, "error": cut(&mask(st(&c["job"], "error")), 300),
                "state": if c["enabled"] != true { "off" } else if state == "FAILED" || state == "ABORTED" { "failed" } else if state == "RUNNING" { "running" } else { match end { None => "never", Some(x) if t - x > 8 * 24 * H => "old", _ => "ok" } } })
        }).collect::<Vec<_>>();
    let repl: Vec<Value> = midclt("replication.query", &[], 30).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default().iter().map(|r| json!({ "name": r["name"], "enabled": r["enabled"], "result": r["state"]["state"], "last": ms(&r["state"]["datetime"]),
        "state": if r["enabled"] != true { "off" } else if st(&r["state"], "state") == "ERROR" { "failed" } else { "ok" } })).collect();
    // one disk without a partner: a broken disk takes everything on it, snapshots too
    let single: Vec<Value> = arr(&s, "pools").iter().filter(|q| st(q, "name") != "boot-pool").filter(|q| { let d = arr(q, "devices"); !d.is_empty() && !d.iter().any(|x| { let n = st(x, "name"); n.starts_with("mirror") || n.starts_with("raidz") || n.starts_with("draid") }) })
        .map(|q| json!({ "pool": q["name"], "disks": arr(q, "devices").iter().filter_map(|d| server::base_disk(st(d, "name"))).collect::<Vec<_>>() })).collect();
    Ok(json!({ "ok": true, "t": t, "datasets": sets, "copies": copies, "cloud": cloud, "replication": repl, "single_disk": single }))
}

// ---------------------------------------------------------------- what happened: container events and TrueNAS jobs
struct Ev { t: i64, text: String, kind: &'static str }
static EVENTS: Mutex<VecDeque<(i64, String, String, String)>> = Mutex::new(VecDeque::new());
fn events<T>(f: impl FnOnce(&mut VecDeque<(i64, String, String, String)>) -> T) -> T {
    f(&mut EVENTS.lock().unwrap_or_else(|e| e.into_inner()))
}
const EVENTS_N: usize = 3000;
/// One line of docker events: action, name, exit code.
pub fn note_event(line: &str, t: i64) -> bool {
    let f: Vec<&str> = line.split('\t').collect();
    let a = f[0].split(':').next().unwrap_or("").trim();
    if !["start", "die", "stop", "oom", "destroy", "create"].contains(&a) || f.len() < 2 { return false; }
    events(|q| { q.push_back((t, a.into(), clean(f[1], 100), clean(f.get(2).copied().unwrap_or(""), 10))); while q.len() > EVENTS_N { q.pop_front(); } });
    true
}
/// Stopped by hand or by a tool, not by a fault: docker says "stop" only then.
pub fn stopped_on_purpose(name: &str) -> bool {
    events(|q| q.iter().rev().find(|e| e.2 == name && ["start", "stop", "oom"].contains(&e.1.as_str())).is_some_and(|e| e.1 == "stop"))
}
/// The heaviest containers of each minute, two days: who made the spike.
type Top = (i64, Vec<(String, f64)>, Vec<(String, f64)>);
static TOP: Mutex<VecDeque<Top>> = Mutex::new(VecDeque::new());
fn tops<T>(f: impl FnOnce(&mut VecDeque<Top>) -> T) -> T {
    f(&mut TOP.lock().unwrap_or_else(|e| e.into_inner()))
}
fn note_top(per: &HashMap<String, Value>) {
    let best = |k: &str, min: f64| { let mut v: Vec<(String, f64)> = per.iter().filter_map(|(n, x)| Some((n.clone(), x[k].as_f64().filter(|a| *a >= min)?))).collect(); v.sort_by(|a, b| b.1.total_cmp(&a.1)); v.truncate(3); v };
    let row = (now() as i64, best("cpu", 1.0), best("mem", 1.0));
    tops(|q| { q.push_back(row); while q.len() > 2880 { q.pop_front(); } });
}
pub fn save() {
    let v: Vec<Value> = events(|q| q.iter().map(|e| json!([e.0, e.1, e.2, e.3])).collect());
    let w: Vec<Value> = tops(|q| q.iter().map(|x| json!([x.0, x.1, x.2])).collect());
    if !v.is_empty() || !w.is_empty() { write_json(&here("moments.json"), &json!({ "events": v, "top": w })); }
}
pub fn load() {
    let Some(v) = read_json(&here("moments.json")) else { return };
    let t = now() as i64;
    let s = |x: &Value| x.as_str().unwrap_or("").to_string();
    let e: VecDeque<_> = arr(&v, "events").iter().filter_map(|x| Some((x[0].as_i64().filter(|a| *a <= t)?, s(&x[1]), s(&x[2]), s(&x[3])))).collect();
    let pairs = |x: &Value| x.as_array().into_iter().flatten().filter_map(|y| Some((y[0].as_str()?.to_string(), y[1].as_f64()?))).collect::<Vec<_>>();
    let w: VecDeque<_> = arr(&v, "top").iter().filter_map(|x| Some((x[0].as_i64().filter(|a| *a <= t)?, pairs(&x[1]), pairs(&x[2])))).collect();
    events(|q| *q = e);
    tops(|q| *q = w);
}
/// What TrueNAS itself worked on: updates of apps, copies, scrubs.
pub fn truenas_jobs() -> R {
    let v = midclt("core.get_jobs", &[json!([]), json!({ "order_by": ["-id"], "limit": 200 })], 30)?;
    let keep = re!(r"^(app\.|cloudsync\.sync|pool\.scrub|replication\.run|update\.|cronjob\.run|catalog\.|pool\.dataset|system\.)");
    let ms = |v: &Value| v["$date"].as_i64().map(|x| x / 1000);
    Ok(json!(v.as_array().into_iter().flatten().filter(|j| hit(keep, st(j, "method"))).map(|j| json!({ "method": j["method"], "target": j["arguments"][0].as_str().map(|s| clean(s, 80)), "state": j["state"],
        "start": ms(&j["time_started"]), "end": ms(&j["time_finished"]), "percent": j["progress"]["percent"], "step": cut(&mask(st(&j["progress"], "description")), 160), "error": cut(&mask(st(j, "error")), 300) })).collect::<Vec<_>>()))
}
pub fn job_words(j: &Value) -> String {
    let w = match st(j, "method") { "app.upgrade" => "Update of", "app.start" => "Start of", "app.stop" => "Stop of", "app.redeploy" => "Restart of", "app.pull_images" => "New images for", "app.delete" => "Removal of", "app.create" => "Installation of", "app.update" => "Change of",
        m if m.starts_with("cloudsync") => return "Copy to the cloud".into(), m if m.starts_with("pool.scrub") => return "Scrub".into(), "cronjob.run" => return "Scheduled job".into(), m => return format!("TrueNAS: {m}") };
    format!("{w} {}", st(j, "target"))
}
fn happened(from: i64, to: i64) -> Vec<Value> {
    let mut v: Vec<Ev> = events(|q| q.iter().filter(|e| e.0 >= from && e.0 <= to).map(|e| {
        let (x, k) = match e.1.as_str() { "start" => ("started".to_string(), "ok"), "stop" => ("was stopped".into(), "info"), "oom" => ("ran out of memory".into(), "fail"), "create" => ("was created".into(), "info"), "destroy" => ("was removed".into(), "info"),
            _ => (if ["", "0"].contains(&e.3.as_str()) { "ended".into() } else { format!("ended with code {}", e.3) }, if ["", "0", "143", "137"].contains(&e.3.as_str()) { "info" } else { "fail" }) };
        Ev { t: e.0, text: format!("{} {x}", e.2), kind: k }
    }).collect());
    for j in cache::get("truenas_jobs", 60.0, truenas_jobs).as_array().into_iter().flatten() {
        let w = job_words(j);
        if let Some(a) = j["start"].as_i64().filter(|a| *a >= from && *a <= to) { v.push(Ev { t: a, text: format!("{w}: started"), kind: "info" }); }
        if let Some(b) = j["end"].as_i64().filter(|b| *b >= from && *b <= to) { let ok = st(j, "state") == "SUCCESS"; v.push(Ev { t: b, text: if ok { format!("{w}: done") } else { format!("{w}: {} {}", st(j, "state").to_lowercase(), cut(st(j, "error"), 160)) }, kind: if ok { "ok" } else { "fail" } }); }
    }
    for a in server::activity().as_array().into_iter().flatten() {
        if let Some(t) = local_ts(st(a, "time"), "%Y-%m-%d %H:%M").filter(|t| *t >= from - 59 && *t <= to) {
            let s = if st(a, "action").is_empty() { cut(st(a, "text"), 200) } else { format!("NAS Monitor: {} {}", st(a, "action"), st(a, "target")) };
            // the same action stands in both logs
            if st(a, "action").is_empty() && s.starts_with("NAS Monitor:") { continue; }
            v.push(Ev { t, text: s, kind: if a["ok"] == false || st(a, "text").contains("to FAIL") { "fail" } else { "info" } });
        }
    }
    v.sort_by_key(|e| e.t);
    v.truncate(200);
    v.into_iter().map(|e| json!({ "t": e.t, "text": e.text, "kind": e.kind })).collect()
}
pub fn moment(t: i64, minutes: i64) -> Value {
    let m = minutes.clamp(2, 720) * 60;
    let top = tops(|q| q.iter().filter(|x| (x.0 - t).abs() <= 180).min_by_key(|x| (x.0 - t).abs()).cloned());
    let first = events(|q| q.front().map(|e| e.0));
    let pair = |v: &[(String, f64)]| v.iter().map(|x| json!({ "name": x.0, "v": x.1 })).collect::<Vec<_>>();
    json!({ "ok": true, "t": t, "from": t - m, "to": t + m, "events": happened(t - m, t + m), "cpu": top.as_ref().map(|x| pair(&x.1)), "mem": top.as_ref().map(|x| pair(&x.2)), "top_at": top.map(|x| x.0), "since": first })
}

// ---------------------------------------------------------------- the person's own limits
/// 0 is off. ram: GB that must stay free; the rest: the reading that is too much, for so many minutes.
pub fn limits() -> Value {
    let mut d = json!({ "cpu": 0, "temp": 85, "ram": 1.5, "pool": 85, "minutes": 10, "box": {} });
    if let Some(v) = read_json(&here("limits.json")) { for (k, x) in v.as_object().into_iter().flatten() { if d.get(k).is_some() { d[k] = x.clone(); } } }
    d
}
pub fn set_limits(text: &str) -> Result<String, String> {
    let mut l = limits();
    for part in text.split(';').filter(|x| !x.is_empty()) {
        let (k, v) = part.split_once('=').ok_or("write name=value")?;
        let x: f64 = v.parse().ok().filter(|x: &f64| x.is_finite()).ok_or(format!("{k} is not a number"))?;
        let (lo, hi) = match k { "cpu" => (20.0, 100.0), "temp" => (40.0, 110.0), "ram" => (0.2, 64.0), "pool" => (50.0, 99.0), "minutes" => (1.0, 120.0), _ => return Err(format!("unknown limit {}", clean(k, 20))) };
        l[k] = json!(if x <= 0.0 && k != "minutes" { 0.0 } else { x.clamp(lo, hi) });
    }
    write_json(&here("limits.json"), &l);
    cache::drop_key("issues");
    Ok("limits saved".into())
}
/// "name|4": this container may use 4 GB; 0 takes the limit away.
pub fn set_box(text: &str) -> Result<String, String> {
    let (n, v) = text.rsplit_once('|').ok_or("write name|GB")?;
    if !valid_name(n) { return Err("invalid container name".into()); }
    let x: f64 = v.parse().ok().filter(|x: &f64| x.is_finite() && *x >= 0.0 && *x < 1000.0).ok_or("not a number")?;
    let mut l = limits();
    if let Some(m) = l["box"].as_object_mut() { if x > 0.0 { m.insert(n.into(), json!(x)); } else { m.remove(n); } }
    write_json(&here("limits.json"), &l);
    cache::drop_key("issues");
    Ok(if x > 0.0 { format!("{n}: a warning above {x} GB") } else { format!("{n}: no memory limit") })
}
/// Too much in every reading of the last minutes: (key, value now, limit).
pub fn over(rows: &[Value], l: &Value, t: i64) -> Vec<(&'static str, f64, f64)> {
    let m = l["minutes"].as_f64().unwrap_or(10.0) as i64 * 60;
    let r: Vec<&Value> = rows.iter().filter(|x| x["t"].as_i64().unwrap_or(0) >= t - m - 25).collect();
    if (r.len() as i64) < (m / 30 * 8 / 10).max(2) { return vec![]; }
    ["cpu", "temp"].into_iter().filter_map(|k| {
        let lim = l[k].as_f64().filter(|x| *x > 0.0)?;
        let v: Vec<f64> = r.iter().filter_map(|x| x[k].as_f64()).collect();
        (v.len() == r.len() && v.iter().all(|x| *x > lim)).then(|| (k, *v.last().unwrap_or(&0.0), lim))
    }).collect()
}

// ---------------------------------------------------------------- automatic restart
static HEAL: Mutex<Option<BTreeMap<String, Heal>>> = Mutex::new(None);
#[derive(Clone, Default)]
pub struct Heal { bad_since: f64, tries: Vec<f64>, gave_up: bool }
pub const TRIES: usize = 3;
pub fn healed() -> Vec<String> {
    read_json(&here("heal.json")).and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())).unwrap_or_default()
}
pub fn set_heal(text: &str) -> Result<String, String> {
    let (n, on) = text.rsplit_once('|').ok_or("write name|on")?;
    if !valid_name(n) { return Err("invalid container name".into()); }
    let mut v = healed();
    v.retain(|x| x != n);
    if on == "on" { v.push(n.into()); v.sort(); }
    write_json(&here("heal.json"), &json!(v));
    if let Some(m) = HEAL.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { m.remove(n); }
    cache::drop_key("issues");
    Ok(if on == "on" { format!("{n} is started again by itself when it fails, at most {TRIES} times in an hour") } else { format!("{n} is no longer started by itself") })
}
/// What to do with one container now. Bad for 90 seconds, then a restart, then 3 minutes of rest; after 3 in an hour it stops trying.
pub fn decide(h: &mut Heal, bad: bool, t: f64) -> bool {
    if !bad { h.bad_since = 0.0; if h.tries.iter().all(|x| t - x > 3600.0) { h.tries.clear(); h.gave_up = false; } return false; }
    if h.bad_since == 0.0 { h.bad_since = t; }
    h.tries.retain(|x| t - x <= 3600.0);
    if h.tries.len() >= TRIES { h.gave_up = true; return false; }
    if t - h.bad_since < 90.0 || h.tries.last().is_some_and(|x| t - x < 180.0) { return false; }
    h.tries.push(t);
    true
}
pub fn gave_up() -> Vec<String> {
    HEAL.lock().unwrap_or_else(|e| e.into_inner()).iter().flatten().filter(|x| x.1.gave_up).map(|x| x.0.clone()).collect()
}
fn heal(t: f64) {
    let on = healed();
    // an update or a clean up is at work: a container that is away then is no fault
    if on.is_empty() || crate::actions::busy() { return; }
    let rows = cache::get("containers", 30.0, server::containers);
    let mut todo = vec![];
    {
        let mut g = HEAL.lock().unwrap_or_else(|e| e.into_inner());
        let m = g.get_or_insert_with(BTreeMap::new);
        for c in rows.as_array().into_iter().flatten().filter(|c| on.iter().any(|n| n == st(c, "name"))) {
            let n = st(c, "name");
            let bad = (st(c, "state") != "running" && st(c, "state") != "restarting" && st(c, "state") != "paused" && !stopped_on_purpose(n)) || st(c, "health") == "unhealthy";
            if decide(m.entry(n.into()).or_default(), bad, t) { todo.push(n.to_string()); }
        }
    }
    for n in todo {
        let r = run(&["docker", "restart", &n], 150);
        crate::actions::record("auto.restart", &n, r.ok(), &if r.ok() { "it had failed".to_string() } else { r.said(200) });
        cache::drop_key("containers");
        cache::drop_key("issues");
    }
}
pub fn start() {
    load();
    std::thread::spawn(|| {
        let mut prev = HashMap::new();
        let mut last = 0.0;
        loop {
            let t = now();
            if t - last >= 58.0 { last = t; note_top(&sample::per_container(&mut prev)); }
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| heal(t)));
            std::thread::sleep(Duration::from_secs(if std::env::var("NAS_AGENT_FAST").is_ok() { 1 } else { 15 }));
        }
    });
}

// ---------------------------------------------------------------- alerts of this file
fn boxes_seen(app: &str) -> bool {
    sample::seen_like(&format!("ix-{app}-"))
}
type Alert = (String, &'static str, String, String, &'static str, Vec<(&'static str, String, String)>);
pub fn alerts() -> Vec<Alert> {
    let mut v: Vec<Alert> = vec![];
    let b = cache::good("backup");
    // an age, not a clock: the server and the laptop may not agree on the time
    let age = |x: &Value| x.as_i64().map(|a| { let h = (now() as i64 - a).max(0) / H; if h < 48 { format!("{h} hours") } else { format!("{} days", h / 24) } }).unwrap_or("not known".into());
    for c in arr(&b, "cloud") {
        let n = st(c, "name");
        let why = match st(c, "state") { "failed" => format!("The last copy did not work. {}", st(c, "error")), "old" => format!("The last copy is {} old.", age(&c["last"])), "never" => "It has never run.".into(), _ => continue };
        v.push((format!("backup:cloud:{}", c["id"]), "fail", format!("Copy to the cloud: {n}"), why, "Backup", vec![]));
    }
    for c in arr(&b, "copies") {
        let f = st(c, "folder");
        let short = short_path(f);
        let why = match st(c, "state") { "old" => format!("The newest copy is {} old. Usually there is a new one every {}.", age(&c["newest"]), match c["every_h"].as_i64().unwrap_or(24) { h if h < 36 => "day".to_string(), h => format!("{} days", h / 24) }), "empty" => format!("The newest copy {} is empty.", st(c, "name")), "small" => format!("The newest copy {} is less than half the size of the one before.", st(c, "name")), _ => continue };
        v.push((format!("backup:copy:{short}"), if st(c, "state") == "small" { "warn" } else { "fail" }, format!("Backup {short}"), why, "Backup", vec![]));
    }
    // an installed app that does not run; while TrueNAS works on it, it is not a fault
    let busy: Vec<String> = cache::good("truenas_jobs").as_array().into_iter().flatten().filter(|j| ["RUNNING", "WAITING"].contains(&st(j, "state"))).map(|j| st(j, "target").to_string()).collect();
    let was: Vec<String> = read_json(&here("apps_down.json")).and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())).unwrap_or_default();
    let mut down = was.clone();
    for a in arr(&cache::good("apps"), "truenas") {
        let (n, s) = (st(a, "name"), st(a, "state"));
        if s == "RUNNING" { down.retain(|d| d != n); continue; }
        if s.is_empty() || busy.iter().any(|b| b == n) { continue; }
        // it ran a short while ago: a fault, and it stays one until it runs again. Off for longer: only to check
        if !down.iter().any(|d| d == n) && boxes_seen(n) { down.push(n.into()); }
        let (l, why) = match s { "STOPPED" => (if down.iter().any(|d| d == n) { "fail" } else { "warn" }, "The app is installed but it is stopped, and its containers are gone."), "CRASHED" => ("fail", "TrueNAS says the app has crashed."), "DEPLOYING" => ("warn", "TrueNAS is still starting it."), _ => ("warn", "TrueNAS does not say that it runs.") };
        v.push((format!("app:{n}"), l, format!("{n} is {}", if s == "DEPLOYING" { "still starting".into() } else { s.to_lowercase() }), why.into(), "TrueNAS", if s == "DEPLOYING" { vec![] } else { vec![("app.start", n.into(), format!("Start {n}"))] }));
    }
    if down != was { write_json(&here("apps_down.json"), &json!(down)); }
    let l = limits();
    for (k, x, lim) in over(&sample::recent(), &l, now() as i64) {
        let (w, u) = if k == "cpu" { ("Processor", "%") } else { ("Temperature", "C") };
        v.push((format!("limit:{k}"), "warn", format!("{w} above your limit"), format!("{x} {u}, and above {lim} {u} for {} minutes.", l["minutes"].as_f64().unwrap_or(10.0)), "Your limit", vec![]));
    }
    let boxes = cache::good("containers");
    let stats = cache::good("cstats");
    for (n, g) in l["box"].as_object().into_iter().flatten() {
        let used = stats[n]["mem"].as_f64().unwrap_or(0.0) / 1073741824.0;
        if used > g.as_f64().unwrap_or(f64::MAX) { v.push((format!("limit:box:{n}"), "warn", format!("{n} uses too much memory"), format!("{used:.1} GB, your limit is {} GB.", g.as_f64().unwrap_or(0.0)), "Your limit", vec![("container.restart", n.clone(), format!("Restart {n}"))])); }
    }
    for n in gave_up() {
        if boxes.as_array().into_iter().flatten().any(|c| st(c, "name") == n) { v.push((format!("heal:{n}"), "fail", format!("{n} keeps failing"), format!("It was restarted {TRIES} times in an hour and still fails. It is left alone now: look at its log."), "Automatic restart", vec![("log.tail", n.clone(), "Show log".into())])); }
    }
    v
}
pub fn settings() -> Value {
    let mut o = Map::new();
    o.insert("limits".into(), limits());
    o.insert("heal".into(), json!(healed()));
    Value::Object(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: i64 = 1_800_000_000;
    #[test]
    fn dated_copies_are_found_and_judged() {
        let f = |n: &str, s: u64, days: i64| (n.to_string(), s, T - days * 86400 - 3600);
        let good: Vec<_> = (0..5).map(|d| f(&format!("db-{d}.sql.gz"), 50_000, d)).collect();
        let v = dumps(&good, T).unwrap();
        assert_eq!((v["state"].as_str(), v["every_h"].as_i64(), v["count"].as_u64()), (Some("ok"), Some(24), Some(5)));
        let old: Vec<_> = (4..9).map(|d| f(&format!("db-{d}.sql.gz"), 50_000, d)).collect();
        assert_eq!(dumps(&old, T).unwrap()["state"], "old");
        let mut x = good.clone(); x[0].1 = 20;
        assert_eq!(dumps(&x, T).unwrap()["state"], "empty");
        x[0].1 = 20_000;
        assert_eq!(dumps(&x, T).unwrap()["state"], "small");
        assert!(dumps(&good[..2], T).is_none(), "two copies are not a routine");
        assert!(dumps(&(0..5).map(|d| f("readme", 10, d)).collect::<Vec<_>>(), T).is_none());
        let mut two = good.clone(); two.extend((0..5).map(|d| f(&format!("db-{d}-files.tar"), 900, d))); two.extend((0..5).map(|d| f(&format!("db-{d}-private.tar"), 90_000, d)));
        let v = dumps(&two, T).unwrap();
        assert_eq!((v["state"].as_str(), v["size"].as_u64()), (Some("ok"), Some(90_000)), "files beside a data base are not a copy that shrank");
        let folders: Vec<_> = (0..4).map(|d| f(&format!("2026-12-{:02}./", 27 - d), 7_000, d)).collect();
        assert_eq!(dumps(&folders, T).unwrap()["count"], 4, "one folder per day");
        let week: Vec<_> = (0..5).map(|d| f(&format!("w{d}.tar"), 9_000, d * 7 + 5)).collect();
        assert_eq!(dumps(&week, T).unwrap()["state"], "ok", "a weekly copy is not late after 5 days");
    }
    #[test]
    fn restart_waits_rests_and_gives_up() {
        let mut h = Heal::default();
        assert!(!decide(&mut h, true, 1000.0) && !decide(&mut h, true, 1060.0));
        assert!(decide(&mut h, true, 1095.0) && !decide(&mut h, true, 1100.0), "one, then a rest");
        assert!(decide(&mut h, true, 1300.0) && decide(&mut h, true, 1500.0));
        assert!(!decide(&mut h, true, 1700.0) && h.gave_up, "after 3 it stops");
        assert!(!decide(&mut h, false, 1800.0) && h.gave_up);
        assert!(!decide(&mut h, false, 6000.0) && !h.gave_up, "well for an hour: counted from zero");
    }
    #[test]
    fn limits_need_the_whole_time() {
        let l = json!({ "cpu": 80, "temp": 0, "minutes": 5 });
        let r = |v: &dyn Fn(i64) -> f64| (0..20).map(|i| json!({ "t": T - i * 30, "cpu": v(i), "temp": 99 })).rev().collect::<Vec<_>>();
        assert_eq!(over(&r(&|_| 95.0), &l, T), vec![("cpu", 95.0, 80.0)]);
        assert!(over(&r(&|i| if i == 3 { 10.0 } else { 95.0 }), &l, T).is_empty());
        assert!(over(&r(&|_| 95.0)[15..], &l, T).is_empty(), "too few readings");
    }
    #[test]
    fn events_tell_a_stop_from_a_crash() {
        assert!(note_event("start\tzz1\t", T) && note_event("die\tzz1\t1", T + 5) && !note_event("exec_start: x\tzz1\t", T));
        assert!(!stopped_on_purpose("zz1"));
        note_event("start\tzz1\t", T + 9); note_event("die\tzz1\t0", T + 10); note_event("stop\tzz1\t", T + 10);
        assert!(stopped_on_purpose("zz1"));
        note_event("start\tzz1\t", T + 20);
        assert!(!stopped_on_purpose("zz1"));
    }
}
