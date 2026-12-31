//! Internet watch (one reading a minute, 7 days), what uses the machine right now, who is connected, snapshots of one dataset. Read only.
use crate::util::*;
use crate::{cache, re, sample};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::Mutex;
use std::time::{Duration, Instant};

type R = Result<Value, String>;
const KEEP: usize = 10080; // 7 days, one a minute
/// time, then milliseconds to the router, for a name lookup and to the internet; none: no answer
type Row = (i64, Option<f64>, Option<f64>, Option<f64>);
static NET: Mutex<VecDeque<Row>> = Mutex::new(VecDeque::new());
fn rows<T>(f: impl FnOnce(&mut VecDeque<Row>) -> T) -> T {
    f(&mut NET.lock().unwrap_or_else(|e| e.into_inner()))
}

// ---------------------------------------------------------------- internet
/// Default gateway out of /proc/net/route (hex, lowest byte first).
pub fn gateway(t: &str) -> Option<Ipv4Addr> {
    t.lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        (f.len() > 7 && f[1] == "00000000" && f[7] == "00000000").then(|| u32::from_str_radix(f[2], 16).ok()).flatten()
    }).find(|x| *x != 0).map(|x| Ipv4Addr::from(x.to_le_bytes()))
}
pub fn servers(t: &str) -> Vec<IpAddr> {
    t.lines().filter_map(|l| l.trim().strip_prefix("nameserver")?.split_whitespace().next()?.parse().ok()).collect()
}
pub fn question(id: u16, name: &str) -> Vec<u8> {
    let mut q = vec![(id >> 8) as u8, id as u8, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for part in name.split('.') { q.push(part.len() as u8); q.extend(part.as_bytes()); }
    q.extend([0, 0, 1, 0, 1]);
    q
}
/// A real answer: the same number, no error code, at least one record.
pub fn answered(id: u16, a: &[u8]) -> bool {
    a.len() > 12 && a[0] == (id >> 8) as u8 && a[1] == id as u8 && a[2] & 0x80 != 0 && a[3] & 0x0f == 0 && (a[6], a[7]) != (0, 0)
}
/// One lookup, asked straight to the name servers of the machine, in their order.
fn look_up(name: &str) -> Option<f64> {
    let t = Instant::now();
    for ip in servers(&text(&p("/etc/resolv.conf"))).into_iter().take(3) {
        let Ok(s) = UdpSocket::bind(if ip.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }) else { continue };
        let id = (now() * 1000.0) as u64 as u16;
        if s.set_read_timeout(Some(Duration::from_secs(3))).is_err() || s.connect((ip, 53)).is_err() || s.send(&question(id, name)).is_err() { continue; }
        let mut b = [0u8; 1500];
        if s.recv(&mut b).is_ok_and(|n| answered(id, &b[..n])) { return Some(round1(t.elapsed().as_secs_f64() * 1000.0)); }
    }
    None
}
fn router() -> Option<f64> {
    let ip = gateway(&text(&p("/proc/net/route")))?.to_string();
    let r = run(&["ping", "-n", "-c", "1", "-W", "2", &ip], 5);
    if !r.ok() { return None; }
    Some(cap(re!(r"time=([\d.]+)"), &r.out, 1).and_then(|x| x.parse().ok()).unwrap_or(0.0))
}
fn internet_ms() -> Option<f64> {
    [[1, 1, 1, 1], [9, 9, 9, 9]].iter().find_map(|a| {
        let t = Instant::now();
        TcpStream::connect_timeout(&SocketAddr::from((*a, 443)), Duration::from_secs(3)).ok().map(|_| round1(t.elapsed().as_secs_f64() * 1000.0))
    })
}
pub fn sample_net() {
    let t = now() as i64;
    let names = look_up("github.com").or_else(|| look_up("registry-1.docker.io"));
    let row = (t, router(), names, internet_ms());
    rows(|r| { r.push_back(row); while r.len() > KEEP { r.pop_front(); } });
}
/// What went wrong in a reading: 3 router, 2 internet, 1 only names, 0 nothing. A router that never answers a ping is no fault.
pub fn fault(r: &Row, pings: bool) -> u8 {
    if r.3.is_some() { return u8::from(r.2.is_none()); }
    if pings && r.1.is_none() { 3 } else { 2 }
}
/// Two bad readings in a row or more make an outage.
pub fn outages(r: &[Row]) -> Vec<Value> {
    let pings = r.iter().any(|x| x.1.is_some());
    let (mut out, mut i) = (Vec::new(), 0);
    while i < r.len() {
        if fault(&r[i], pings) == 0 { i += 1; continue; }
        let (from, mut worst, mut j) = (i, 0, i);
        while j < r.len() && fault(&r[j], pings) > 0 && (j == from || r[j].0 - r[j - 1].0 < 400) { worst = worst.max(fault(&r[j], pings)); j += 1; }
        if j - from >= 2 {
            let open = j == r.len();
            let end = if open || r[j].0 - r[j - 1].0 >= 400 { r[j - 1].0 + 60 } else { r[j].0 };
            out.push(json!({ "from": r[from].0, "seconds": end - r[from].0, "kind": (["", "names", "internet", "router"][worst as usize]), "open": open }));
        }
        i = j;
    }
    out.reverse();
    out
}
/// Names or internet gone for 10 readings in a row: "names", "internet" or nothing.
pub fn down() -> Option<&'static str> {
    rows(|r| {
        if r.len() < 10 { return None; }
        let last: Vec<&Row> = r.iter().rev().take(10).collect();
        if last.iter().all(|x| x.3.is_none()) { Some("internet") } else if last.iter().all(|x| x.2.is_none()) { Some("names") } else { None }
    })
}
pub fn internet() -> Value {
    let all: Vec<Row> = rows(|r| r.iter().cloned().collect());
    let t = now() as i64;
    let part = |hours: i64| {
        let v: Vec<&Row> = all.iter().filter(|x| x.0 > t - hours * 3600).collect();
        let pct = |f: &dyn Fn(&Row) -> bool| if v.is_empty() { Value::Null } else { json!((10000.0 * v.iter().filter(|x| f(x)).count() as f64 / v.len() as f64).floor() / 100.0) };
        json!({ "readings": v.len(), "names": pct(&|x| x.2.is_some()), "internet": pct(&|x| x.3.is_some()), "router": pct(&|x| x.1.is_some()) })
    };
    let day: Vec<&Row> = all.iter().filter(|x| x.0 > t - 86400).collect();
    let step = (day.len() / 288).max(1);
    let mean = |c: &[&Row], f: &dyn Fn(&Row) -> Option<f64>| { let v: Vec<f64> = c.iter().filter_map(|x| f(x)).collect(); if v.is_empty() { Value::Null } else { json!(round1(v.iter().sum::<f64>() / v.len() as f64)) } };
    let hist: Vec<Value> = day.chunks(step).map(|c| json!({ "t": c[c.len() - 1].0, "router": mean(c, &|x| x.1), "names": mean(c, &|x| x.2), "internet": mean(c, &|x| x.3), "bad": c.iter().filter(|x| x.2.is_none() || x.3.is_none()).count() })).collect();
    let mut o = outages(&all);
    let n = o.len();
    o.truncate(40);
    json!({ "ok": true, "now": all.last().map(|x| json!({ "t": x.0, "router": x.1, "names": x.2, "internet": x.3 })), "day": part(24), "week": part(168), "history": hist, "outages": o, "outage_count": n,
        "gateway": gateway(&text(&p("/proc/net/route"))).map(|x| x.to_string()), "name_servers": servers(&text(&p("/etc/resolv.conf"))).iter().map(|x| x.to_string()).collect::<Vec<_>>(), "since": all.first().map(|x| x.0) })
}
pub fn save() {
    let v = rows(|r| r.iter().map(|x| json!([x.0, x.1, x.2, x.3])).collect::<Vec<_>>());
    if !v.is_empty() { write_json(&here("internet.json"), &json!(v)); }
}
pub fn load() {
    let t = now() as i64;
    let old: Vec<Row> = read_json(&here("internet.json")).and_then(|v| v.as_array().cloned()).unwrap_or_default().iter()
        .filter_map(|x| Some((x[0].as_i64().filter(|a| *a <= t && *a > t - 8 * 86400)?, x[1].as_f64(), x[2].as_f64(), x[3].as_f64()))).collect();
    rows(|r| *r = old.into());
}

