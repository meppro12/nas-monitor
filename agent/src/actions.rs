//! What the app may do. Every action is on a list, checked again here, paced and written to the logs.
//! Long ones run as a task: the app gets an answer at once and follows the task.
use crate::util::*;
use crate::{cache, cleanup, conf, issues, re, server, updates};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

const COOLDOWN_S: f64 = 60.0;
const RATE_MAX: usize = 12;
const RATE_WINDOW_S: f64 = 600.0;

// ---------------------------------------------------------------- TrueNAS cron jobs that may be run again
/// Only jobs whose description holds a word of "job_words", and never one that deletes, moves, updates or copies.
pub fn runnable(desc: &str, cmd: &str, enabled: bool, words: &[String]) -> bool {
    let d = desc.to_lowercase();
    let bad = re!(r"(?i)backup|prune|delete|destroy|remove|clean|\brm\b|update|upgrade|install|reboot|shutdown|zfs |zpool |push|replicat|snapshot|restore|format|wipe|\bmv\b|-delete|--delete|shred|\bdd\b|down -v|truncate|mkfs|chmod|chown");
    enabled && words.iter().any(|w| d.contains(&w.to_lowercase())) && !hit(bad, &format!("{desc} {cmd}"))
}
pub fn cron_jobs() -> Result<Value, String> {
    Ok(json!(midclt("cronjob.query", &[], 20)?.as_array().into_iter().flatten().map(|c| json!({ "id": c["id"], "description": cut(st(c, "description"), 120), "enabled": c["enabled"] == true,
        "runnable": runnable(st(c, "description"), st(c, "command"), c["enabled"] == true, &conf::list("job_words")) })).collect::<Vec<_>>()))
}
fn run_job(target: &str) -> Result<String, String> {
    let id: i64 = target.parse().map_err(|_| "job id must be a number")?;
    let all = midclt("cronjob.query", &[], 20)?;
    let j = all.as_array().into_iter().flatten().find(|j| j["id"] == id).ok_or(format!("no TrueNAS cron job {id}"))?;
    let d = clean(st(j, "description"), 80);
    if !runnable(&d, st(j, "command"), j["enabled"] == true, &conf::list("job_words")) { return Err(format!("job '{d}' is not on the safe list: run it from the TrueNAS page, or add a word of its description to job_words in agent.json")); }
    midclt("cronjob.run", &[json!(id)], 30)?;
    cache::drop_key("jobs");
    Ok(format!("started '{d}'"))
}

// ---------------------------------------------------------------- pace
#[derive(Default)]
pub struct Pace { last: HashMap<String, f64>, times: Vec<f64> }
impl Pace {
    /// Same action on the same target waits a minute, and all together stay under a limit, so a stuck click cannot hammer the server.
    pub fn check(&mut self, act: &str, target: &str, t: f64, record: bool) -> Result<(), String> {
        let k = format!("{act} {target}");
        self.times.retain(|x| t - x < RATE_WINDOW_S);
        self.last.retain(|_, x| t - *x < COOLDOWN_S);
        if let Some(l) = self.last.get(&k) { return Err(format!("already done {} s ago; try again in {} s", (t - l) as i64, (COOLDOWN_S - (t - l)) as i64 + 1)); }
        if self.times.len() >= RATE_MAX { return Err(format!("{RATE_MAX} actions in the last 10 minutes; try again in {} s", (RATE_WINDOW_S - (t - self.times[0])) as i64 + 1)); }
        if record { self.last.insert(k, t); self.times.push(t); }
        Ok(())
    }
}
static PACE: Mutex<Option<Pace>> = Mutex::new(None);
static ONE: Mutex<()> = Mutex::new(());

