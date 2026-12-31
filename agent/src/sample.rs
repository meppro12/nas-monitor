//! Live readings every 10 s, 24 hours of history at 30 s, 30 days at 5 min, pool size per 6 hours,
//! and the running state of every container each minute (uptime bars).
use crate::util::*;
use crate::{cache, re};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Mutex;
use std::time::Duration;

const SHORT_N: usize = 2880; // 24 h at 30 s
const LONG_S: f64 = 300.0;
const LONG_N: usize = 8640; // 30 days at 5 min
pub const BARS: i64 = 40;
const BAR_S: i64 = 86400 / BARS; // 36 min

#[derive(Default)]
struct Store {
    live: Value,
    short: VecDeque<Value>,
    long: VecDeque<Value>,
    pools: Vec<Value>,
    /// name -> bar number -> (good, weak, bad) checks
    up: BTreeMap<String, BTreeMap<i64, [u32; 3]>>,
}
static S: Mutex<Option<Store>> = Mutex::new(None);
fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut g = S.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Store::default))
}

pub fn read_cpu(text: &str) -> BTreeMap<String, (u64, u64)> {
    text.lines().filter(|l| l.starts_with("cpu")).filter_map(|l| {
        let mut f = l.split_whitespace();
        let name = f.next()?.to_string();
        let v: Vec<u64> = f.filter_map(|x| x.parse().ok()).collect();
        (v.len() > 3).then(|| (name, (v.iter().take(8).sum(), v[3] + v.get(4).copied().unwrap_or(0))))
    }).collect()
}
pub fn meminfo(text: &str) -> HashMap<String, u64> {
    text.lines().filter_map(|l| {
        let (k, v) = l.split_once(':')?;
        Some((k.to_string(), v.split_whitespace().next()?.parse::<u64>().ok()? * 1024))
    }).collect()
}
pub fn arc_size(text: &str) -> u64 {
    text.lines().filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        (f.len() == 3 && f[0] == "size").then(|| f[2].parse().ok()).flatten()
    }).next().unwrap_or(0)
}
pub fn read_net(text: &str) -> (u64, u64) {
    let skip = re!(r"^(lo|veth|docker|br-|vb-|virbr|tap|kube|cni|flannel|zt|tailscale)");
    let mut t = (0, 0);
    for l in text.lines().skip(2) {
        let Some((name, rest)) = l.split_once(':') else { continue };
        if hit(skip, name.trim()) { continue; }
        let f: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if f.len() > 8 { t.0 += f[0]; t.1 += f[8]; }
    }
    t
}
pub fn read_disk(text: &str) -> (u64, u64) {
    let ok = re!(r"^(sd[a-z]+|nvme\d+n\d+|vd[a-z]+)$");
    let mut t = (0, 0);
    for l in text.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() > 9 && hit(ok, f[2]) {
            t.0 += f[5].parse::<u64>().unwrap_or(0) * 512;
            t.1 += f[9].parse::<u64>().unwrap_or(0) * 512;
        }
    }
    t
}
fn temps() -> Option<f64> {
    let (mut cpu, mut other): (Option<f64>, Option<f64>) = (None, None);
    for hw in std::fs::read_dir(p("/sys/class/hwmon")).ok()?.flatten() {
        let name = text(&hw.path().join("name"));
        let name = name.trim();
        for f in std::fs::read_dir(hw.path()).ok()?.flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if !(n.starts_with("temp") && n.ends_with("_input")) { continue; }
            let Ok(c) = text(&f.path()).trim().parse::<f64>() else { continue };
            let c = c / 1000.0;
            if !(c > 0.0 && c < 130.0) { continue; }
            if ["coretemp", "k10temp", "zenpower", "cpu_thermal"].contains(&name) { cpu = Some(cpu.unwrap_or(0.0).max(c)); }
            else if name != "nvme" && name != "drivetemp" { other = Some(other.unwrap_or(0.0).max(c)); }
        }
    }
    cpu.or(other)
}
/// A short state for people and assistants that read the notes, not the app.
fn status_note() {
    let Some(f) = crate::conf::file("status_note") else { return };
    let l = live();
    let s = cache::good("storage");
    let iss = cache::good("issues");
    let boxes = cache::good("containers");
    let up = crate::updates::view();
    let gb = |v: &Value| format!("{:.1} GB", v.as_f64().unwrap_or(0.0) / 1e9);
    let list: String = iss.as_array().into_iter().flatten().map(|i| format!("- {}: {}. {}{}\n", if st(i, "level") == "fail" { "Fault" } else { "Warning" }, st(i, "title"), clean(st(i, "cause"), 200), if i["ack"] == true { " (acknowledged)" } else { "" })).collect();
    let run = boxes.as_array().into_iter().flatten().filter(|c| st(c, "state") == "running").count();
    let pools: String = arr(&s, "pools").iter().map(|q| format!("- Pool {}: {}, {} % used, {} free, last scrub errors {}\n", st(q, "name"), st(q, "health"), q["cap"], gb(&q["free"]), q["scan"]["errors"])).collect();
    let new: Vec<String> = arr(&up, "apps").iter().filter(|a| a["upgrade"] == true && a["ignored"] != true).chain(arr(&up, "containers").iter().filter(|c| st(c, "status") == "update" && c["ignored"] != true)).map(|a| st(a, "name").to_string()).collect();
    let t = format!("# NAS Status\nWritten by NAS Agent {VERSION} every 10 minutes. UTC time: {}. Older than 30 minutes: the agent or the server is down.\n\n## Open issues\n{}\n## Now\n- CPU {} %, temperature {} C, programs use {} of {}\n- Containers: {run} of {} running\n{pools}- Updates waiting: {}\n",
        chrono::Utc::now().format("%Y-%m-%d %H:%M"), if list.is_empty() { "- None\n" } else { &list }, l["cpu"], l["temp"], gb(&l["mem"]["used"]), gb(&l["mem"]["total"]), boxes.as_array().map_or(0, |a| a.len()), if new.is_empty() { "none".into() } else { new.join(", ") });
    let tmp = f.with_extension("tmp");
    if let Err(e) = std::fs::write(&tmp, t).and_then(|_| std::fs::rename(&tmp, &f)) { log(&format!("The status note is not written: {e}")); }
}
fn gpu() -> Option<Value> {
    let r = run(&["nvidia-smi", "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu", "--format=csv,noheader,nounits"], 8);
    if !r.ok() { return None; }
    let f: Vec<&str> = r.out.lines().next()?.split(',').map(str::trim).collect();
    let n = |i: usize| f.get(i)?.parse::<f64>().ok();
    Some(json!({ "name": f[0], "util": n(1)?, "mem_used": n(2)? * 1048576.0, "mem_total": n(3)? * 1048576.0, "temp": n(4)? }))
}

