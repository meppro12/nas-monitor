//! Every open problem with its cause, since when, and safe actions. Acknowledge and snooze are kept here.
use crate::util::*;
use crate::{cache, conf, sample, server};
use serde_json::{json, Map, Value};
use std::sync::Mutex;

pub fn parse_health(t: &str) -> (String, Vec<(String, String, String)>) {
    let (mut checked, mut rows) = (String::new(), vec![]);
    let mut whole: Vec<String> = vec![];
    for l in t.lines() {
        // a detail with line breaks tears a row: put it together again
        match whole.last_mut() { Some(p) if p.starts_with('|') && !p.trim_end().ends_with('|') && !l.trim().is_empty() => { p.push(' '); p.push_str(l.trim()); } _ => whole.push(l.into()) }
    }
    for l in whole.iter().map(String::as_str) {
        if let Some(x) = l.strip_prefix("Checked ") { checked = x.split(" by ").next().unwrap_or("").trim().into(); }
        if !l.starts_with('|') { continue; }
        let c: Vec<&str> = l.trim().trim_matches('|').split('|').map(str::trim).collect();
        if c.len() < 3 || c[0].is_empty() || c[0] == "Check" || c[0].chars().all(|x| "-: ".contains(x)) { continue; }
        rows.push((c[0].into(), c[1].to_uppercase(), c[2..].join(" | ").split_whitespace().collect::<Vec<_>>().join(" ")));
    }
    (checked, rows)
}
fn btn(a: &str, t: &str, l: &str) -> Value {
    json!({ "action": a, "target": t, "label": l })
}
pub fn quote(s: &str) -> String {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-./:=@%+,".contains(&b)) { s.into() } else { format!("'{}'", s.replace('\'', "'\"'\"'")) }
}
pub fn find_job(word: &str) -> Option<String> {
    cache::good("cronlist").as_array().into_iter().flatten().find(|j| j["runnable"] == true && st(j, "description").to_lowercase().contains(word)).map(|j| j["id"].to_string())
}
#[allow(clippy::too_many_arguments)]
fn item(id: String, level: &str, title: String, cause: String, source: &str, wait: bool, actions: Vec<Value>, cmd: Option<(&str, String)>) -> Value {
    json!({ "id": id, "level": level, "title": title, "cause": cut(&cause, 400), "source": source, "debounce": wait, "actions": actions,
        "commands": cmd.map(|c| vec![json!({ "label": c.0, "cmd": c.1 })]).unwrap_or_default() })
}
/// What can really be done: a container that is there is restarted; one that is gone belongs to a stopped app, and the app is started.
fn repair(c: &str) -> Vec<Value> {
    if cache::good("containers").as_array().into_iter().flatten().any(|x| st(x, "name") == c) { return vec![btn("container.restart", c, &format!("Restart {c}")), btn("log.tail", c, "Show log")]; }
    arr(&cache::good("apps"), "truenas").iter().map(|a| st(a, "name")).find(|a| c.starts_with(&format!("ix-{a}-"))).map(|a| vec![btn("app.start", a, &format!("Start {a}"))]).unwrap_or_default()
}
pub fn doctor() -> Value {
    let Some(f) = conf::file("health_report") else { return Value::Null };
    let (t, rows) = parse_health(&text(&f));
    let at = std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs());
    json!({ "checked": t, "at": at, "faults": rows.iter().filter(|r| r.1 == "FAIL").count(), "warnings": rows.iter().filter(|r| r.1 == "WARN").count() })
}
fn place(t: &str) -> String {
    if t == server::MUST { "It is on your list of containers that must run.".into() } else { format!("It is in {t} of the boot order.") }
}
fn raw() -> Vec<Value> {
    let mut v = Vec::new();
    let word = conf::word("health_job");
    let job = if word.is_empty() { None } else { find_job(&word.to_lowercase()) };
    let again = |l: &str| job.iter().map(|j| btn("job.run", j, l)).collect::<Vec<_>>();
    let hm = conf::file("health_report");
    if let Some(hm) = &hm { match hm.metadata().and_then(|m| m.modified()) {
        Ok(m) => {
            let age = m.elapsed().map(|d| d.as_secs() / 60).unwrap_or(0);
            let (checked, rows) = parse_health(&text(hm));
            if age > 45 {
                v.push(item("doctor:stale".into(), "warn", "Doctor has not checked the server".into(), format!("The last check is {age} minutes old."), "Doctor", false, again("Run the Doctor now"), None));
            }
            for (name, state, detail) in rows.into_iter().filter(|r| !["OK", "INFO", ""].contains(&r.1.as_str())) {
                let mut a = Vec::new();
                if let Some(c) = conf::container_of(&name) { a.extend(repair(&c)); }
                a.extend(again("Check again"));
                v.push(item(format!("doctor:{name}"), if state == "FAIL" { "fail" } else { "warn" }, name, mask(&detail), &format!("Doctor ({checked})"), false, a, None));
            }
        }
        Err(_) => v.push(item("doctor:missing".into(), "warn", "Doctor report not found".into(), format!("{} cannot be read.", conf::word("health_report")), "Agent", false, vec![], None)),
    } }
    let tiers = server::boot_tiers();
    if let Some(e) = cache::peek("containers").and_then(|v| v["error"].as_str().map(str::to_string)) {
        v.push(item("docker".into(), "fail", "Docker does not answer".into(), format!("The containers cannot be read: {}", mask(&cut(&e, 200))), "Docker", true, vec![], None));
    }
    for c in cache::good("containers").as_array().into_iter().flatten() {
        let (n, state) = (st(c, "name"), st(c, "state"));
        if let (Some(t), true) = (tiers.get(n), state != "running") {
            v.push(item(format!("container:{n}"), "fail", format!("{n} is not running"), format!("Container {state} ({}). {}", st(c, "status"), place(t)), "Docker", true,
                vec![btn("container.start", n, "Start"), btn("log.tail", n, "Show log")], Some(("Last log lines", format!("sudo docker logs --tail 60 {}", quote(n))))));
        } else if st(c, "health") == "unhealthy" {
            v.push(item(format!("health:{n}"), "warn", format!("{n} reports unhealthy"), "The container runs but its own health check fails.".into(), "Docker", true, vec![btn("container.restart", n, "Restart"), btn("log.tail", n, "Show log")], None));
        }
    }
    // in the boot order, ran a short while ago, and now not even there
    let there = cache::good("containers");
    if let Some(l) = there.as_array().filter(|l| !l.is_empty()) {
        for (n, t) in tiers.iter().filter(|x| sample::seen(x.0) && !l.iter().any(|c| st(c, "name") == x.0)) {
            v.push(item(format!("gone:{n}"), "fail", format!("{n} is gone"), format!("The container ran a short while ago and no longer exists. {}", place(t)), "Docker", true, vec![], None));
        }
    }
    for a in cache::good("alerts").as_array().into_iter().flatten().filter(|a| st(a, "level") != "info") {
        let src = if st(a, "source").is_empty() { "alert" } else { st(a, "source") };
        let id = a["id"].as_str().map(str::to_string).unwrap_or(a["id"].to_string());
        v.push(item(format!("truenas:{src}:{}", cut(&id, 40)), st(a, "level"), format!("TrueNAS: {src}"), mask(st(a, "text")), "TrueNAS", false, vec![], Some(conf::word("web_address")).filter(|w| w.starts_with("http")).map(|w| ("Open TrueNAS alerts", w))));
    }
    let s = cache::good("storage");
    for q in arr(&s, "pools") {
        let n = st(q, "name");
        if st(q, "health") != "ONLINE" && !st(q, "health").is_empty() {
            let why = if st(q, "status_text").is_empty() { "A disk of the pool is missing or has errors." } else { st(q, "status_text") };
            v.push(item(format!("pool:{n}"), "fail", format!("Pool {n} is {}", st(q, "health")), why.into(), "ZFS", false, vec![], Some(("Pool detail", format!("sudo zpool status -v {}", quote(n))))));
        }
        let c = q["cap"].as_u64().unwrap_or(0);
        let lim = crate::guard::limits()["pool"].as_f64().unwrap_or(85.0);
        if c >= 92 || (lim > 0.0 && c as f64 >= lim) { v.push(item(format!("poolfull:{n}"), if c < 92 { "warn" } else { "fail" }, format!("{} {n} is {c} % full", if q["plain"] == true { "Disk" } else { "Pool" }), if q["plain"] == true { "Programs stop when a disk has no space left." } else { "ZFS slows down above 80 to 90 %." }.into(), if q["plain"] == true { "Disk" } else { "ZFS" }, false, vec![], None)); }
    }
    for d in arr(&s, "disks").iter().filter(|d| st(d, "smart") == "failed") {
        let n = st(d, "name");
        v.push(item(format!("disk:{n}"), "fail", format!("Disk {n} fails its SMART test"), format!("{} {}: replace it soon.", st(d, "model"), st(d, "serial")), "SMART", false, vec![], Some(("SMART detail", format!("sudo smartctl -a /dev/{n}")))));
    }
    for r in arr(&s, "rising") {
        let (d, n) = (st(r, "disk"), st(r, "name"));
        let why = if n == "Cable errors" { "The data cable of this disk loses signal: push it in on both ends, or replace it." } else { "The disk is wearing out: check that the backups are fresh and plan a new disk." };
        v.push(item(format!("rising:{d}:{n}"), if n == "Cable errors" { "warn" } else { "fail" }, format!("{n} of {d} are rising"), format!("From {} to {} in the last 7 days. {why}", r["from"], r["to"]), "SMART", false, vec![btn("disk.short", d, "Short test")], None));
    }
    for (id, level, title, cause, source, acts) in crate::guard::alerts() {
        let wait = !id.starts_with("backup:");
        v.push(item(id, level, title, cause, source, wait, acts.iter().map(|b| btn(b.0, &b.1, &b.2)).collect(), None));
    }
    let own = crate::guard::limits();
    match crate::watch::down() {
        Some("names") => v.push(item("dns".into(), "warn", "The server cannot look up internet names".into(), "No name server answered for 10 minutes. Updates and mail stop meanwhile. A second name server in the network settings of the server prevents this.".into(), "Agent", false, vec![], None)),
        Some(_) => v.push(item("internet".into(), "warn", "The server has no internet".into(), "No connection to the internet for 10 minutes. Files and apps at home keep working; updates and mail stop meanwhile.".into(), "Agent", false, vec![], None)),
        None => {}
    }
    let m = &sample::live()["mem"];
    if m["total"].as_u64().unwrap_or(0) > 0 {
        let free = (m["free"].as_u64().unwrap_or(0) + m["arc"].as_u64().unwrap_or(0)) as f64 / 1073741824.0;
        if free < own["ram"].as_f64().unwrap_or(1.5) {
            v.push(item("ram:low".into(), "warn", "Low free memory".into(), format!("{free:.1} GB free with the ZFS cache. Containers may be stopped by the kernel."), "Agent", true, vec![],
                Some(("Biggest containers", "sudo docker stats --no-stream --format '{{.MemUsage}} {{.Name}}' | sort -h | tail".into()))));
        }
    }
    v
}