// ---------------------------------------------------------------- tasks
static TASKS: Mutex<VecDeque<Value>> = Mutex::new(VecDeque::new());
static TASK_NO: AtomicU64 = AtomicU64::new(1);
fn tasks_with<R>(f: impl FnOnce(&mut VecDeque<Value>) -> R) -> R {
    f(&mut TASKS.lock().unwrap_or_else(|e| e.into_inner()))
}
pub fn tasks() -> Value {
    tasks_with(|q| json!(q))
}
pub fn busy() -> bool {
    tasks_with(|q| q.iter().any(|t| t["state"] == "running"))
}
fn step(id: u64, text: &str) {
    tasks_with(|q| if let Some(t) = q.iter_mut().find(|t| t["id"] == id) { t["step"] = json!(text); });
}
/// One long task at a time: two updates at once would fight for disk and memory.
fn begin(act: &str, target: &str, title: String, work: impl FnOnce(&dyn Fn(&str)) -> Result<String, String> + Send + 'static) -> Result<String, String> {
    let id = tasks_with(|q| {
        if let Some(t) = q.iter().find(|t| t["state"] == "running") { return Err(format!("{} is still running, wait until it is done", st(t, "title"))); }
        let id = TASK_NO.fetch_add(1, Ordering::SeqCst);
        q.push_front(json!({ "id": id, "title": title, "state": "running", "step": "Starting", "start": now() as i64 }));
        q.truncate(20);
        Ok(id)
    })?;
    let (a, tg) = (act.to_string(), target.to_string());
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&|s| step(id, s)))).unwrap_or_else(|_| Err("stopped by an error in the agent".into()));
        let (ok, said) = match r { Ok(s) => (true, s), Err(s) => (false, s) };
        let said = mask(&said);
        tasks_with(|q| if let Some(t) = q.iter_mut().find(|t| t["id"] == id) { t["state"] = json!(if ok { "done" } else { "failed" }); t["step"] = json!(cut(&said, 400)); t["end"] = json!(now() as i64); });
        record(&a, &tg, ok, &said);
        for k in ["containers", "storage", "snapshots", "apps", "lostspace", "cleanup", "issues"] { cache::drop_key(k); }
    });
    Ok(format!("{title}: started"))
}

// ---------------------------------------------------------------- logs
pub fn record(act: &str, target: &str, ok: bool, said: &str) {
    let (a, t, s) = (clean(act, 80), clean(target, 80), clean(&mask(said), 300));
    let at = stamp("%Y-%m-%d %H:%M");
    append(&here("actions.log"), &format!("{}\n", json!({ "time": at, "source": "NAS Monitor action", "action": a, "target": t, "ok": ok, "text": s })));
    let w = if ok { "OK" } else { "FAILED" };
    if let Some(f) = conf::file("health_log") { append(&f, &format!("- {at} | NAS Monitor: {a} {t}: {w} {}\n", cut(&s, 150))); }
    if let Some(f) = conf::file("action_log") {
        if !f.exists() { append(&f, "# Action Log\nActions run from NAS Monitor through the NAS Agent. Newest at the end.\n\n"); }
        append(&f, &format!("- {at} | {a} {t} | {w} | {}\n", cut(&s, 200)));
    }
    log(&format!("action {a} {t}: {w} {}", cut(&s, 200)));
}

