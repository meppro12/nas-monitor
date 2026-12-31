//! What the server says: system, alerts, storage, disks, containers, jobs, activity. Read only.
use crate::util::*;
use crate::{cache, conf, re, sample};
use chrono::Datelike;
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap};

type R = Result<Value, String>;

pub fn system() -> R {
    let host = text(&p("/proc/sys/kernel/hostname")).trim().to_string();
    let kernel = text(&p("/proc/sys/kernel/osrelease")).trim().to_string();
    let mut o = json!({ "hostname": host, "kernel": kernel });
    match midclt("system.info", &[], 20) {
        Ok(s) if s.is_object() => {
            for k in ["version", "model", "cores", "physmem", "timezone", "system_product"] { o[k] = s[k].clone(); }
            o["uptime_s"] = json!(s["uptime_seconds"].as_f64().unwrap_or(0.0) as i64);
        }
        r => {
            if truenas() { o["midclt_error"] = json!(r.err().unwrap_or_default()); } else { plain_system(&mut o); }
            o["uptime_s"] = json!(text(&p("/proc/uptime")).split_whitespace().next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) as i64);
        }
    }
    o["utc_offset_s"] = json!(chrono::Local::now().offset().local_minus_utc());
    o["boot_time"] = json!(now() as i64 - o["uptime_s"].as_i64().unwrap_or(0));
    Ok(o)
}

/// Name and size of a server that is not TrueNAS.
fn plain_system(o: &mut Value) {
    let rel = text(&p("/etc/os-release"));
    let name = rel.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).unwrap_or("Linux").trim_matches('"').to_string();
    let mem = text(&p("/proc/meminfo")).lines().find_map(|l| l.strip_prefix("MemTotal:")?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024;
    let cpu = text(&p("/proc/cpuinfo"));
    o["version"] = json!(name);
    o["model"] = json!(cpu.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split_once(':')).map(|x| x.1.trim()).unwrap_or(""));
    o["cores"] = json!(cpu.lines().filter(|l| l.starts_with("processor")).count());
    o["physmem"] = json!(mem);
    o["plain"] = json!(true);
}

pub fn alerts() -> R {
    let all = midclt("alert.list", &[], 20)?;
    let mut out: Vec<Value> = all.as_array().into_iter().flatten().filter(|a| a["dismissed"] != true).map(|a| {
        let when = if a["datetime"].is_object() { &a["datetime"]["$date"] } else { &a["datetime"] };
        let when = when.as_f64().map(|w| if w > 1e11 { w / 1000.0 } else { w } as i64);
        let level = match st(a, "level").to_uppercase().as_str() { "CRITICAL" | "ALERT" | "EMERGENCY" | "ERROR" => "fail", "WARNING" => "warn", _ => "info" };
        let body = if st(a, "formatted").is_empty() { st(a, "text") } else { st(a, "formatted") };
        json!({ "id": if a["uuid"].is_null() { &a["id"] } else { &a["uuid"] }, "level": level, "level_raw": a["level"], "text": cut(body.trim(), 500),
            "source": if st(a, "klass").is_empty() { &a["source"] } else { &a["klass"] }, "time": when })
    }).collect();
    out.sort_by_key(|a| (match st(a, "level") { "fail" => 0, "warn" => 1, _ => 2 }, -a["time"].as_i64().unwrap_or(0)));
    Ok(json!(out))
}