fn mean(rows: &[Value]) -> Option<Value> {
    let last = rows.last()?;
    let mut o = Map::new();
    o.insert("t".into(), last["t"].clone());
    for k in ["cpu", "mem", "arc", "rx", "tx", "dr", "dw", "temp", "gpu"] {
        let v: Vec<f64> = rows.iter().filter_map(|r| r[k].as_f64()).collect();
        o.insert(k.into(), if v.is_empty() { Value::Null } else { json!(round1(v.iter().sum::<f64>() / v.len() as f64)) });
    }
    Some(Value::Object(o))
}

fn sampler() {
    let read = |f: &str| text(&p(f));
    let (mut cpu0, mut net0, mut dsk0, mut t0) = (read_cpu(&read("/proc/stat")), read_net(&read("/proc/net/dev")), read_disk(&read("/proc/diskstats")), now());
    let (mut last_short, mut last_long, mut last_save) = (0.0, now(), now());
    let mut seen: Vec<(f64, f64)> = Vec::new();
    let (mut card, mut card_at): (Option<Value>, f64) = (None, 0.0);
    let mut since_long: Vec<Value> = Vec::new();
    loop {
        std::thread::sleep(Duration::from_secs(10));
        let t = now();
        let (cpu, net, dsk) = (read_cpu(&read("/proc/stat")), read_net(&read("/proc/net/dev")), read_disk(&read("/proc/diskstats")));
        let dt = (t - t0).max(1e-3);
        let part = |k: &str| match (cpu.get(k), cpu0.get(k)) {
            (Some(a), Some(b)) if a.0 > b.0 => round1((100.0 * (1.0 - a.1.saturating_sub(b.1) as f64 / (a.0 - b.0) as f64)).max(0.0)),
            _ => 0.0,
        };
        let mut cores: Vec<usize> = cpu.keys().filter_map(|k| k[3..].parse().ok()).collect();
        cores.sort_unstable();
        let m = meminfo(&read("/proc/meminfo"));
        let g = |k: &str| m.get(k).copied().unwrap_or(0);
        let arc = arc_size(&read("/proc/spl/kstat/zfs/arcstats"));
        let total = g("MemTotal");
        let used = total.saturating_sub(g("MemAvailable")).saturating_sub(arc); // programs, without the ZFS cache
        // one reading is a single moment and a local model works in bursts: util is the highest use of the last 30 s
        // nobody looks: every 30 s is enough
        if t - card_at > if crate::awake() { 5.0 } else { 25.0 } { card = gpu(); card_at = t; }
        let gpu = card.clone().map(|mut v| {
            let u = v["util"].as_f64().unwrap_or(0.0);
            seen.push((t, u));
            seen.retain(|x| t - x.0 <= 30.0);
            v["util_now"] = json!(u);
            v["util"] = json!(seen.iter().map(|x| x.1).fold(0.0, f64::max));
            v
        });
        let rate = |a: u64, b: u64| a.saturating_sub(b) as f64 / dt;
        let load: Vec<f64> = read("/proc/loadavg").split_whitespace().take(3).filter_map(|x| x.parse().ok()).collect();
        let live = json!({ "t": t as i64, "cpu": part("cpu"), "cores": cores.iter().map(|i| part(&format!("cpu{i}"))).collect::<Vec<_>>(), "load": load,
            "mem": { "total": total, "used": used, "arc": arc, "free": total.saturating_sub(used + arc), "swap_used": g("SwapTotal").saturating_sub(g("SwapFree")) },
            "net": { "rx": rate(net.0, net0.0), "tx": rate(net.1, net0.1) }, "disk": { "read": rate(dsk.0, dsk0.0), "write": rate(dsk.1, dsk0.1) },
            "temp": temps(), "gpu": gpu });
        let pct = |x: u64| if total > 0 { round1(100.0 * x as f64 / total as f64) } else { 0.0 };
        with(|s| {
            s.live = live.clone();
            if t - last_short >= 29.5 {
                let row = json!({ "t": live["t"], "cpu": live["cpu"], "mem": pct(used), "arc": pct(arc), "rx": live["net"]["rx"].as_f64().map(f64::round), "tx": live["net"]["tx"].as_f64().map(f64::round),
                    "dr": live["disk"]["read"].as_f64().map(f64::round), "dw": live["disk"]["write"].as_f64().map(f64::round), "temp": live["temp"], "gpu": live["gpu"]["util"] });
                since_long.push(row.clone());
                s.short.push_back(row);
                while s.short.len() > SHORT_N { s.short.pop_front(); }
                last_short = t;
            }
            if t - last_long >= LONG_S {
                if let Some(r) = mean(&since_long) { s.long.push_back(r); }
                while s.long.len() > LONG_N { s.long.pop_front(); }
                since_long.clear();
                last_long = t;
            }
        });
        if t - last_save > 900.0 { save(); last_save = t; }
        (cpu0, net0, dsk0, t0) = (cpu, net, dsk, t);
    }
}