static LOCK: Mutex<()> = Mutex::new(());
/// Marks what was seen: opens, counts two readings for docker based ones, closes, and forgets after 30 days.
/// blind: beginnings of the ids whose source could not be read now. Not seeing a fault is not the same as a fault that is gone.
pub fn settle(seen: &mut Map<String, Value>, cur: Vec<Value>, t: i64, reading: f64, blind: &[&str]) -> Vec<Value> {
    let ids: Vec<String> = cur.iter().map(|i| st(i, "id").to_string()).collect();
    let mut out = Vec::new();
    for mut i in cur {
        let id = st(&i, "id").to_string();
        let s = seen.entry(id).or_insert_with(|| json!({ "first": t, "count": 0, "last_good": null, "open": false }));
        if s["open"] != true { s["first"] = json!(t); s["count"] = json!(0); s["open"] = json!(true); s["reading"] = Value::Null; s["ack"] = Value::Null; s["snooze"] = Value::Null; }
        if s["reading"].as_f64() != Some(reading) { s["count"] = json!(s["count"].as_u64().unwrap_or(0) + 1); s["reading"] = json!(reading); }
        let wait = i["debounce"] == true;
        if let Some(o) = i.as_object_mut() { o.remove("debounce"); }
        s["item"] = i.clone();
        s["wait"] = json!(wait);
        if wait && s["count"].as_u64().unwrap_or(0) < 2 { continue; }
        i["since"] = s["first"].clone();
        i["last_good"] = s["last_good"].clone();
        i["ack"] = json!(s["ack"].is_i64());
        i["snoozed_until"] = json!(s["snooze"].as_i64().filter(|x| *x > t));
        out.push(i);
    }
    seen.retain(|k, s| {
        if !ids.contains(k) && s["open"] == true && blind.iter().any(|b| k.starts_with(b)) {
            let mut i = s["item"].clone();
            if i.is_object() && (s["wait"] != true || s["count"].as_u64().unwrap_or(0) >= 2) {
                i["since"] = s["first"].clone(); i["last_good"] = s["last_good"].clone(); i["ack"] = json!(s["ack"].is_i64()); i["snoozed_until"] = json!(s["snooze"].as_i64().filter(|x| *x > t));
                out.push(i);
            }
            return true;
        }
        if !ids.contains(k) {
            if s["open"] == true { s["open"] = json!(false); s["count"] = json!(0); s["last_good"] = json!(t); s["ack"] = Value::Null; s["snooze"] = Value::Null; }
            return t - s["last_good"].as_i64().unwrap_or(t) <= 30 * 86400;
        }
        true
    });
    out.sort_by_key(|i| (match st(i, "level") { "fail" => 0, "warn" => 1, _ => 2 }, i["since"].as_i64().unwrap_or(0)));
    out
}
fn shape(m: &Map<String, Value>) -> String {
    m.iter().map(|(k, s)| format!("{k}{}{}{}{}{}{};", s["open"], s["first"], s["last_good"], s["ack"], s["snooze"], s["count"].as_u64().unwrap_or(0).min(2))).collect()
}
fn seen_map() -> Map<String, Value> {
    read_json(&here("issues_seen.json")).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}