// ---------------------------------------------------------------- storage
fn n(s: &str) -> Value {
    s.trim_end_matches('%').parse::<u64>().map(|x| json!(x)).unwrap_or(Value::Null)
}
pub fn parse_pools(t: &str) -> Vec<Value> {
    t.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        (f.len() >= 7).then(|| json!({ "name": f[0], "size": n(f[1]), "alloc": n(f[2]), "free": n(f[3]), "frag": n(f[4]), "cap": n(f[5]), "health": f[6] }))
    }).collect()
}
/// Per pool: state, status, scan, errors and the device tree.
pub fn parse_status(t: &str) -> HashMap<String, Value> {
    let mut res: HashMap<String, Value> = HashMap::new();
    let (mut cur, mut cfg) = (String::new(), false);
    for raw in t.lines() {
        let line = raw.trim_end();
        let s = line.trim();
        if let Some(x) = s.strip_prefix("pool:") {
            cur = x.trim().to_string();
            res.insert(cur.clone(), json!({ "scan": "", "errors": "", "devices": [], "state": "", "status": "" }));
            cfg = false;
            continue;
        }
        let Some(c) = res.get_mut(&cur) else { continue };
        let mut set = |k: &str, v: &str| c[k] = json!(v.trim());
        if let Some(x) = s.strip_prefix("state:") { set("state", x) }
        else if let Some(x) = s.strip_prefix("status:") { set("status", x) }
        else if let Some(x) = s.strip_prefix("scan:") { set("scan", x) }
        else if let Some(x) = s.strip_prefix("errors:") { set("errors", x); cfg = false }
        else if s.starts_with("config:") { cfg = true }
        else if cfg && !s.is_empty() && !s.starts_with("NAME") {
            let f: Vec<&str> = s.split_whitespace().collect();
            let depth = (line.len() - line.trim_start_matches(['\t', ' ']).len()) / 2;
            let g = |i: usize| f.get(i).copied().unwrap_or("");
            if let Some(d) = c["devices"].as_array_mut() { d.push(json!({ "name": g(0), "state": g(1), "depth": depth, "read": g(2), "write": g(3), "cksum": g(4) })); }
        } else if !cfg && line.starts_with('\t') && !st(c, "scan").is_empty() {
            c["scan"] = json!(format!("{} {s}", st(c, "scan")));
        }
    }
    res
}
/// 'scrub repaired 0B in 01:02:03 with 0 errors on Sun Oct 25 00:24:14 2026'
pub fn scan(t: &str) -> Value {
    let mut o = json!({ "text": t, "kind": "", "running": false, "errors": null, "finished": null });
    if t.is_empty() || t.starts_with("none") { return o; }
    o["kind"] = json!(if t.contains("scrub") { "scrub" } else if t.contains("resilver") { "resilver" } else { "" });
    o["running"] = json!(t.contains("in progress"));
    if let Some(e) = cap(re!(r"with (\d+) errors"), t, 1) { o["errors"] = json!(e.parse::<u64>().ok()); }
    if let Some(d) = cap(re!(r"in ([\d:]+(?: days [\d:]+)?) with"), t, 1) { o["took"] = json!(d); }
    if let Some(d) = cap(re!(r"on (\w{3} \w{3}\s+\d+ \d\d:\d\d:\d\d \d{4})"), t, 1) {
        o["finished"] = json!(local_ts(&d.split_whitespace().collect::<Vec<_>>().join(" "), "%a %b %d %H:%M:%S %Y"));
    }
    if let Some(x) = cap(re!(r"([\d.]+)% done"), t, 1) { o["percent"] = json!(x.parse::<f64>().ok()); }
    o
}
pub fn parse_datasets(t: &str) -> Vec<Value> {
    t.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        (f.len() >= 7).then(|| json!({ "name": f[0], "used": n(f[1]), "avail": n(f[2]), "refer": n(f[3]), "quota": n(f[4]).as_u64().filter(|x| *x > 0), "ratio": f[5],
            "mount": if f[6] == "-" || f[6] == "none" { "" } else { f[6] } }))
    }).collect()
}
pub fn snapshot_lines() -> Result<String, String> {
    let r = run(&["zfs", "list", "-Hp", "-t", "snapshot", "-o", "name,creation,used"], 90);
    if r.code == 127 { return Ok(String::new()); }
    if r.ok() { Ok(r.out) } else { Err(r.said(200)) }
}
/// A server without ZFS: every mounted disk in the same shape as a pool.
pub fn parse_df(t: &str) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    t.lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 6 || !f[0].starts_with("/dev/") || f[0].starts_with("/dev/loop") { return None; }
        let at = f[5..].join(" ");
        if at.starts_with("/boot") || at.starts_with("/snap/") || !seen.insert(f[0].to_string()) { return None; }
        let (used, free) = (f[2].parse::<u64>().ok()?, f[3].parse::<u64>().ok()?);
        Some(json!({ "name": at, "size": used + free, "alloc": used, "free": free, "frag": null, "cap": (100 * used).div_ceil((used + free).max(1)), "health": "ONLINE", "plain": true, "disk": base_disk(f[0]) }))
    }).collect()
}
pub fn parse_snapshots(t: &str) -> Value {
    let mut per: HashMap<String, (u64, i64, String, i64, u64)> = HashMap::new();
    for l in t.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let Some((ds, snap)) = f.first().and_then(|x| x.split_once('@')) else { continue };
        let (Some(c), Some(u)) = (f.get(1).and_then(|x| x.parse::<i64>().ok()), f.get(2).and_then(|x| x.parse::<u64>().ok())) else { continue };
        let d = per.entry(ds.into()).or_insert((0, 0, String::new(), i64::MAX, 0));
        d.0 += 1;
        d.4 += u;
        if c > d.1 { d.1 = c; d.2 = snap.into(); }
        d.3 = d.3.min(c);
    }
    Value::Object(per.into_iter().map(|(k, d)| (k, json!({ "count": d.0, "newest": d.1, "newest_name": d.2, "oldest": d.3, "used": d.4 }))).collect::<Map<_, _>>())
}
pub fn base_disk(dev: &str) -> Option<String> {
    cap(re!(r"^(?:/dev/)?(nvme\d+n\d+|sd[a-z]+|vd[a-z]+)(?:p?\d+)?$"), dev, 1)
}
/// smartctl -j answer in few words, with the counters that say a disk is wearing out and the last self tests.
pub fn parse_smart(j: &Value) -> Value {
    let table = &j["ata_smart_attributes"]["table"];
    let raw = |id: u64| table.as_array().into_iter().flatten().find(|a| a["id"] == id).map(|a| a["raw"]["value"].clone()).unwrap_or(Value::Null);
    let nv = &j["nvme_smart_health_information_log"];
    let mut counters: Vec<Value> = [(5, "Reallocated sectors"), (10, "Spin retries"), (197, "Pending sectors"), (199, "Cable errors")].iter()
        .filter(|x| !raw(x.0).is_null()).map(|x| json!({ "name": x.1, "value": raw(x.0) })).collect();
    for (k, name) in [("media_errors", "Media errors"), ("available_spare", "Spare left, %"), ("percentage_used", "Wear, %"), ("unsafe_shutdowns", "Power cuts")] {
        if !nv[k].is_null() { counters.push(json!({ "name": name, "value": nv[k] })); }
    }
    let ata = &j["ata_smart_self_test_log"]["standard"]["table"];
    let nvt = &j["nvme_self_test_log"]["table"];
    let tests: Vec<Value> = ata.as_array().or(nvt.as_array()).into_iter().flatten().take(5).map(|x| {
        let s = |k: &str| x[k]["string"].as_str().or(x["self_test_code"]["string"].as_str().filter(|_| k == "type")).or(x["self_test_result"]["string"].as_str().filter(|_| k == "status")).unwrap_or("").to_string();
        let result = s("status");
        json!({ "type": s("type"), "status": result, "ok": x["status"]["passed"].as_bool().unwrap_or(result.to_lowercase().contains("without error")), "hours": x["lifetime_hours"].as_u64().or(x["power_on_hours"].as_u64()) })
    }).collect();
    let run = &j["ata_smart_data"]["self_test"]["status"];
    let left = run["remaining_percent"].as_u64().or_else(|| j["nvme_self_test_log"]["current_self_test_completion_percent"].as_u64().map(|x| 100u64.saturating_sub(x)).filter(|x| *x < 100));
    let passed = j["smart_status"]["passed"].as_bool();
    json!({ "smart": match passed { Some(true) => "passed", Some(false) => "failed", None => "unknown" }, "temp": j["temperature"]["current"], "power_on_hours": j["power_on_time"]["hours"],
        "reallocated": raw(5), "wear_percent": nv["percentage_used"], "counters": counters, "tests": tests, "test_left": left })
}
pub fn smart(name: &str) -> R {
    // -n standby: a sleeping disk is not woken up just to be read
    let r = run(&["smartctl", "-n", "standby", "-j", "-H", "-A", "-i", "-c", "-l", "selftest", &format!("/dev/{name}")], 30);
    if r.code == 2 && r.out.to_lowercase().contains("standby") { return Ok(json!({ "smart": "standby" })); }
    Ok(serde_json::from_str::<Value>(&r.out).map(|j| parse_smart(&j)).unwrap_or_else(|_| json!({ "smart": "unknown" })))
}
fn disks() -> R {
    let r = run(&["lsblk", "-J", "-b", "-d", "-o", "NAME,SIZE,MODEL,SERIAL,TYPE,TRAN,ROTA"], 15);
    if r.code == 127 { return Ok(json!([])); }
    if !r.ok() { return Err(r.said(200)); }
    let j: Value = serde_json::from_str(&r.out).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for d in arr(&j, "blockdevices") {
        let name = st(d, "name").to_string();
        if st(d, "type") != "disk" || ["zd", "loop", "sr", "zram", "ram", "fd"].iter().any(|x| name.starts_with(x)) { continue; }
        let mut o = json!({ "name": name, "size": d["size"].as_u64().or(d["size"].as_str().and_then(|x| x.parse().ok())).unwrap_or(0), "model": st(d, "model").trim(), "serial": st(d, "serial").trim(),
            "bus": st(d, "tran"), "kind": if d["rota"] == true || d["rota"] == "1" { "HDD" } else { "SSD" } });
        let nm = name.clone();
        if let Some(s) = cache::get(&format!("smart:{name}"), 900.0, move || smart(&nm)).as_object() { for (k, v) in s { o[k] = v.clone(); } }
        out.push(o);
    }
    Ok(json!(out))
}
/// Keeps every change of the counters that say a disk or its cable gets worse. Returns the ones that rose in the last 7 days.
pub fn worse(disks: &[Value], seen: &mut Map<String, Value>, t: i64) -> Vec<(String, String, u64, u64)> {
    let mut out = Vec::new();
    for d in disks {
        for c in arr(d, "counters").iter().filter(|c| ["Reallocated sectors", "Pending sectors", "Media errors", "Cable errors", "Spin retries"].contains(&st(c, "name"))) {
            let Some(v) = c["value"].as_u64() else { continue };
            let k = format!("{}|{}|{}", st(d, "name"), st(d, "serial"), st(c, "name"));
            let h = seen.entry(k).or_insert_with(|| json!([]));
            let Some(h) = h.as_array_mut() else { continue };
            if h.last().and_then(|x| x[1].as_u64()) != Some(v) { h.push(json!([t, v])); }
            while h.len() > 50 { h.remove(0); }
            // the value 7 days ago, or the first one known
            let old = h.iter().rev().find(|x| x[0].as_i64().unwrap_or(0) <= t - 7 * 86400).or(h.first()).and_then(|x| x[1].as_u64()).unwrap_or(v);
            if v > old { out.push((st(d, "name").into(), st(c, "name").into(), old, v)); }
        }
    }
    out
}
pub fn storage() -> R {
    let r = run(&["zpool", "list", "-Hp", "-o", "name,size,alloc,free,frag,cap,health"], 20);
    let plain = r.code == 127;
    if !r.ok() && !plain { return Err(r.said(200)); }
    let mut pools = if plain { parse_df(&run(&["df", "-P", "-B1", "-x", "squashfs", "-x", "erofs", "-x", "iso9660", "-x", "tmpfs", "-x", "overlay"], 15).out) } else { parse_pools(&r.out) };
    let status = parse_status(&run(&["zpool", "status", "-LP"], 20).out);
    let mut owner: HashMap<String, String> = HashMap::new();
    for q in pools.iter_mut() {
        let name = st(q, "name").to_string();
        if let Some(d) = q["disk"].as_str() { owner.entry(d.into()).or_insert(name.clone()); }
        let s = status.get(&name).cloned().unwrap_or(json!({}));
        for d in arr(&s, "devices") { if let Some(b) = base_disk(st(d, "name")) { owner.entry(b).or_insert(name.clone()); } }
        q["scan"] = scan(st(&s, "scan"));
        q["errors"] = json!(st(&s, "errors"));
        q["status_text"] = json!(st(&s, "status"));
        q["devices"] = json!(arr(&s, "devices"));
        q["trend"] = sample::pool_trend(&name);
    }
    let mut sets = parse_datasets(&run(&["zfs", "list", "-Hp", "-d", "2", "-o", "name,used,avail,refer,quota,compressratio,mountpoint"], 30).out);
    let snaps = cache::get("snapshots", 900.0, || snapshot_lines().map(|t| parse_snapshots(&t)));
    let good = snaps.get("error").is_none();
    if good { for d in sets.iter_mut() { let s = snaps.get(st(d, "name")).cloned().unwrap_or(json!({ "count": 0 })); d["snapshots"] = s; } }
    let mut dl = (*cache::get("disks", 300.0, disks)).clone();
    for d in dl.as_array_mut().into_iter().flatten() { let o = owner.get(st(d, "name")).cloned().unwrap_or_default(); d["pool"] = json!(o); }
    let f = here("disk_watch.json");
    let mut seen = read_json(&f).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let before = seen.clone();
    let rose: Vec<Value> = worse(dl.as_array().map(|a| a.as_slice()).unwrap_or(&[]), &mut seen, now() as i64).into_iter().map(|w| json!({ "disk": w.0, "name": w.1, "from": w.2, "to": w.3 })).collect();
    if seen != before { write_json(&f, &Value::Object(seen)); }
    let total = good.then(|| snaps.as_object().map(|m| m.values().filter_map(|v| v["count"].as_u64()).sum::<u64>())).flatten();
    Ok(json!({ "pools": pools, "datasets": sets, "disks": dl, "snapshot_total": total, "rising": rose }))
}