// ---------------------------------------------------------------- uptime
/// 0 good, 1 weak, 2 bad, None: not counted (a job that finished, or a container that was never started).
pub fn grade(state: &str, status: &str) -> Option<usize> {
    match state {
        "running" if status.contains("(unhealthy)") => Some(1),
        "running" => Some(0),
        "restarting" | "dead" => Some(2),
        "exited" if !status.starts_with("Exited (0)") => Some(2),
        "exited" | "paused" => Some(1),
        _ => None,
    }
}
fn record_up(rows: &str, t: i64) {
    let bar = t / BAR_S;
    with(|s| {
        for l in rows.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 3 { continue; }
            let Some(mut g) = grade(f[1], f[2]) else { continue };
            let known = s.up.get(f[0]).is_some_and(|b| b.values().any(|x| x[0] > 0));
            if f[1] == "exited" && f[2].starts_with("Exited (0)") {
                if !known { continue; } // a start-up job that ended well is not a service that stopped
                g = 2;
            }
            s.up.entry(f[0].into()).or_default().entry(bar).or_default()[g] += 1;
        }
        s.up.retain(|_, b| { b.retain(|k, _| *k > bar - BARS); !b.is_empty() });
    });
}
pub fn uptime() -> Value {
    let bar = now() as i64 / BAR_S;
    with(|s| Value::Object(s.up.iter().map(|(n, b)| {
        let bars: String = (bar - BARS + 1..=bar).map(|i| match b.get(&i) { None => '-', Some(x) if x[2] > 0 => 'f', Some(x) if x[1] > 0 => 'w', _ => 'o' }).collect();
        let (good, all) = b.values().fold((0u32, 0u32), |a, x| (a.0 + x[0] + x[1], a.1 + x[0] + x[1] + x[2]));
        (n.clone(), json!({ "bars": bars, "pct": if all > 0 { (1000.0 * good as f64 / all as f64).round() / 10.0 } else { 0.0 }, "checks": all }))
    }).collect::<Map<_, _>>()))
}
fn watcher() {
    let (mut last_pool, mut last_note) = (0.0, now() - 480.0);
    loop {
        if now() - last_note > 595.0 {
            last_note = now();
            crate::fresh();
            status_note();
        }
        let r = run(&["docker", "ps", "-a", "--format", "{{.Names}}\t{{.State}}\t{{.Status}}"], 40);
        if r.ok() { record_up(&r.out, now() as i64); }
        if now() - last_pool > 21600.0 {
            let r = run(&["zpool", "list", "-Hp", "-o", "name,size,alloc"], 20);
            if r.ok() {
                last_pool = now();
                let t = last_pool as i64;
                with(|s| {
                    if s.pools.last().is_none_or(|l| t - l["t"].as_i64().unwrap_or(0) > 18000) {
                        for l in r.out.lines() {
                            let f: Vec<&str> = l.split('\t').collect();
                            if f.len() == 3 { s.pools.push(json!({ "t": t, "pool": f[0], "size": f[1].parse::<u64>().ok(), "alloc": f[2].parse::<u64>().ok() })); }
                        }
                    }
                    s.pools.retain(|x| t - x["t"].as_i64().unwrap_or(0) < 400 * 86400);
                });
            }
        }
        std::thread::sleep(Duration::from_secs(60));
    }
}

