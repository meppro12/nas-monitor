//! Space that can be given back. A scan lists items, a preview fixes the choice for 10 minutes, and only that preview can be applied.
//! Folders are never deleted: they are moved to "set_aside_folder" of agent.json, and offered only when that is set.
use crate::util::*;
use crate::{conf, re, server};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

/// Never offered, whatever the lists say. More names: "keep_folders" in agent.json.
const KEEP: [&str; 9] = ["nas-agent", "backups", "backup", "ix-applications", "ix-apps", "stacks", "dockge", "portainer", "arcane"];
const OLD_S: i64 = 30 * 86400;

fn docker_lines(c: &[&str], t: u64) -> Result<Vec<Value>, String> {
    let r = run(c, t);
    if r.ok() { Ok(server::json_lines(&r.out)) } else { Err(r.said(200)) }
}
/// A folder belongs to an app that exists when a container mounts it, or carries its name.
pub fn in_use(dir: &str, boxes: &[Value]) -> bool {
    let b = dir.rsplit('/').next().unwrap_or("").to_lowercase();
    boxes.iter().any(|c| {
        let cl = |s: &str| s.to_lowercase().trim_start_matches("ix-").to_string();
        let (n, q) = (cl(st(c, "name")), cl(st(c, "project")));
        n == b || q == b || n.starts_with(&format!("{b}-")) || arr(c, "mounts").iter().any(|m| { let s = st(m, "source"); s == dir || s.starts_with(&format!("{dir}/")) })
    })
}
/// Everything outside Docker that can use a folder: running programs, the start commands and cron jobs of TrueNAS,
/// services, and the own scripts of the person. When one of these lists cannot be read, no folder is offered at all.
pub fn host_uses() -> Result<String, String> {
    if !truenas() { return Err("the jobs of this server cannot all be read".into()); }
    let mut t = String::new();
    for e in std::fs::read_dir(p("/proc")).map_err(|e| e.to_string())?.flatten() {
        if !e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) { continue; }
        t.push_str(&text(&e.path().join("cmdline")).replace('\0', " "));
        for l in ["exe", "cwd"] { if let Ok(x) = std::fs::read_link(e.path().join(l)) { t.push_str(&format!(" {} ", x.display())); } }
        t.push('\n');
    }
    for m in ["initshutdownscript.query", "cronjob.query"] { t.push_str(&midclt(m, &[], 30)?.to_string().replace("},", "}\n")); }
    let u = run(&["systemctl", "show", "--type=service,timer,mount", "--property=ExecStart,WorkingDirectory,Where", "*"], 20);
    if !u.ok() { return Err(format!("services not read: {}", u.said(100))); }
    t.push_str(&u.out);
    for d in conf::folders("script_folders").into_iter().chain(["/etc/systemd/system".to_string()]) {
        for e in std::fs::read_dir(p(&d)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let small = e.metadata().map(|m| m.is_file() && m.len() < 2_000_000).unwrap_or(false);
            if small && [".sh", ".py", ".service", ".yaml", ".yml", ".env", ".json"].iter().any(|x| n.ends_with(x)) { t.push_str(&text(&e.path())); }
        }
    }
    Ok(t)
}
/// The folder is named in that text as a whole word: /mnt/data/apps/web does not match /mnt/data/apps/web2.
pub fn names_folder(dir: &str, uses: &str) -> bool {
    uses.match_indices(dir).any(|(i, _)| !uses[i + dir.len()..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)))
}
/// Every place agent.json names, and the folder of the agent itself: what the person pointed at is in use.
fn own_folders() -> Vec<String> {
    let root = p("").to_string_lossy().into_owned();
    let me = here("").to_string_lossy().trim_end_matches('/').to_string();
    conf::places().into_iter().chain([me.strip_prefix(&root).unwrap_or(&me).to_string()]).collect()
}
/// One of these places is the folder, or lies in it.
pub fn holds(dir: &str, places: &[String]) -> bool {
    places.iter().any(|x| x == dir || x.starts_with(&format!("{dir}/")))
}
fn item(id: String, name: String, size: u64, note: &str) -> Value {
    json!({ "id": id, "name": name, "size": size, "note": note })
}
pub fn scan() -> Result<Value, String> {
    let boxes = server::containers()?;
    let boxes = boxes.as_array().cloned().unwrap_or_default();
    let ids: Vec<String> = boxes.iter().map(|c| st(c, "id").to_string()).collect();
    let used: HashSet<String> = server::inspect(&ids).iter().map(|c| st(c, "Image").to_string()).collect();
    let mut groups = Vec::new();
    let mut group = |key: &str, title: &str, about: &str, items: Vec<Value>, on: bool| {
        let size: u64 = items.iter().filter_map(|i| i["size"].as_u64()).sum();
        groups.push(json!({ "key": key, "title": title, "about": about, "items": items, "size": size, "on": on }));
    };
    let images = docker_lines(&["docker", "images", "--no-trunc", "--format", "{{json .}}"], 60)?;
    let (mut named, mut bare) = (Vec::new(), Vec::new());
    let mut seen = HashSet::new();
    for i in &images {
        let id = st(i, "ID").to_string();
        if used.contains(&id) || !seen.insert(id.clone()) || !hit(re!(r"^sha256:[0-9a-f]{64}$"), &id) { continue; }
        let size = parse_size(st(i, "Size"));
        if st(i, "Repository") == "<none>" || st(i, "Tag") == "<none>" { bare.push(item(format!("image|{id}"), format!("Layer {}", &id[7..19]), size, st(i, "CreatedSince"))); }
        else { named.push(item(format!("image|{id}"), format!("{}:{}", st(i, "Repository"), st(i, "Tag")), size, st(i, "CreatedSince"))); }
    }
    group("dangling", "Image layers without a name", "Left by updates and builds. No container uses them.", bare, true);
    group("images", "Unused images", "No container uses them, running or stopped. Docker downloads them again if needed. Images you built yourself must be built again.", named, false);
    let df = docker_lines(&["docker", "system", "df", "--format", "{{json .}}"], 180)?;
    let cache = df.iter().find(|x| st(x, "Type") == "Build Cache").map(|x| parse_size(st(x, "Reclaimable"))).unwrap_or(0);
    group("cache", "Build cache", "Speeds up the next build only.", if cache > 0 { vec![item("cache|all".into(), "Build cache".into(), cache, "")] } else { vec![] }, true);
    let stopped: Vec<Value> = boxes.iter().filter(|c| ["exited", "dead", "created"].contains(&st(c, "state")) && !st(c, "name").starts_with("ix-") && !st(c, "project").starts_with("ix-"))
        .map(|c| item(format!("box|{}", st(c, "name")), st(c, "name").into(), 0, st(c, "status"))).collect();
    group("stopped", "Stopped containers", "Only the container goes, its data stays.", stopped, false);
    let vols: Vec<Value> = run(&["docker", "volume", "ls", "-q", "-f", "dangling=true"], 60).out.lines().filter(|v| valid_name(v)).map(|v| {
        let at = run(&["docker", "volume", "inspect", "-f", "{{.Mountpoint}}", v], 20).out.trim().to_string();
        let size = if at.starts_with('/') { crate::actions::folder_size(&at) } else { None };
        item(format!("volume|{v}"), v.into(), size.unwrap_or(0), "")
    }).collect();
    group("volumes", "Unused volumes", "No container uses them, but they can hold data of an app you removed. This cannot be undone.", vols, false);
    // both folders set, or no folder is offered
    let apps = conf::folder("apps_folder").filter(|_| conf::folder("set_aside_folder").is_some()).unwrap_or_default();
    let keep: Vec<String> = KEEP.iter().map(|x| x.to_string()).chain(conf::list("keep_folders")).collect();
    let own = own_folders();
    let mut dirs: Vec<String> = if apps.is_empty() { vec![] } else { std::fs::read_dir(p(&apps)).map(|d| d.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default() };
    dirs.sort();
    let uses = if dirs.is_empty() { Ok(String::new()) } else { host_uses() };
    if let Err(e) = &uses { log(&format!("app folders not offered: {e}")); dirs.clear(); }
    let uses = uses.unwrap_or_default();
    let left: Vec<Value> = dirs.iter().filter(|n| !n.starts_with('.') && valid_name(n) && !keep.contains(n)).map(|n| format!("{apps}/{n}")).filter(|d| !in_use(d, &boxes) && !names_folder(d, &uses) && !holds(d, &own))
        .map(|d| { let s = crate::actions::folder_size(&d).unwrap_or(0); item(format!("folder|{d}"), d, s, "") }).collect();
    group("folders", "App folders without a container", "No container, program, start command or job uses them. Moved to your set aside folder, not deleted: this frees no space until you delete them there.", left, false);
    let limit = now() as i64 - OLD_S;
    let mut snaps: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for l in server::snapshot_lines().unwrap_or_default().lines() { if let Some((ds, _, u)) = old_auto(l, limit) { let e = snaps.entry(ds).or_default(); e.0 += 1; e.1 += u; } }
    group("snapshots", "Automatic snapshots older than 30 days", "You lose the way back to those days. The size is the least you get back.",
        snaps.into_iter().map(|(d, (n, u))| item(format!("snaps|{d}"), d, u, &format!("{n} snapshots"))).collect(), false);
    let w = read_json(&here("cleanup.json")).unwrap_or_default();
    Ok(json!({ "groups": groups, "at": now() as i64, "weekly": w["weekly"] == true, "kept": keep }))
}
/// (dataset, snapshot, used) of an automatic snapshot made before the limit. Manual ones are never listed.
fn old_auto(l: &str, limit: i64) -> Option<(String, String, u64)> {
    let f: Vec<&str> = l.split('\t').collect();
    let (ds, s) = f.first()?.split_once('@')?;
    let made: i64 = f.get(1)?.parse().ok()?;
    (s.starts_with("auto-") && made < limit && valid_dataset(ds) && valid_name(s)).then(|| (ds.into(), s.into(), f.get(2).and_then(|x| x.parse().ok()).unwrap_or(0)))
}

type Kept = HashMap<String, (f64, Vec<Value>)>;
static PREVIEWS: Mutex<Option<Kept>> = Mutex::new(None);
/// Only items the last scan found, so a request cannot name anything else.
pub fn preview(ids: &[String], scan: &Value) -> Value {
    let all: Vec<&Value> = arr(scan, "groups").iter().flat_map(|g| arr(g, "items")).collect();
    let pick: Vec<Value> = ids.iter().filter_map(|i| all.iter().find(|x| st(x, "id") == i).map(|x| (*x).clone())).collect();
    if pick.is_empty() || pick.len() != ids.len() { return json!({ "ok": false, "error": "The list changed. Scan again and choose again." }); }
    let id = format!("{:x}{:x}", (now() * 1e6) as u64, std::process::id());
    let mut g = PREVIEWS.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(HashMap::new);
    m.retain(|_, v| now() - v.0 < 600.0);
    m.insert(id.clone(), (now(), pick.clone()));
    json!({ "ok": true, "preview_id": id, "items": pick, "size": pick.iter().filter_map(|x| x["size"].as_u64()).sum::<u64>() })
}
pub fn take(id: &str) -> Result<Vec<Value>, String> {
    let mut g = PREVIEWS.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashMap::new).remove(id).filter(|v| now() - v.0 < 600.0).map(|v| v.1).ok_or("this preview is older than 10 minutes: preview again".into())
}
/// Move a folder of "apps_folder" to "set_aside_folder". Nothing is deleted, nothing is overwritten.
pub fn set_aside(dir: &str) -> Result<String, String> {
    let (apps, aside) = (conf::folder("apps_folder").ok_or("no apps_folder in agent.json")?, conf::folder("set_aside_folder").ok_or("no set_aside_folder in agent.json")?);
    let name = dir.strip_prefix(&format!("{apps}/")).filter(|n| valid_name(n)).ok_or("only a folder of apps_folder can be moved")?;
    std::fs::create_dir_all(p(&aside)).map_err(|e| e.to_string())?;
    let to = format!("{aside}/{name} {}", stamp("%Y%m%d-%H%M%S"));
    let r = run(&["mv", "-n", "--", &p(dir).to_string_lossy(), &p(&to).to_string_lossy()], 3600);
    if r.ok() && !p(dir).exists() { Ok(format!("{dir} moved to {to}")) } else { Err(format!("{dir} was not moved: {}", r.said(200))) }
}
fn one(id: &str) -> Result<(), String> {
    let (kind, what) = id.split_once('|').ok_or("unknown item")?;
    let go = |c: &[&str], t: u64| { let r = run(c, t); if r.ok() { Ok(()) } else { Err(r.said(200)) } };
    match kind {
        // without -f: docker itself refuses what is in use
        "image" => go(&["docker", "image", "rm", what], 120).or_else(|e| if e.contains("must be forced") && !e.contains("container") { go(&["docker", "image", "rm", "-f", what], 120) } else { Err(e) }),
        "cache" => go(&["docker", "builder", "prune", "-f"], 900),
        "box" => go(&["docker", "rm", what], 60),
        "volume" => go(&["docker", "volume", "rm", what], 60),
        "folder" => {
            let boxes = server::containers()?;
            if in_use(what, boxes.as_array().map(|a| a.as_slice()).unwrap_or(&[])) { return Err("a container uses it now".into()); }
            if holds(what, &own_folders()) { return Err("agent.json names it".into()); }
            if names_folder(what, &host_uses()?) { return Err("a program or a job of the server uses it".into()); }
            set_aside(what).map(|_| ())
        }
        "snaps" => {
            let limit = now() as i64 - OLD_S;
            let names: Vec<String> = server::snapshot_lines()?.lines().filter_map(|l| old_auto(l, limit)).filter(|x| x.0 == what).map(|x| x.1).collect();
            for part in names.chunks(50) { go(&["zfs", "destroy", &format!("{what}@{}", part.join(","))], 600)?; }
            Ok(())
        }
        _ => Err("unknown item".into()),
    }
}
pub fn apply(items: &[Value], say: &dyn Fn(&str)) -> Result<String, String> {
    let (mut done, mut size, mut bad) = (0, 0u64, Vec::new());
    for (i, x) in items.iter().enumerate() {
        say(&format!("{} of {}: {}", i + 1, items.len(), st(x, "name")));
        match one(st(x, "id")) {
            Ok(()) => { done += 1; if !st(x, "id").starts_with("folder|") { size += x["size"].as_u64().unwrap_or(0); } }
            Err(e) => bad.push(format!("{}: {}", st(x, "name"), cut(&e, 120))),
        }
    }
    let s = format!("{done} of {} cleaned, about {:.1} GB", items.len(), size as f64 / 1e9);
    if bad.is_empty() { Ok(s) } else { Err(format!("{s}. Not cleaned: {}", bad.join("; "))) }
}
pub fn weekly(say: &dyn Fn(&str)) -> Result<String, String> {
    say("Image layers without a name");
    let a = run(&["docker", "image", "prune", "-f"], 900);
    say("Build cache");
    let b = run(&["docker", "builder", "prune", "-f"], 900);
    if a.ok() && b.ok() { Ok("image layers without a name and build cache cleaned".into()) } else { Err(format!("{} {}", a.said(150), b.said(150))) }
}
/// The answer of the 2.x versions, for an older app.
pub fn lost_space() -> Result<Value, String> {
    let s = scan()?;
    let g = |k: &str| arr(&s, "groups").iter().find(|g| st(g, "key") == k).map(|g| arr(g, "items").to_vec()).unwrap_or_default();
    let df: Vec<Value> = docker_lines(&["docker", "system", "df", "--format", "{{json .}}"], 180)?.iter().map(|j| json!({ "type": j["Type"], "count": j["TotalCount"], "active": j["Active"], "size": parse_size(st(j, "Size")), "reclaimable": parse_size(st(j, "Reclaimable")) })).collect();
    Ok(json!({ "df": df, "dangling_images": g("dangling").iter().map(|i| json!({ "id": i["name"], "repo": "<none>", "size": i["size"] })).collect::<Vec<_>>(),
        "volumes": g("volumes").iter().map(|i| i["name"].clone()).collect::<Vec<_>>(), "folders": g("folders").iter().map(|i| json!({ "path": i["name"], "size": i["size"] })).collect::<Vec<_>>(), "commands": [] }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_folder_of_a_running_app_is_never_offered() {
        let b = vec![json!({ "name": "homedash-web-1", "project": "x", "mounts": [] }), json!({ "name": "z", "project": "ix-immich", "mounts": [{ "source": "/mnt/data/apps/money/db" }] })];
        assert!(in_use("/mnt/data/apps/homedash", &b) && in_use("/mnt/data/apps/immich", &b) && in_use("/mnt/data/apps/money", &b));
        assert!(names_folder("/mnt/data/apps/vpn", "x /mnt/data/apps/vpn/bin/tailscaled") && names_folder("/mnt/data/apps/vpn", "\"/mnt/data/apps/vpn\"") && !names_folder("/mnt/data/apps/vpn", "/mnt/data/apps/vpn-host/x"));
        let own = vec!["/mnt/data/apps/scripts/x.log".to_string()];
        assert!(holds("/mnt/data/apps/scripts", &own) && !holds("/mnt/data/apps/script", &own) && !holds("/mnt/data/apps/scripts/x", &own));
        assert!(!in_use("/mnt/data/apps/home", &b) && !in_use("/mnt/data/apps/old", &b));
    }
    #[test]
    fn only_a_fresh_preview_of_scanned_items() {
        let s = json!({ "groups": [{ "items": [{ "id": "cache|all", "size": 5 }, { "id": "box|a", "size": 0 }] }] });
        assert_eq!(preview(&["box|b".into()], &s)["ok"], false);
        assert_eq!(preview(&["cache|all".into(), "folder|/etc".into()], &s)["ok"], false);
        let v = preview(&["cache|all".into()], &s);
        assert_eq!(v["size"], 5);
        assert_eq!(take(st(&v, "preview_id")).unwrap().len(), 1);
        assert!(take(st(&v, "preview_id")).is_err(), "used once");
        assert!(take("x").is_err());
    }
    #[test]
    fn only_old_automatic_snapshots() {
        assert!(old_auto("data/a@auto-2026-01-01_00-00\t10\t7", 100).is_some());
        assert!(old_auto("data/a@manual-1\t10\t7", 100).is_none());
        assert!(old_auto("data/a@auto-1\t200\t7", 100).is_none());
        assert!(set_aside("/etc").is_err() && set_aside("/mnt/data/apps/../x").is_err());
    }
}