fn unread(k: &str) -> bool {
    cache::peek(k).is_none_or(|v| v.get("error").is_some())
}
fn blind() -> Vec<&'static str> {
    let mut b = vec![];
    if unread("containers") { b.extend(["container:", "health:", "gone:", "heal:", "limit:box:"]); }
    if unread("alerts") { b.push("truenas:"); }
    if unread("storage") { b.extend(["pool:", "poolfull:", "disk:", "rising:"]); }
    if unread("apps") { b.push("app:"); }
    if unread("backup") { b.push("backup:"); }
    if conf::file("health_report").is_some_and(|f| parse_health(&text(&f)).1.is_empty()) { b.push("doctor:"); }
    b
}
pub fn list() -> Result<Value, String> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut seen = seen_map();
    let before = shape(&seen);
    // right after a start nothing is read yet: read first, then judge
    type F = cache::Fetch;
    for (k, f) in [("containers", server::containers as F), ("alerts", server::alerts), ("storage", server::storage), ("apps", server::apps), ("backup", crate::guard::backup)] { if cache::peek(k).is_none() { cache::get(k, 60.0, f); } }
    let t = now();
    let out = settle(&mut seen, raw(), t as i64, cache::time_of("containers").unwrap_or(t), &blind());
    if shape(&seen) != before { write_json(&here("issues_seen.json"), &Value::Object(seen)); }
    Ok(json!(out))
}
/// Acknowledge: seen, no more notices until it is solved. Snooze: quiet for one hour.
pub fn quiet(id: &str, how: &str) -> (bool, String) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut seen = seen_map();
    let Some(s) = seen.get_mut(id).filter(|s| s["open"] == true) else { return (false, "this issue is already closed".into()) };
    let t = now() as i64;
    let said = match how {
        "issue.ack" => { s["ack"] = json!(t); "acknowledged: no more notices until it is solved" }
        "issue.unack" => { s["ack"] = Value::Null; s["snooze"] = Value::Null; "notices are on again" }
        _ => { s["snooze"] = json!(t + 3600); "quiet for 1 hour" }
    };
    write_json(&here("issues_seen.json"), &Value::Object(seen));
    cache::drop_key("issues");
    (true, said.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn doctor_table() {
        let (c, r) = parse_health("Checked 25/12/2026 17:21 by Doctor\n| Check | State | Detail |\n|---|---|---|\n| Mail (main account) | FAIL | 120 s | Timeout |\n| SearXNG | ok | fine |\n");
        assert_eq!(c, "25/12/2026 17:21");
        assert_eq!(r[0], ("Mail (main account)".into(), "FAIL".into(), "120 s | Timeout".into()));
        assert_eq!(r[1].1, "OK");
    }
    #[test]
    fn docker_issues_need_two_readings_and_ack_ends_with_the_issue() {
        let mk = || vec![item("container:a".into(), "fail", "a".into(), "x".into(), "Docker", true, vec![], None), item("doctor:b".into(), "warn", "b".into(), "x".into(), "Doctor", false, vec![], None)];
        let mut s = Map::new();
        assert_eq!(settle(&mut s, mk(), 100, 1.0, &[]).len(), 1);
        assert_eq!(settle(&mut s, mk(), 101, 1.0, &[]).len(), 1, "same reading counts once");
        let o = settle(&mut s, mk(), 160, 2.0, &[]);
        assert_eq!(o.len(), 2);
        assert_eq!((o[0]["id"].as_str(), o[0]["since"].as_i64()), (Some("container:a"), Some(100)));
        s["container:a"]["ack"] = json!(170);
        s["doctor:b"]["snooze"] = json!(3000);
        let o = settle(&mut s, mk(), 200, 3.0, &[]);
        assert_eq!((o[0]["ack"].as_bool(), o[1]["snoozed_until"].as_i64()), (Some(true), Some(3000)));
        assert!(settle(&mut s, mk(), 4000, 4.0, &[])[1]["snoozed_until"].is_null());
        settle(&mut s, vec![], 5000, 5.0, &[]);
        settle(&mut s, mk(), 5100, 6.0, &[]);
        let o = settle(&mut s, mk(), 5200, 7.0, &[]);
        assert_eq!((o[0]["ack"].as_bool(), o[0]["last_good"].as_i64()), (Some(false), Some(5000)));
        settle(&mut s, vec![], 6000, 8.0, &[]);
        settle(&mut s, vec![], 6000 + 31 * 86400, 9.0, &[]);
        assert!(s.is_empty());
    }
    #[test]
    fn what_cannot_be_read_is_not_fixed() {
        let mk = || vec![item("container:a".into(), "fail", "a".into(), "x".into(), "Docker", false, vec![], None)];
        let mut s = Map::new();
        settle(&mut s, mk(), 100, 1.0, &[]);
        s["container:a"]["ack"] = json!(101);
        let o = settle(&mut s, vec![], 200, 2.0, &["container:"]);
        assert_eq!((o.len(), o[0]["ack"].as_bool(), o[0]["since"].as_i64()), (1, Some(true), Some(100)), "Docker did not answer: still there, still handled");
        assert!(settle(&mut s, vec![], 300, 3.0, &[]).is_empty());
    }
    #[test]
    fn commands_are_quoted() {
        assert_eq!(quote("web-1"), "web-1");
        assert_eq!(quote("a b;rm"), "'a b;rm'");
        assert_eq!(quote("it's"), "'it'\"'\"'s'");
    }
}