// ---------------------------------------------------------------- answers
pub fn seen_like(start: &str) -> bool {
    with(|s| s.up.iter().any(|(n, b)| n.starts_with(start) && b.values().any(|x| x[0] > 0)))
}
/// Seen running in the last hours.
pub fn seen(name: &str) -> bool {
    with(|s| s.up.get(name).is_some_and(|b| b.values().any(|x| x[0] > 0)))
}
/// The readings of the last two hours, one every 30 seconds.
pub fn recent() -> Vec<Value> {
    with(|s| s.short.iter().rev().take(240).rev().cloned().collect())
}
pub fn live() -> Value {
    with(|s| s.live.clone())
}
fn thin(rows: Vec<Value>) -> (Vec<Value>, usize) {
    let step = (rows.len() / 360).max(1);
    if step == 1 { return (rows, 1); }
    (rows.chunks(step).filter_map(mean).collect(), step)
}
pub fn get(hours: f64) -> Value {
    let from = (now() - hours * 3600.0) as i64;
    let (live, rows) = with(|s| (s.live.clone(), s.short.iter().filter(|x| x["t"].as_i64().unwrap_or(0) >= from).cloned().collect::<Vec<_>>()));
    let (h, step) = thin(rows);
    json!({ "live": live, "history": h, "history_step_s": 30 * step })
}
/// range: 1h, 24h, 7d or 30d
pub fn range(name: &str) -> Value {
    let s = match name { "24h" => 86400, "7d" => 7 * 86400, "30d" => 30 * 86400, _ => 3600 };
    let from = now() as i64 - s;
    let rows = with(|x| if s <= 86400 { &x.short } else { &x.long }.iter().filter(|r| r["t"].as_i64().unwrap_or(0) >= from).cloned().collect::<Vec<_>>());
    let since = with(|x| if s <= 86400 { &x.short } else { &x.long }.front().map(|r| r["t"].clone()));
    json!({ "range": name, "points": thin(rows).0, "since": since })
}
/// Growth of a pool and when it is full at that pace. Needs at least 3 days of readings, never a guess before.
pub fn pool_trend(pool: &str) -> Value {
    let rows: Vec<(f64, f64, f64)> = with(|s| s.pools.iter().filter(|x| x["pool"] == pool).filter_map(|x| Some((x["t"].as_f64()?, x["alloc"].as_f64()?, x["size"].as_f64()?))).collect());
    let points: Vec<Value> = rows.iter().map(|r| json!([r.0 as i64, r.1 as u64])).collect();
    let recent: Vec<_> = rows.iter().filter(|r| r.0 > now() - 30.0 * 86400.0).collect();
    let mut months = Value::Null;
    let mut per_day = Value::Null;
    if let (Some(a), Some(b)) = (recent.first(), recent.last()) {
        let days = (b.0 - a.0) / 86400.0;
        if days >= 3.0 {
            let g = (b.1 - a.1) / days;
            per_day = json!(g.round());
            if g > 0.0 { months = json!(round1((b.2 - b.1).max(0.0) / g / 30.4)); }
        }
    }
    json!({ "points": points, "per_day": per_day, "full_in_months": months })
}