// ---------------------------------------------------------------- containers
fn cmd<S: AsRef<str>>(c: &[S], t: u64) -> Result<String, String> {
    let r = run(c, t);
    if r.ok() { Ok(r.out.trim().to_string()) } else { let s = r.said(300); Err(if s.is_empty() { format!("{} ended with code {}", c[0].as_ref(), r.code) } else { s }) }
}
fn one(name: &str) -> Result<Value, String> {
    if !valid_name(name) { return Err("invalid container name".into()); }
    server::inspect(&[name.to_string()]).into_iter().next().filter(|c| st(c, "Name").trim_start_matches('/') == name).ok_or(format!("no container named {name}"))
}
fn label<'a>(c: &'a Value, k: &str) -> &'a str {
    st(&c["Config"]["Labels"], &format!("com.docker.compose.{k}"))
}
fn is_truenas_app(name: &str, c: &Value) -> bool {
    name.starts_with("ix-") || label(c, "project").starts_with("ix-")
}
struct Compose { base: Vec<String>, service: String }
fn compose_of(c: &Value) -> Result<Compose, String> {
    let (project, service, dir, files) = (label(c, "project"), label(c, "service"), label(c, "project.working_dir"), label(c, "project.config_files"));
    if project.is_empty() || service.is_empty() || files.is_empty() { return Err("this container was not made with a compose file: update it where it was made".into()); }
    let mut b: Vec<String> = ["docker", "compose", "-p", project].iter().map(|x| x.to_string()).collect();
    if !dir.is_empty() {
        if !p(dir).is_dir() { return Err(format!("its folder {dir} is not on the server under that path: update it in the app that manages it")); }
        b.extend(["--project-directory".to_string(), p(dir).to_string_lossy().into()]);
    }
    for f in files.split(',') {
        if !p(f).is_file() { return Err(format!("its compose file {f} is not on the server under that path: update it in the app that manages it")); }
        b.extend(["-f".to_string(), p(f).to_string_lossy().into()]);
    }
    let env = label(c, "project.environment_file");
    if !env.is_empty() { for f in env.split(',').filter(|f| p(f).is_file()) { b.extend(["--env-file".to_string(), p(f).to_string_lossy().into()]); } }
    Ok(Compose { base: b, service: service.into() })
}
impl Compose {
    fn run(&self, tail: &[&str], t: u64) -> Result<String, String> {
        let mut c = self.base.clone();
        c.extend(tail.iter().map(|x| x.to_string()));
        c.push(self.service.clone());
        cmd(&c, t)
    }
}
/// Up and not failing its own health check, looked at for a while.
fn runs_well(name: &str, seconds: u64) -> bool {
    let end = now() + seconds as f64;
    let mut good = 0;
    while now() < end {
        std::thread::sleep(Duration::from_secs(if cfg!(test) || std::env::var("NAS_AGENT_FAST").is_ok() { 1 } else { 5 }));
        let Ok(c) = one(name) else { return false };
        let s = &c["State"];
        match s["Health"]["Status"].as_str() {
            Some("healthy") if s["Status"] == "running" => return true,
            Some("unhealthy") => return false,
            Some(_) => {}
            None => { if s["Status"] != "running" || s["Restarting"] == true { return false; } good += 1; if good >= 4 { return true; } }
        }
    }
    one(name).map(|c| c["State"]["Status"] == "running" && c["State"]["Health"]["Status"] != "unhealthy").unwrap_or(false)
}
/// Everything that can be refused is refused before the task starts.
fn may_update(name: &str) -> Result<(Compose, String, String), String> {
    let c = one(name)?;
    if is_truenas_app(name, &c) { return Err("this container belongs to a TrueNAS app: update the app".into()); }
    let image = st(&c["Config"], "Image").to_string();
    if updates::parse_image(&image).is_none() { return Err("its image is fixed to one version on purpose: change the version in its compose file".into()); }
    let m = compose_of(&c)?;
    Ok((m, image, st(&c, "Image").to_string()))
}
fn do_container(n: &str, say: &dyn Fn(&str)) -> Result<String, String> {
    let (m, image, old) = may_update(n)?;
    say("Downloading the new image");
    m.run(&["pull"], 1800)?;
    let new = cmd(&["docker", "image", "inspect", "-f", "{{.Id}}", &image], 20)?;
    if new == old { updates::check().ok(); return Ok("already the newest image".into()); }
    say("Starting the new version");
    let up = m.run(&["up", "-d", "--no-deps"], 300);
    say("Checking that it runs");
    if up.is_ok() && runs_well(n, 120) {
        mark_current(&image);
        return Ok("updated and running. The old image stays until you clean up".into());
    }
    // the old image is still here: give it its name back and start it again
    say("The new version does not run: going back");
    let why = up.err().unwrap_or_else(|| "it did not stay up".into());
    cmd(&["docker", "tag", &old, &image], 30).map_err(|e| format!("the new version failed ({why}) and the old image could not be put back: {e}"))?;
    m.run(&["up", "-d", "--no-deps", "--pull", "never"], 300).map_err(|e| format!("the new version failed ({why}) and the old one did not start: {e}"))?;
    Err(if runs_well(n, 120) { format!("the new version did not run ({why}). The old version is back and running") } else { format!("the new version did not run ({why}). The old version was put back but does not run well: look at its log") })
}
fn update_container(name: &str) -> Result<String, String> {
    may_update(name)?;
    let n = name.to_string();
    begin("update.container", name, format!("Update of {name}"), move |say| do_container(&n, say))
}
fn mark_current(image: &str) {
    if let Some(mut v) = read_json(&here("updates.json")) {
        for c in v["containers"].as_array_mut().into_iter().flatten().filter(|c| c["image"] == image) { c["status"] = json!("current"); }
        write_json(&here("updates.json"), &v);
        cache::put("updates", v);
    }
}
/// Follows a job of TrueNAS to its end.
fn truenas_job(method: &str, args: &[Value], say: &dyn Fn(&str)) -> Result<(), String> {
    let job = midclt(method, args, 60)?.as_i64().ok_or("TrueNAS gave no job number")?;
    let end = now() + 3600.0;
    while now() < end {
        std::thread::sleep(Duration::from_secs(if std::env::var("NAS_AGENT_FAST").is_ok() { 1 } else { 5 }));
        let q = midclt("core.get_jobs", &[json!([["id", "=", job]])], 30)?;
        let j = &q[0];
        match st(j, "state") {
            "SUCCESS" => return Ok(()),
            "FAILED" | "ABORTED" => return Err(cut(st(j, "error"), 300)),
            _ => say(&format!("{} % {}", j["progress"]["percent"].as_f64().unwrap_or(0.0) as i64, cut(st(&j["progress"], "description"), 120))),
        }
    }
    Err("TrueNAS has not finished after 1 hour: look at the TrueNAS page".into())
}
fn app_named(name: &str) -> Result<Value, String> {
    if !valid_name(name) { return Err("invalid app name".into()); }
    midclt("app.query", &[], 40)?.as_array().into_iter().flatten().find(|a| a["name"] == name).cloned().ok_or(format!("no TrueNAS app named {name}"))
}
/// "Updated" is said only when the app runs again.
fn app_runs(name: &str, say: &dyn Fn(&str)) -> Result<(), String> {
    let fast = std::env::var("NAS_AGENT_FAST").is_ok();
    let end = now() + if fast { 6.0 } else { 600.0 };
    let mut last = String::new();
    while now() < end {
        last = st(&app_named(name)?, "state").to_string();
        if last == "RUNNING" { return Ok(()); }
        if last == "CRASHED" { break; }
        say(&format!("Waiting until it runs, now {}", last.to_lowercase()));
        std::thread::sleep(Duration::from_secs(if fast { 1 } else { 5 }));
    }
    Err(format!("the app does not run, TrueNAS says {}", last.to_lowercase()))
}
/// TrueNAS keeps its own snapshot before it upgrades an app.
fn do_app(n: &str, say: &dyn Fn(&str)) -> Result<String, String> {
    let was = st(&app_named(n)?, "state").to_string();
    say("TrueNAS is updating the app");
    truenas_job("app.upgrade", &[json!(n)], say)?;
    if was == "STOPPED" { return Ok("updated; it was stopped before".into()); }
    app_runs(n, say).map_err(|e| format!("updated, but {e}. TrueNAS keeps the old version: Apps, {n}, Roll Back"))?;
    Ok("updated and running".into())
}
fn update_app(name: &str) -> Result<String, String> {
    if app_named(name)?["upgrade_available"] != true { return Err(format!("{name} is up to date")); }
    let n = name.to_string();
    begin("update.app", name, format!("Update of {name}"), move |say| do_app(&n, say))
}
fn switch_app(name: &str, on: bool) -> Result<String, String> {
    app_named(name)?;
    let n = name.to_string();
    begin(if on { "app.start" } else { "app.stop" }, name, format!("{} {name}", if on { "Start of" } else { "Stop of" }), move |say| {
        say(if on { "TrueNAS is starting the app" } else { "TrueNAS is stopping the app" });
        truenas_job(if on { "app.start" } else { "app.stop" }, &[json!(n)], say)?;
        if on { app_runs(&n, say)?; }
        Ok(if on { "it runs" } else { "it is stopped" }.into())
    })
}
/// Every update that is not ignored, one after the other. A snapshot of the app folders first; one that fails does not stop the others.
fn update_all() -> Result<String, String> {
    // the stand-in server of the tests has no name lookup
    if std::env::var("NAS_AGENT_FAST").is_err() && crate::watch::down().is_some() { return Err("the server has no internet or name lookup right now".into()); }
    let v = updates::view();
    let apps: Vec<String> = arr(&v, "apps").iter().filter(|a| a["upgrade"] == true && a["ignored"] != true && st(a, "state") != "STOPPED").map(|a| st(a, "name").into()).collect();
    let boxes: Vec<String> = arr(&v, "containers").iter().filter(|c| st(c, "status") == "update" && c["ignored"] != true && may_update(st(c, "name")).is_ok()).map(|c| st(c, "name").into()).collect();
    if apps.is_empty() && boxes.is_empty() { return Err("nothing to update".into()); }
    let s = cache::get("storage", 60.0, server::storage);
    let free = arr(&s, "pools").iter().find(|q| st(q, "name") != "boot-pool").and_then(|q| q["free"].as_u64()).unwrap_or(0);
    if free < 20 << 30 && std::env::var("NAS_AGENT_FAST").is_err() { return Err("less than 20 GB is free: clean up first".into()); }
    let ds = arr(&s, "datasets").iter().map(|d| st(d, "name").to_string()).find(|d| d.ends_with("/apps") && !d.contains("ix-")).ok_or("the app folders were not found, so no snapshot is possible")?;
    let n = apps.len() + boxes.len();
    begin("update.all", "", format!("{n} updates"), move |say| {
        say("Snapshot of the app folders first");
        snapshot(&ds, "before-updates")?;
        let (mut good, mut bad) = (0, vec![]);
        for (i, (name, app)) in apps.iter().map(|a| (a, true)).chain(boxes.iter().map(|b| (b, false))).enumerate() {
            let here = |t: &str| say(&format!("{} of {n}, {name}: {t}", i + 1));
            here("starting");
            let r = if app { do_app(name, &here) } else { do_container(name, &here) };
            record(if app { "update.app" } else { "update.container" }, name, r.is_ok(), r.as_ref().unwrap_or_else(|e| e));
            match r { Ok(_) => good += 1, Err(e) => bad.push(format!("{name}: {e}")) }
        }
        if bad.is_empty() { Ok(format!("all {good} updated and running")) } else { Err(format!("{good} updated, {} not: {}", bad.len(), bad.join("; "))) }
    })
}