// ---------------------------------------------------------------- containers
pub const MUST: &str = "Must run";
/// The containers that must always run: the list "must_run", and the lines TIER1="a b" of an own start script.
pub fn boot_tiers() -> HashMap<String, String> {
    let t = conf::read("boot_order_file");
    let mut m: HashMap<String, String> = conf::list("must_run").into_iter().map(|n| (n, MUST.to_string())).collect();
    for l in t.lines() {
        let l = l.trim();
        if let Some((k, v)) = l.split_once("=\"").filter(|x| x.0.starts_with("TIER") && x.0.len() > 4 && x.0.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) {
            for c in v.split('"').next().unwrap_or("").split_whitespace() { m.entry(c.to_string()).or_insert(k.replace("TIER", "Tier ")); }
        }
    }
    m
}
pub fn json_lines(t: &str) -> Vec<Value> {
    t.lines().filter_map(|l| serde_json::from_str(l.trim()).ok()).collect()
}
pub fn inspect(ids: &[String]) -> Vec<Value> {
    if ids.is_empty() { return vec![]; }
    let mut cmd = vec!["docker".to_string(), "inspect".into(), "--type".into(), "container".into()];
    cmd.extend(ids.iter().cloned());
    // one container that disappears meanwhile gives an exit code, the others are still printed
    serde_json::from_str::<Vec<Value>>(&run(&cmd, 60).out).unwrap_or_default()
}
pub fn containers() -> R {
    let r = run(&["docker", "ps", "-a", "--no-trunc", "--format", "{{json .}}"], 60);
    // no Docker on this server is not a fault
    if r.code == 127 { return Ok(json!([])); }
    if !r.ok() { return Err(r.said(200)); }
    let rows = json_lines(&r.out);
    let ids: Vec<String> = rows.iter().map(|x| st(x, "ID").to_string()).collect();
    let insp: HashMap<String, Value> = inspect(&ids).into_iter().map(|c| (st(&c, "Id").to_string(), c)).collect();
    let stats = cache::good("cstats");
    let tiers = boot_tiers();
    let mut out: Vec<Value> = rows.iter().map(|r| {
        let name = st(r, "Names");
        let none = Value::Null;
        let c = insp.get(st(r, "ID")).unwrap_or(&none);
        let lab = &c["Config"]["Labels"];
        let ports: BTreeSet<u32> = st(r, "Ports").split(", ").filter_map(|x| x.split_once("->")?.0.rsplit(':').next()?.parse().ok()).collect();
        let mounts: Vec<Value> = arr(c, "Mounts").iter().map(|m| json!({ "type": m["Type"], "name": m["Name"], "source": m["Source"], "target": m["Destination"], "ro": m["RW"] == false })).collect();
        json!({ "name": name, "id": cut(st(r, "ID"), 64), "image": st(r, "Image"), "state": st(r, "State"), "status": st(r, "Status"), "ports": ports.iter().map(|x| x.to_string()).collect::<Vec<_>>(),
            "tier": tiers.get(name).cloned().unwrap_or_default(), "project": st(lab, "com.docker.compose.project"), "restarts": c["RestartCount"].as_u64().unwrap_or(0),
            "started": c["State"]["StartedAt"], "created": c["Created"], "exit": c["State"]["ExitCode"], "health": c["State"]["Health"]["Status"], "policy": c["HostConfig"]["RestartPolicy"]["Name"],
            "mounts": mounts, "networks": c["NetworkSettings"]["Networks"].as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default(),
            "cpu": stats[name]["cpu"], "mem": stats[name]["mem"] })
    }).collect();
    out.sort_by_key(|x| (st(x, "state") == "running", st(x, "name").to_string()));
    Ok(json!(out))
}
pub fn container_stats() -> R {
    let r = run(&["docker", "stats", "--no-stream", "--format", "{{json .}}"], 60);
    // no Docker on this server is not a fault
    if r.code == 127 { return Ok(json!([])); }
    if !r.ok() { return Err(r.said(200)); }
    Ok(Value::Object(json_lines(&r.out).iter().map(|s| (st(s, "Name").to_string(), json!({ "cpu": st(s, "CPUPerc").trim_end_matches('%').parse::<f64>().unwrap_or(0.0),
        "mem": parse_size(st(s, "MemUsage").split('/').next().unwrap_or("")) }))).collect::<Map<_, _>>()))
}