pub fn save() {
    let (a, b, c, d) = with(|s| (json!(s.short), json!(s.long), json!(s.pools), json!(s.up)));
    write_json(&here("history.json"), &a);
    write_json(&here("history30.json"), &b);
    write_json(&here("pools.json"), &c);
    write_json(&here("uptime.json"), &d);
    crate::watch::save();
    crate::guard::save();
}
fn load() {
    let rows = |f: &str, age: f64| -> Vec<Value> {
        read_json(&here(f)).and_then(|v| v.as_array().cloned()).unwrap_or_default().into_iter().filter(|x| x["t"].as_f64().is_some_and(|t| t > now() - age)).collect()
    };
    let (a, b, c) = (rows("history.json", 86400.0), rows("history30.json", 30.0 * 86400.0), rows("pools.json", 400.0 * 86400.0));
    let up = read_json(&here("uptime.json"));
    with(|s| {
        s.short = a.into();
        s.long = b.into();
        s.pools = c;
        for (n, bars) in up.as_ref().and_then(Value::as_object).into_iter().flatten() {
            let m: BTreeMap<i64, [u32; 3]> = bars.as_object().into_iter().flatten().filter_map(|(k, v)| {
                let v = v.as_array()?;
                Some((k.parse().ok()?, [v.first()?.as_u64()? as u32, v.get(1)?.as_u64()? as u32, v.get(2)?.as_u64()? as u32]))
            }).collect();
            s.up.insert(n.clone(), m);
        }
    });
}
pub fn start() {
    load();
    crate::watch::load();
    fn net() { loop { crate::watch::sample_net(); std::thread::sleep(Duration::from_secs(60)); } }
    for (n, f) in [("sampler", sampler as fn()), ("watcher", watcher as fn()), ("internet watch", net as fn())] {
        std::thread::spawn(move || loop {
            if std::panic::catch_unwind(f).is_err() { log(&format!("{n} stopped by an error, started again")); }
            std::thread::sleep(Duration::from_secs(5));
        });
    }
}