// ---------------------------------------------------------------- remove
fn app_folder(name: &str, project: &str) -> Option<String> {
    let apps = conf::folder("apps_folder")?;
    [name, project].iter().filter(|x| valid_name(x)).map(|x| format!("{apps}/{x}")).find(|d| p(d).is_dir())
}
/// What goes with this container, so the person reads it before the click.
pub fn remove_preview(name: &str) -> Value {
    let c = match one(name) { Ok(c) => c, Err(e) => return json!({ "ok": false, "error": e }) };
    if is_truenas_app(name, &c) { return json!({ "ok": false, "error": "This container belongs to a TrueNAS app: remove the app on the TrueNAS page." }); }
    let rows = server::containers().unwrap_or_default();
    let others: Vec<&Value> = rows.as_array().into_iter().flatten().filter(|x| x["name"] != name).collect();
    let used = |f: &dyn Fn(&Value) -> bool| others.iter().find(|o| arr(o, "mounts").iter().any(f)).map(|o| st(o, "name").to_string());
    let vols: Vec<Value> = arr(&c, "Mounts").iter().filter(|m| st(m, "Type") == "volume" && valid_name(st(m, "Name"))).map(|m| {
        let v = st(m, "Name");
        json!({ "name": v, "size": folder_size(st(m, "Source")), "dataset": dataset_of(st(m, "Source")), "used_by": used(&|x| x["name"] == v) })
    }).collect();
    let folder = app_folder(name, label(&c, "project")).map(|d| json!({ "path": d, "size": folder_size(&d), "used_by": used(&|x| { let s = st(x, "source"); s == d || s.starts_with(&format!("{d}/")) }).or_else(|| match cleanup::host_uses() { Ok(t) => outside(&d, name, &t).then(|| "a program or a job of the server".to_string()), Err(_) => Some("something that could not be checked".to_string()) }), "dataset": dataset_of(&d) }));
    json!({ "ok": true, "name": name, "image": c["Config"]["Image"], "state": c["State"]["Status"], "project": label(&c, "project"), "volumes": vols, "folder": folder })
}
/// Named outside Docker by more than the container itself: its own compose process is not a reason to keep the folder.
fn outside(dir: &str, name: &str, uses: &str) -> bool {
    uses.lines().any(|l| cleanup::names_folder(dir, l) && !(l.contains("docker") && l.contains(name)))
}
pub fn folder_size(d: &str) -> Option<u64> {
    run(&["du", "-sb", &p(d).to_string_lossy()], 120).out.split_whitespace().next()?.parse().ok()
}
fn dataset_of(path: &str) -> Option<String> {
    let r = run(&["zfs", "list", "-H", "-o", "name", path], 20);
    r.ok().then(|| r.out.trim().to_string()).filter(|d| valid_dataset(d))
}
fn snapshot(ds: &str, tag: &str) -> Result<String, String> {
    let s = format!("{ds}@{tag}-{}", stamp("%Y%m%d-%H%M%S"));
    cmd(&["zfs", "snapshot", &s], 60)?;
    cache::drop_key("snapshots");
    cache::drop_key("storage");
    Ok(s)
}
fn remove(req: &Value) -> Result<String, String> {
    let name = st(req, "target").to_string();
    let mode = st(req, "mode").to_string();
    if !["container", "volumes", "all"].contains(&mode.as_str()) { return Err("choose what to remove".into()); }
    if st(req, "confirm_name") != name { return Err("type the exact name of the container to confirm".into()); }
    let pv = remove_preview(&name);
    if pv["ok"] != true { return Err(st(&pv, "error").into()); }
    if mode != "container" { if let Some(v) = arr(&pv, "volumes").iter().find(|v| !v["used_by"].is_null()) { return Err(format!("volume {} is also used by {}: remove the container only", st(v, "name"), st(v, "used_by"))); } }
    let folder = (mode == "all").then(|| pv["folder"].clone()).filter(|f| !f.is_null());
    if let Some(f) = &folder { if !f["used_by"].is_null() { return Err(format!("the folder is also used by {}: remove the container only", st(f, "used_by"))); } }
    let snap = req["snapshot"] != false;
    begin("container.remove", &name.clone(), format!("Removal of {name}"), move |say| {
        let mut did = Vec::new();
        if snap && mode != "container" {
            say("Taking a snapshot first");
            // a volume lives in the Docker dataset, a folder in the dataset of the apps: each one gets its own snapshot
            let mut sets: Vec<String> = arr(&pv, "volumes").iter().map(|v| v["dataset"].as_str().map(str::to_string)).collect::<Option<_>>().ok_or("the dataset of a volume was not found, so no snapshot could be taken: nothing was removed")?;
            if let Some(f) = &folder { sets.push(f["dataset"].as_str().ok_or("no snapshot could be taken: nothing was removed")?.into()); }
            sets.sort();
            sets.dedup();
            for ds in sets { did.push(format!("snapshot {}", snapshot(&ds, &format!("before-remove-{name}")).map_err(|e| format!("no snapshot, nothing was removed: {e}"))?)); }
        }
        say("Removing the container");
        cmd(&["docker", "rm", "-f", &name], 120)?;
        did.push("container removed".into());
        if mode != "container" {
            for v in arr(&pv, "volumes") { say("Removing its volumes"); cmd(&["docker", "volume", "rm", st(v, "name")], 60)?; did.push(format!("volume {} removed", st(v, "name"))); }
        }
        if let Some(f) = folder { say("Moving its folder"); did.push(cleanup::set_aside(st(&f, "path"))?); }
        Ok(did.join(", "))
    })
}