// ---------------------------------------------------------------- performance
/// /proc/PID/stat: name, CPU ticks, memory pages. The name may hold spaces and brackets.
pub fn stat_line(t: &str) -> Option<(String, u64, u64)> {
    let (a, b) = (t.find('(')?, t.rfind(')')?);
    let f: Vec<&str> = t.get(b + 1..)?.split_whitespace().collect();
    Some((t.get(a + 1..b)?.to_string(), f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?, f.get(21)?.parse().ok()?))
}
pub fn box_id(cgroup: &str) -> Option<String> {
    cap(re!(r"docker[-/]([0-9a-f]{64})"), cgroup, 1)
}
fn procs() -> HashMap<u32, (String, u64, u64)> {
    std::fs::read_dir(p("/proc")).into_iter().flatten().flatten().filter_map(|d| {
        let pid: u32 = d.file_name().to_str()?.parse().ok()?;
        Some((pid, stat_line(&text(&d.path().join("stat")))?))
    }).collect()
}
fn sensors() -> (Vec<Value>, Vec<Value>) {
    let (mut temps, mut fans) = (Vec::new(), Vec::new());
    for hw in std::fs::read_dir(p("/sys/class/hwmon")).into_iter().flatten().flatten() {
        let chip = text(&hw.path().join("name")).trim().to_string();
        let mut files: Vec<String> = std::fs::read_dir(hw.path()).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with("_input")).collect();
        files.sort();
        for f in files {
            let base = f.trim_end_matches("_input");
            let label = text(&hw.path().join(format!("{base}_label"))).trim().to_string();
            let Ok(v) = text(&hw.path().join(&f)).trim().parse::<f64>() else { continue };
            if base.starts_with("temp") {
                let c = v / 1000.0;
                let max = text(&hw.path().join(format!("{base}_crit"))).trim().parse::<f64>().ok().map(|x| x / 1000.0).filter(|x| *x > 40.0 && *x < 150.0);
                if c > 0.0 && c < 130.0 { temps.push(json!({ "chip": chip, "label": label, "c": round1(c), "limit": max })); }
            } else if base.starts_with("fan") && v > 0.0 { fans.push(json!({ "chip": chip, "label": if label.is_empty() { base.to_string() } else { label }, "rpm": v as u64 })); }
        }
    }
    (temps, fans)
}
pub fn performance() -> R {
    let a = procs();
    let t = Instant::now();
    std::thread::sleep(Duration::from_millis(1200));
    let b = procs();
    let dt = t.elapsed().as_secs_f64();
    // SAFETY: plain questions to libc
    let (hz, page) = unsafe { (libc::sysconf(libc::_SC_CLK_TCK).max(1) as f64, libc::sysconf(libc::_SC_PAGESIZE).max(1) as u64) };
    let names: HashMap<String, String> = cache::good("containers").as_array().into_iter().flatten().map(|c| (st(c, "id").to_string(), st(c, "name").to_string())).collect();
    let owner = |pid: u32| box_id(&text(&p(&format!("/proc/{pid}/cgroup")))).map(|id| names.get(&id).cloned().unwrap_or_else(|| cut(&id, 12))).unwrap_or_default();
    let mut sum: BTreeMap<(String, String), (f64, u64, u32)> = BTreeMap::new();
    for (pid, (name, ticks, pages)) in &b {
        let used = a.get(pid).filter(|x| x.0 == *name).map_or(0.0, |x| ticks.saturating_sub(x.1) as f64 / hz / dt * 100.0);
        if used <= 0.0 && *pages == 0 { continue; }
        let e = sum.entry((owner(*pid), name.clone())).or_default();
        e.0 += used; e.1 += pages * page; e.2 += 1;
    }
    let mut v: Vec<Value> = sum.into_iter().map(|((c, n), (cpu, mem, k))| json!({ "name": clean(&n, 60), "container": c, "cpu": round1(cpu), "mem": mem, "count": k })).collect();
    let total = b.len();
    v.sort_by(|x, y| y["mem"].as_u64().cmp(&x["mem"].as_u64()));
    let by_mem: Vec<Value> = v.iter().take(12).cloned().collect();
    v.sort_by(|x, y| y["cpu"].as_f64().partial_cmp(&x["cpu"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
    let by_cpu: Vec<Value> = v.iter().take(12).filter(|x| x["cpu"].as_f64().unwrap_or(0.0) > 0.0).cloned().collect();
    let (temps, fans) = sensors();
    let g = run(&["nvidia-smi", "--query-compute-apps=pid,used_memory,process_name", "--format=csv,noheader,nounits"], 8);
    let gpu: Vec<Value> = if g.ok() { g.out.lines().filter_map(|l| {
        let f: Vec<&str> = l.splitn(3, ',').map(str::trim).collect();
        let pid: u32 = f.first()?.parse().ok()?;
        Some(json!({ "name": clean(f.get(2)?.rsplit('/').next()?, 60), "container": owner(pid), "mem": f.get(1)?.parse::<f64>().ok().map(|m| m * 1048576.0) }))
    }).collect() } else { vec![] };
    let w = run(&["nvidia-smi", "--query-gpu=power.draw,power.limit,fan.speed", "--format=csv,noheader,nounits"], 8);
    let w: Vec<Option<f64>> = if w.ok() { w.out.lines().next().unwrap_or("").split(',').map(|x| x.trim().parse().ok()).collect() } else { vec![] };
    let one = |i: usize| w.get(i).copied().flatten();
    Ok(json!({ "ok": true, "t": now() as i64, "live": sample::live(), "by_cpu": by_cpu, "by_mem": by_mem, "processes": total, "temps": temps, "fans": fans, "gpu_apps": gpu,
        "gpu_power": { "watt": one(0), "limit": one(1), "fan": one(2) } }))
}

// ---------------------------------------------------------------- who is connected
pub fn parse_smb(j: &Value) -> Vec<Value> {
    let vals = |k: &str| -> Vec<Value> { match &j[k] { Value::Object(m) => m.values().cloned().collect(), Value::Array(a) => a.clone(), _ => vec![] } };
    let word = |v: &Value| v.as_str().map(str::to_string).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() });
    let mut by: BTreeMap<(String, String), Map<String, Value>> = BTreeMap::new();
    let mut key: HashMap<String, (String, String)> = HashMap::new();
    for s in vals("sessions") {
        let k = (st(&s, "remote_machine").to_string(), st(&s, "username").to_string());
        key.insert(word(&s["session_id"]), k.clone());
        let e = by.entry(k.clone()).or_default();
        e.insert("machine".into(), json!(clean(&k.0, 80)));
        e.insert("user".into(), json!(clean(&k.1, 80)));
        e.insert("protocol".into(), json!(st(&s, "session_dialect").replace("SMB", "SMB ").replace('_', ".")));
        e.entry("shares").or_insert_with(|| json!([]));
    }
    for t in vals("tcons") {
        let name = st(&t, "service");
        if name.is_empty() || name == "IPC$" { continue; }
        let k = key.get(&word(&t["session_id"])).cloned().or_else(|| by.keys().find(|k| k.0 == st(&t, "machine")).cloned());
        let Some(e) = k.and_then(|k| by.get_mut(&k)) else { continue };
        if let Some(a) = e.get_mut("shares").and_then(Value::as_array_mut) { if !a.iter().any(|x| x == name) { a.push(json!(name)); } }
        let at = st(&t, "connected_at");
        if !at.is_empty() && e.get("since").and_then(Value::as_str).is_none_or(|x| at < x) { e.insert("since".into(), json!(at)); }
    }
    by.into_values().map(Value::Object).collect()
}
pub fn clients() -> R {
    let r = run(&["smbstatus", "-j"], 20);
    // no file sharing on this server
    if r.code == 127 { return Ok(json!({ "clients": [], "open_files": 0 })); }
    if !r.ok() { return Err(r.said(200)); }
    let j: Value = serde_json::from_str(r.out.trim()).map_err(|_| "smbstatus gave no list".to_string())?;
    let files = j["open_files"].as_object().map_or(0, |m| m.len());
    Ok(json!({ "ok": true, "clients": parse_smb(&j), "open_files": files }))
}
pub fn snapshots(name: &str) -> Value {
    if !valid_dataset(name) { return json!({ "ok": false, "error": "invalid dataset name" }); }
    let r = run(&["zfs", "list", "-Hp", "-t", "snapshot", "-d", "1", "-S", "creation", "-o", "name,creation,used", name], 60);
    if !r.ok() { return json!({ "ok": false, "error": r.said(200) }); }
    let all: Vec<Value> = r.out.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        Some(json!({ "name": f.first()?.split_once('@').filter(|x| x.0 == name)?.1, "created": f.get(1)?.parse::<i64>().ok()?, "used": f.get(2)?.parse::<u64>().ok()? }))
    }).collect();
    json!({ "ok": true, "dataset": name, "count": all.len(), "used": all.iter().filter_map(|x| x["used"].as_u64()).sum::<u64>(), "snapshots": all.into_iter().take(300).collect::<Vec<_>>() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_and_name_servers() {
        let t = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\nbr0\t0001A8C0\t00000000\t1\t0\t0\t0\t00FFFFFF\nbr0\t00000000\t0101A8C0\t3\t0\t0\t0\t00000000\n";
        assert_eq!(gateway(t), Some(Ipv4Addr::new(192, 168, 1, 1)));
        assert_eq!(gateway("x\n"), None);
        assert_eq!(servers("# a\nnameserver 192.168.1.1\nsearch x\nnameserver bad\n").len(), 1);
    }
    #[test]
    fn a_name_answer_is_checked() {
        let q = question(0x1234, "a.bc");
        assert_eq!(&q[12..], [1, b'a', 2, b'b', b'c', 0, 0, 1, 0, 1]);
        let mut a = q.clone();
        a[2] = 0x81; a[3] = 0x80; a[7] = 1;
        assert!(answered(0x1234, &a) && !answered(0x1235, &a));
        a[3] = 0x83;
        assert!(!answered(0x1234, &a), "name not found is no answer");
        assert!(!answered(0x1234, &q));
    }
    #[test]
    fn outages_are_grouped() {
        let g = |t: i64| (t, Some(1.0), Some(5.0), Some(9.0));
        let r = vec![g(0), (60, Some(1.0), None, Some(9.0)), g(120), (180, Some(1.0), None, Some(9.0)), (240, Some(1.0), None, None), g(300), (360, None, None, None), (420, None, None, None)];
        let o = outages(&r);
        assert_eq!(o.len(), 2, "one bad reading alone is no outage");
        assert_eq!((o[1]["kind"].as_str(), o[1]["seconds"].as_i64(), o[1]["open"].as_bool()), (Some("internet"), Some(120), Some(false)));
        assert_eq!((o[0]["kind"].as_str(), o[0]["open"].as_bool()), (Some("router"), Some(true)));
        let quiet = vec![(0, None, Some(1.0), Some(1.0)), (60, None, None, None), (120, None, None, None)];
        assert_eq!(outages(&quiet)[0]["kind"], "internet", "a router that never answers a ping is not blamed");
    }
    #[test]
    fn processes_and_their_container() {
        let t = "42 (tmux: (a) b) S 1 42 42 0 -1 4194304 100 0 0 0 150 50 0 0 20 0 1 0 100 1000000 2560 18446744073709551615";
        assert_eq!(stat_line(t), Some(("tmux: (a) b".into(), 200, 2560)));
        assert_eq!(stat_line("x"), None);
        let id = "a".repeat(64);
        assert_eq!(box_id(&format!("0::/system.slice/docker-{id}.scope")), Some(id.clone()));
        assert_eq!(box_id(&format!("0::/docker/{id}")), Some(id));
        assert_eq!(box_id("0::/init.scope"), None);
    }
    #[test]
    fn smb_sessions_are_merged() {
        let j = json!({ "sessions": { "1": { "session_id": "1", "username": "mo", "remote_machine": "192.168.1.20", "session_dialect": "SMB3_11" }, "2": { "session_id": "2", "username": "mo", "remote_machine": "192.168.1.20", "session_dialect": "SMB3_11" } },
            "tcons": { "a": { "service": "Work", "session_id": "1", "machine": "192.168.1.20", "connected_at": "2026-12-25T10:00:00" }, "b": { "service": "IPC$", "session_id": "1" }, "c": { "service": "Work", "session_id": "2" } } });
        let c = parse_smb(&j);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0]["shares"], json!(["Work"]));
        assert_eq!(c[0]["protocol"], "SMB 3.11");
        assert!(parse_smb(&json!({})).is_empty());
    }
}