// ---------------------------------------------------------------- CPU and RAM per container from cgroups
pub fn per_container(prev: &mut HashMap<String, (u64, f64)>) -> HashMap<String, Value> {
    let rows = cache::good("containers");
    let mut out = HashMap::new();
    let t = now();
    for c in rows.as_array().into_iter().flatten().filter(|c| st(c, "state") == "running") {
        let id = st(c, "id");
        let Some(dir) = [format!("/sys/fs/cgroup/system.slice/docker-{id}.scope"), format!("/sys/fs/cgroup/docker/{id}")].iter().map(|x| p(x)).find(|x| !id.is_empty() && x.is_dir()) else { continue };
        let usage = text(&dir.join("cpu.stat")).lines().find_map(|l| l.strip_prefix("usage_usec ")?.trim().parse::<u64>().ok());
        let mem = text(&dir.join("memory.current")).trim().parse::<u64>().ok();
        let cpu = usage.and_then(|u| {
            let (pu, pt) = prev.insert(id.into(), (u, t))?;
            (t > pt && u >= pu).then(|| round1(100.0 * (u - pu) as f64 / ((t - pt) * 1e6)))
        });
        out.insert(st(c, "name").to_string(), json!({ "cpu": cpu, "mem": mem }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proc_files_are_read() {
        let c = read_cpu("cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 1 1 1 1 1 1 1 1 1 1\nintr 5\n");
        assert_eq!(c["cpu"], (1000, 850));
        assert_eq!(meminfo("MemTotal:  10 kB\nX: y\n")["MemTotal"], 10240);
        assert_eq!(arc_size("name type data\nsize 4 1234\n"), 1234);
        assert_eq!(read_net("a\nb\n lo: 5 0 0 0 0 0 0 0 5 0\n eno1: 7 0 0 0 0 0 0 0 9 0\n veth1: 3 0 0 0 0 0 0 0 3 0\n"), (7, 9));
        assert_eq!(read_disk("8 0 sda 1 1 2 1 1 1 4 1\n8 1 sda1 1 1 9 1 1 1 9 1\n"), (1024, 2048));
    }
    #[test]
    fn uptime_counts_services_and_not_finished_jobs() {
        assert_eq!(grade("running", "Up 2 days (healthy)"), Some(0));
        assert_eq!(grade("running", "Up 2 days (unhealthy)"), Some(1));
        assert_eq!(grade("exited", "Exited (1) 3 hours ago"), Some(2));
        assert_eq!(grade("created", "Created"), None);
        let t = now() as i64;
        record_up("u-web\trunning\tUp 1 day\nu-job\texited\tExited (0) 3 days ago\n", t);
        record_up("u-web\texited\tExited (0) 1 second ago\nu-job\texited\tExited (0) 3 days ago\n", t);
        let u = uptime();
        assert!(u.get("u-job").is_none());
        assert_eq!(u["u-web"]["pct"], 50.0);
        assert_eq!(u["u-web"]["bars"].as_str().unwrap().len(), 40);
        assert!(u["u-web"]["bars"].as_str().unwrap().ends_with('f'));
    }
    #[test]
    fn pool_forecast_needs_three_days() {
        let t = now();
        with(|s| { s.pools.push(json!({ "t": (t - 86400.0) as i64, "pool": "pt", "size": 1000, "alloc": 100 })); s.pools.push(json!({ "t": t as i64, "pool": "pt", "size": 1000, "alloc": 200 })); });
        assert!(pool_trend("pt")["full_in_months"].is_null());
        with(|s| s.pools.insert(0, json!({ "t": (t - 10.0 * 86400.0) as i64, "pool": "pt", "size": 1000, "alloc": 100 })));
        assert_eq!(pool_trend("pt")["per_day"], 10.0);
        assert_eq!(pool_trend("pt")["full_in_months"], 2.6);
    }
}