// ---------------------------------------------------------------- the list
fn plain(act: &str, target: &str) -> Result<String, String> {
    match act {
        "container.start" | "container.stop" | "container.restart" => {
            one(target)?;
            let verb = &act[10..];
            let r = cmd(&["docker", verb, target], 150);
            cache::drop_key("containers");
            r
        }
        "pool.scrub" => {
            let s = server::storage()?;
            let q = arr(&s, "pools").iter().find(|q| q["name"] == target).ok_or(format!("no pool named {target}"))?;
            if q["scan"]["running"] == true { return Err(format!("a {} is already running on {target}", st(&q["scan"], "kind"))); }
            cmd(&["zpool", "scrub", target], 60)?;
            cache::drop_key("storage");
            Ok(format!("scrub started on {target}"))
        }
        "dataset.snapshot" => {
            if !valid_dataset(target) { return Err("invalid dataset name".into()); }
            cmd(&["zfs", "list", "-H", "-o", "name", target], 30).map_err(|_| format!("no dataset named {target}"))?;
            Ok(format!("snapshot {} created", snapshot(target, "manual-nasmonitor")?))
        }
        "disk.short" | "disk.long" => {
            if server::base_disk(target).as_deref() != Some(target) { return Err("invalid disk name".into()); }
            let kind = &act[5..];
            cmd(&["smartctl", "-t", kind, &format!("/dev/{target}")], 30)?;
            cache::drop_key(&format!("smart:{target}"));
            cache::drop_key("disks");
            Ok(format!("{kind} test started on {target}"))
        }
        "watchdog.run" => {
            let w = conf::file("watchdog_script").filter(|w| w.exists()).ok_or("no watchdog_script in agent.json")?;
            cmd(&["python3", &w.to_string_lossy()], 300).map(|_| {
                let o = server::parse_watchdog(&conf::read("watchdog_log"));
                let bad: Vec<&str> = o.as_object().into_iter().flatten().filter(|x| x.1["ok"] == false).map(|x| x.0.as_str()).collect();
                if bad.is_empty() { "all checks passed".into() } else { format!("not passed: {}", bad.join(", ")) }
            })
        }
        "job.run" => run_job(target),
        "issue.ack" | "issue.snooze" | "issue.unack" => { let (ok, s) = issues::quiet(target, act); if ok { Ok(s) } else { Err(s) } }
        "update.ignore" => { let (ok, s) = updates::ignore(target); if ok { Ok(s) } else { Err(s) } }
        "update.check" => { cache::drop_key("apps"); cache::refresh("updates", 0.0, updates::check); Ok("checking every image, about 1 minute".into()) }
        "update.app" => update_app(target),
        "update.container" => update_container(target),
        "update.all" => update_all(),
        "app.start" => switch_app(target, true),
        "app.stop" => switch_app(target, false),
        "limits.set" => crate::guard::set_limits(target),
        "limit.box" => crate::guard::set_box(target),
        "heal.set" => crate::guard::set_heal(target),
        "cleanup.weekly" => {
            if !["on", "off"].contains(&target) { return Err("on or off".into()); }
            write_json(&here("cleanup.json"), &json!({ "weekly": target == "on" }));
            Ok(if target == "on" { "every Sunday at 04:00: unused image layers and build cache only" } else { "the weekly clean up is off" }.into())
        }
        _ => Err("this action is not allowed".into()),
    }
}
const PLAIN: [&str; 23] = ["container.start", "container.stop", "container.restart", "pool.scrub", "dataset.snapshot", "disk.short", "disk.long", "watchdog.run", "job.run",
    "issue.ack", "issue.snooze", "issue.unack", "update.ignore", "update.check", "update.app", "update.container", "cleanup.weekly", "update.all", "app.start", "app.stop", "limits.set", "limit.box", "heal.set"];