// ---------------------------------------------------------------- jobs
fn cron(s: &Value) -> String {
    ["minute", "hour", "dom", "month", "dow"].iter().map(|k| s[*k].as_str().unwrap_or("*").to_string()).collect::<Vec<_>>().join(" ")
}
pub fn parse_watchdog(t: &str) -> Value {
    let mut o = Map::new();
    let r = re!(r"^(\d{4}-\d\d-\d\d \d\d:\d\d) (OK  |FAIL) (\w+): (.*)$");
    let lines: Vec<&str> = t.lines().collect();
    for l in lines.iter().rev().take(400).rev() {
        if let Ok(Some(c)) = r.captures(l) {
            let g = |i: usize| c.get(i).map(|m| m.as_str()).unwrap_or("");
            o.insert(g(3).to_string(), json!({ "time": format!("{} UTC", g(1)), "ok": g(2).trim() == "OK", "text": g(4).replace(" (not pushed)", "") }));
        }
    }
    Value::Object(o)
}
pub fn jobs() -> R {
    let q = |m: &str, f: &dyn Fn(&Value) -> Value| match midclt(m, &[], 20) {
        Ok(v) => json!(v.as_array().into_iter().flatten().map(f).collect::<Vec<_>>()),
        Err(e) => oops(e),
    };
    let boot = conf::read("boot_order_log");
    let last = |w: &str| boot.lines().rev().find(|l| l.contains(w)).map(|l| l.trim_matches(['=', ' ']).to_string()).unwrap_or_default();
    let night = conf::file("night_report").and_then(|f| f.metadata().ok()?.modified().ok()).and_then(|t| t.elapsed().ok()).map(|d| json!({ "age_hours": round1(d.as_secs_f64() / 3600.0) }));
    Ok(json!({
        "cron": q("cronjob.query", &|c| { let cmd = st(c, "command"); json!({ "id": c["id"], "description": if st(c, "description").is_empty() { cut(cmd, 80) } else { st(c, "description").into() },
            "command": cut(&mask(cmd), 200), "user": c["user"], "enabled": c["enabled"], "schedule": cron(&c["schedule"]) }) }),
        "snapshot_tasks": q("pool.snapshottask.query", &|t| { let one = t["lifetime_value"] == 1; json!({ "id": t["id"], "dataset": t["dataset"], "recursive": t["recursive"],
            "lifetime": format!("{} {}{}", t["lifetime_value"], st(t, "lifetime_unit").to_lowercase(), if one { "" } else { "s" }), "enabled": t["enabled"], "schedule": cron(&t["schedule"]), "state": t["state"]["state"] }) }),
        "scrub_tasks": q("pool.scrub.query", &|t| json!({ "id": t["id"], "pool": t["pool_name"], "enabled": t["enabled"], "threshold_days": t["threshold"], "schedule": cron(&t["schedule"]) })),
        "cloud_sync": q("cloudsync.query", &|t| json!({ "id": t["id"], "description": t["description"], "enabled": t["enabled"], "state": t["job"]["state"], "finished": t["job"]["time_finished"]["$date"] })),
        "replication": q("replication.query", &|t| json!({ "id": t["id"], "name": t["name"], "enabled": t["enabled"], "state": t["state"]["state"] })),
        "watchdog": parse_watchdog(&conf::read("watchdog_log")),
        "boot_order": { "last_start": last("boot order start"), "last_end": last("boot order end"), "result": last("running containers:") },
        "night_jobs": night.unwrap_or(json!({})),
    }))
}