/// No pace and no log line for choices that change nothing on the server.
const LIGHT: [&str; 9] = ["limits.set", "limit.box", "heal.set", "issue.ack", "issue.snooze", "issue.unack", "update.ignore", "update.check", "cleanup.weekly"];
/// These need "confirm": true, set by the app only after the second click.
const CONFIRM: [&str; 6] = ["update.all", "app.stop", "update.app", "update.container", "container.remove", "cleanup.apply"];

pub fn handle(req: &Value) -> (u16, Value) {
    let act = st(req, "action").to_string();
    let mut target = cut(st(req, "target").trim(), 200);
    if target.is_empty() { if let Some(n) = req["target"].as_i64() { target = n.to_string(); } }
    let ans = |code: u16, ok: bool, s: &str| (code, json!({ "ok": ok, "text": s, "action": clean(&act, 80), "target": clean(&target, 200), "wait": code == 429 }));
    if !PLAIN.contains(&act.as_str()) && !["container.remove", "cleanup.apply"].contains(&act.as_str()) { return ans(422, false, "this action is not allowed"); }
    if CONFIRM.contains(&act.as_str()) && req["confirm"] != true { return ans(422, false, "this action needs a second click"); }
    let light = LIGHT.contains(&act.as_str());
    let pace = |rec: bool| PACE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Pace::default).check(&act, &target, now(), rec);
    if !light { if let Err(e) = pace(false) { return ans(429, false, &e); } }
    let Ok(_g) = ONE.try_lock() else { return ans(409, false, "another action is running, try again in a minute") };
    if !light { if let Err(e) = pace(true) { return ans(429, false, &e); } }
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match act.as_str() {
        "container.remove" => remove(req),
        "cleanup.apply" => { let w = cleanup::take(st(req, "preview_id"))?; begin(&act, "", "Clean up".into(), move |say| cleanup::apply(&w, say)) }
        _ => plain(&act, &target),
    })).unwrap_or_else(|_| Err("stopped by an error in the agent".into()));
    let (ok, said) = match r { Ok(s) => (true, s), Err(s) => (false, s) };
    let said = mask(&cut(&said, 600));
    // a started task writes its own line when it ends
    let task = ok && (CONFIRM.contains(&act.as_str()) || act == "app.start");
    if !light && !task { record(&act, &target, ok, &said); }
    cache::drop_key("issues");
    let (c, mut v) = ans(if ok { 200 } else { 422 }, ok, &said);
    v["task"] = json!(task);
    (c, v)
}
pub fn weekly_loop() {
    loop {
        std::thread::sleep(Duration::from_secs(1200));
        let on = read_json(&here("cleanup.json")).unwrap_or_default();
        let day = stamp("%Y-%m-%d");
        if on["weekly"] == true && server::weekday() == 0 && stamp("%H") == "04" && st(&on, "last") != day {
            write_json(&here("cleanup.json"), &json!({ "weekly": true, "last": day }));
            let _ = begin("cleanup.weekly", "", "Weekly clean up".into(), |say| cleanup::weekly(say));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pace_holds_back_repeats_and_floods() {
        let mut q = Pace::default();
        assert!(q.check("a", "x", 0.0, true).is_ok());
        assert!(q.check("a", "x", 30.0, true).unwrap_err().contains("in 31 s"));
        assert!(q.check("a", "x", 61.0, true).is_ok());
        for i in 0..10 { assert!(q.check("b", &i.to_string(), 62.0, true).is_ok()); }
        assert!(q.check("c", "x", 63.0, true).unwrap_err().contains("12 actions"));
        assert!(q.check("c", "x", 700.0, true).is_ok());
    }
    #[test]
    fn only_safe_jobs_run() {
        let w = vec!["doctor".to_string(), "mail".into()];
        assert!(runnable("Home Doctor", "python3 doctor.py", true, &w) && !runnable("Home Doctor", "python3 doctor.py", true, &[]));
        assert!(!runnable("Home Doctor", "rm -rf /x", true, &w));
        assert!(!runnable("Mail backup", "x", true, &w) && !runnable("Doctor", "x", false, &w) && !runnable("Something", "x", true, &w));
    }
    #[test]
    fn refused_without_a_second_click_or_off_the_list() {
        assert_eq!(handle(&json!({ "action": "system.reboot", "target": "x" })).0, 422);
        for a in CONFIRM { assert!(st(&handle(&json!({ "action": a, "target": "web" })).1, "text").contains("second click"), "{a}"); }
        assert!(remove(&json!({ "target": "web", "mode": "all", "confirm_name": "we" })).unwrap_err().contains("exact name"));
        assert!(remove(&json!({ "target": "web", "mode": "x", "confirm_name": "web" })).is_err());
    }
}