// ---------------------------------------------------------------- activity and history
pub fn activity() -> Value {
    let r = re!(r"^- (\d{4}-\d\d-\d\d \d\d:\d\d) \| (.*)$");
    let health = conf::read("health_log");
    let mut v: Vec<Value> = health.lines().rev().take(80).filter_map(|l| {
        let c = r.captures(l).ok()??;
        Some(json!({ "time": &c[1], "text": cut(&mask(&c[2]), 400), "source": "Health log" }))
    }).collect();
    v.extend(json_lines(&text(&here("actions.log"))).into_iter().rev().take(50));
    v.sort_by(|a, b| st(b, "time").cmp(st(a, "time")));
    v.truncate(100);
    json!(v)
}
pub fn history() -> Value {
    let j = conf::file("alerts_file").and_then(|f| read_json(&f)).unwrap_or_default();
    let items = arr(&j, "items");
    let alerts: Vec<Value> = items[items.len().saturating_sub(50)..].iter().map(|x| json!({ "at": x["at"], "source": x["source"], "text": cut(&mask(st(x, "text")), 1500) })).collect();
    let log = conf::read("action_log");
    let mut acts: Vec<&str> = log.lines().filter_map(|l| l.strip_prefix("- ")).rev().take(30).collect();
    acts.reverse();
    json!({ "alerts": alerts, "actions": acts })
}
pub fn apps() -> R {
    let mut o = json!({ "truenas": [], "compose": {} });
    match midclt("app.query", &[], 40) {
        Ok(v) => o["truenas"] = json!(v.as_array().into_iter().flatten().map(|a| json!({ "name": a["name"], "state": a["state"], "version": a["version"], "upgrade": a["upgrade_available"] == true,
            "latest": a["latest_version"], "human": a["human_version"], "app_version": a["metadata"]["app_version"], "latest_app": a["latest_app_version"], "notes": a["metadata"]["home"], "image_update": a["image_updates_available"] == true })).collect::<Vec<_>>()),
        Err(e) => o["truenas_error"] = json!(e),
    }
    for c in cache::good("containers").as_array().into_iter().flatten() {
        let k = if st(c, "project").is_empty() { "(no project)" } else { st(c, "project") };
        if !o["compose"][k].is_array() { o["compose"][k] = json!([]); }
        if let Some(a) = o["compose"][k].as_array_mut() { a.push(json!({ "name": c["name"], "state": c["state"] })); }
    }
    Ok(o)
}
pub fn logtail(name: &str, lines: u32) -> Value {
    if !valid_name(name) { return json!({ "ok": false, "error": "invalid container name" }); }
    let rows = cache::good("containers");
    if rows.is_array() && !rows.as_array().into_iter().flatten().any(|c| c["name"] == name) { return json!({ "ok": false, "error": format!("no container named {name}") }); }
    let r = run(&["docker", "logs", "--tail", &lines.clamp(10, 1000).to_string(), "--timestamps", name], 20);
    json!({ "ok": r.ok(), "name": name, "text": mask(&tail(&(r.out + &r.err), 12000 * (lines.max(80) as usize) / 80)) })
}
/// Weekday for the weekly clean up, 0 is Sunday.
pub fn weekday() -> u32 {
    chrono::Local::now().weekday().num_days_from_sunday()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zpool_status_is_read() {
        let t = "  pool: data\n state: ONLINE\n  scan: scrub repaired 0B in 02:03:04 with 0 errors on Sun Dec 13 02:27:05 2026\nconfig:\n\n\tNAME        STATE     READ WRITE CKSUM\n\tdata        ONLINE       0     0     0\n\t  /dev/sda2  ONLINE       0     0     0\n\nerrors: No known data errors\n";
        let s = parse_status(t);
        assert_eq!(s["data"]["devices"].as_array().unwrap().len(), 2);
        assert_eq!(s["data"]["errors"], "No known data errors");
        let c = scan(st(&s["data"], "scan"));
        assert_eq!((c["kind"].as_str(), c["errors"].as_u64(), c["took"].as_str()), (Some("scrub"), Some(0), Some("02:03:04")));
        assert!(c["finished"].as_i64().unwrap() > 1_700_000_000);
        assert_eq!(base_disk("/dev/nvme0n1p3").as_deref(), Some("nvme0n1"));
        assert_eq!(base_disk("mirror-0"), None);
        let going = "  pool: d\n  scan: scrub in progress since Sun\n\t1.2T scanned, 40.5% done, 01:00:00 to go\nconfig:\n";
        assert_eq!(scan(st(&parse_status(going)["d"], "scan"))["percent"], 40.5);
    }
    #[test]
    fn disks_without_zfs() {
        let t = "Filesystem 1-blocks Used Available Capacity Mounted on\nudev 5 0 5 0% /dev\n/dev/sda2 1000 300 650 32% /\n/dev/sda1 9 1 8 1% /boot/efi\n/dev/sdb1 4000 3900 100 98% /srv/my files\n/dev/sda2 1000 300 650 32% /var/x\n/dev/loop3 1 1 0 100% /snap/a\n";
        let d = parse_df(t);
        assert_eq!(d.len(), 2);
        assert_eq!((st(&d[0], "name"), d[0]["size"].as_u64(), d[0]["cap"].as_u64(), st(&d[0], "disk")), ("/", Some(950), Some(32), "sda"));
        assert_eq!((st(&d[1], "name"), d[1]["cap"].as_u64()), ("/srv/my files", Some(98)));
    }
    #[test]
    fn snapshots_and_smart() {
        let s = parse_snapshots("data/a@x\t10\t5\ndata/a@y\t20\t6\nbad\n");
        assert_eq!(s["data/a"], json!({ "count": 2, "newest": 20, "newest_name": "y", "oldest": 10, "used": 11 }));
        let d = parse_smart(&json!({ "smart_status": { "passed": true }, "temperature": { "current": 26 }, "power_on_time": { "hours": 9 },
            "ata_smart_attributes": { "table": [{ "id": 5, "raw": { "value": 0 } }, { "id": 197, "raw": { "value": 3 } }] }, "ata_smart_data": { "self_test": { "status": { "remaining_percent": 40 } } },
            "ata_smart_self_test_log": { "standard": { "table": [{ "type": { "string": "Short offline" }, "status": { "string": "Completed without error", "passed": true }, "lifetime_hours": 8 }] } } }));
        assert_eq!(d["counters"][1], json!({ "name": "Pending sectors", "value": 3 }));
        assert_eq!(d["tests"][0]["ok"], true);
        assert_eq!(d["test_left"], 40);
    }
    #[test]
    fn a_counter_that_rises_is_reported_for_a_week() {
        let d = |v: u64| vec![json!({ "name": "sda", "serial": "S", "counters": [{ "name": "Cable errors", "value": v }, { "name": "Wear, %", "value": v }] })];
        let (mut s, day) = (Map::new(), 86400);
        assert!(worse(&d(2776), &mut s, 0).is_empty(), "an old number alone is no fault");
        assert!(worse(&d(2776), &mut s, day).is_empty());
        assert_eq!(worse(&d(2780), &mut s, 2 * day), [("sda".to_string(), "Cable errors".to_string(), 2776, 2780)]);
        assert_eq!(worse(&d(2780), &mut s, 5 * day).len(), 1);
        assert!(worse(&d(2780), &mut s, 10 * day).is_empty());
    }
    #[test]
    fn watchdog_lines() {
        let w = parse_watchdog("2026-12-25 15:50 OK   containers: All 64 running (not pushed)\n2026-12-25 15:50 FAIL doctor: x\nnoise\n");
        assert_eq!(w["containers"], json!({ "time": "2026-12-25 15:50 UTC", "ok": true, "text": "All 64 running" }));
        assert_eq!(w["doctor"]["ok"], false);
    }
}
