//! NAS Agent 3: the small service on the server behind NAS Monitor. One program, no Python, no shell.
//! Every request except /api/ping needs "Authorization: Bearer <token>" (file "token" next to the agent).
mod actions;
mod cache;
mod cleanup;
mod conf;
mod guard;
mod init;
mod issues;
mod sample;
mod server;
mod updates;
mod util;
mod watch;

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;
use util::*;

const SCHEDULE: [(&str, f64, cache::Fetch); 11] = [
    ("containers", 60.0, server::containers), ("cstats", 120.0, server::container_stats), ("system", 300.0, server::system), ("alerts", 120.0, server::alerts), ("storage", 120.0, server::storage),
    ("jobs", 600.0, server::jobs), ("issues", 15.0, issues::list), ("cronlist", 600.0, actions::cron_jobs), ("apps", 120.0, server::apps),
    ("backup", 1800.0, guard::backup), ("truenas_jobs", 60.0, guard::truenas_jobs),
];
static LAST: AtomicU64 = AtomicU64::new(0);
static OPEN: AtomicUsize = AtomicUsize::new(0);
static STREAMS: AtomicUsize = AtomicUsize::new(0);

fn touch() {
    LAST.store(now() as u64, Ordering::Relaxed);
}
fn cached(key: &str) -> Value {
    let Some((_, ttl, f)) = SCHEDULE.iter().find(|x| x.0 == key) else { return Value::Null };
    (*cache::get(key, *ttl, *f)).clone()
}
/// An app asked in the last 10 minutes.
pub fn awake() -> bool {
    now() as u64 - LAST.load(Ordering::Relaxed) < 600
}
/// Read what is old now, for the status note.
pub fn fresh() {
    for (k, t, f) in SCHEDULE { if !["cstats", "jobs"].contains(&k) { cache::get(k, t.max(300.0), f); } }
    for k in ["containers", "alerts", "storage", "issues"] { if let Some(x) = SCHEDULE.iter().find(|x| x.0 == k) { if cache::time_of(k).is_none_or(|t| now() - t > 300.0) { cache::drop_key(k); cache::get(k, 60.0, x.2); } } }
}
/// Values stay fresh while an app asked in the last 10 minutes, then the agent rests.
fn refresher() {
    loop {
        if awake() { for (k, t, f) in SCHEDULE { cache::refresh(k, t, f); } }
        cache::refresh("updates", 21600.0, updates::check);
        std::thread::sleep(Duration::from_secs(2));
    }
}
/// Docker says when a container starts or stops, so the list is read at once and not only every minute.
fn events() {
    loop {
        let c = std::process::Command::new("docker").args(["events", "--filter", "type=container", "--format", "{{.Action}}\t{{.Actor.Attributes.name}}\t{{.Actor.Attributes.exitCode}}"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn();
        if let Ok(mut c) = c {
            let mut last = 0.0;
            for l in c.stdout.take().map(BufReader::new).into_iter().flat_map(|r| r.lines()).map_while(Result::ok) {
                guard::note_event(&l, now() as i64);
                let a = l.split([':', '\t']).next().unwrap_or("").trim().to_string();
                if ["start", "die", "stop", "kill", "restart", "create", "destroy", "pause", "unpause", "oom"].contains(&a.as_str()) && now() - last > 3.0 {
                    last = now();
                    cache::refresh("containers", 0.0, server::containers);
                }
            }
            let _ = c.kill();
            let _ = c.wait();
        }
        std::thread::sleep(Duration::from_secs(10));
    }
}
fn all(hours: f64) -> Value {
    let mut sys = cached("system");
    // the clock of the kernel is free, asking TrueNAS costs half a second of CPU
    if let Some(u) = text(&p("/proc/uptime")).split_whitespace().next().and_then(|x| x.parse::<f64>().ok()) { if sys.is_object() { sys["uptime_s"] = json!(u as i64); } }
    json!({ "agent": VERSION, "time": now() as i64, "system": sys, "alerts": cached("alerts"), "resources": sample::get(hours), "storage": cached("storage"), "containers": cached("containers"),
        "jobs": cached("jobs"), "activity": server::activity(), "uptime": sample::uptime(), "tasks": actions::tasks(), "ages": cache::ages(), "doctor": issues::doctor(), "settings": guard::settings(),
        "truenas_work": cache::good("truenas_jobs").as_array().into_iter().flatten().filter(|j| st(j, "state") == "RUNNING" && st(j, "method").starts_with("app.")).map(|j| json!({ "text": guard::job_words(j), "percent": j["percent"], "step": j["step"] })).collect::<Vec<_>>() })
}

// ---------------------------------------------------------------- HTTP
pub struct Req { method: String, path: String, q: HashMap<String, String>, auth: String, body: Vec<u8> }
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut o, mut i) = (Vec::new(), 0);
    while i < b.len() {
        if b[i] == b'%' { if let Some(x) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(x); i += 3; continue; } }
        o.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}
fn parse<R: BufRead>(r: &mut R) -> Result<Req, u16> {
    let mut head = r.take(16384);
    let mut line = String::new();
    head.read_line(&mut line).map_err(|_| 400u16)?;
    let mut f = line.split_whitespace();
    let (method, url) = (f.next().ok_or(400u16)?.to_string(), f.next().ok_or(400u16)?.to_string());
    let (mut auth, mut len) = (String::new(), 0usize);
    loop {
        let mut l = String::new();
        if head.read_line(&mut l).map_err(|_| 400u16)? == 0 { return Err(400); }
        if l.trim().is_empty() { break; }
        if let Some((k, v)) = l.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "authorization" => auth = v.trim().into(),
                "content-length" => len = v.trim().parse().map_err(|_| 400u16)?,
                "transfer-encoding" => return Err(400),
                _ => {}
            }
        }
    }
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let q = query.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), unescape(v))).collect();
    if len > 100_000 { return Err(413); }
    let path = path.to_string();
    let mut body = Vec::new();
    // the body is read only when the token is right, see serve()
    if len > 0 && authorized(&auth) { body.resize(len, 0); r.read_exact(&mut body).map_err(|_| 400u16)?; }
    Ok(Req { method, path, q, auth, body })
}
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |x, (p, q)| x | (p ^ q)) == 0
}
fn authorized(auth: &str) -> bool {
    let t = text(&here("token"));
    !t.trim().is_empty() && same(auth.as_bytes(), format!("Bearer {}", t.trim()).as_bytes())
}
fn send(s: &mut TcpStream, code: u16, v: &Value) {
    let b = v.to_string();
    let word = match code { 200 => "OK", 400 => "Bad Request", 401 => "Unauthorized", 404 => "Not Found", 409 => "Conflict", 413 => "Too Large", 422 => "Unprocessable", 429 => "Too Many Requests", _ => "Error" };
    let _ = write!(s, "HTTP/1.1 {code} {word}\r\nServer: NASAgent/{VERSION}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", b.len());
    let _ = s.write_all(b.as_bytes());
    let _ = s.flush();
}
fn stream(s: &mut TcpStream) {
    if STREAMS.fetch_add(1, Ordering::SeqCst) >= 3 { STREAMS.fetch_sub(1, Ordering::SeqCst); return send(s, 429, &json!({ "ok": false, "error": "too many live streams open" })); }
    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nretry: 5000\n\n");
    let (end, mut prev) = (now() + 1800.0, HashMap::new());
    while now() < end {
        touch();
        let per = sample::per_container(&mut prev);
        let rows = cache::good("containers");
        let iss = cache::good("issues");
        let n = |l: &str| iss.as_array().into_iter().flatten().filter(|i| st(i, "level") == l).count();
        let body = json!({ "t": now() as i64, "agent": VERSION, "live": sample::live(),
            "containers": rows.as_array().into_iter().flatten().map(|c| { let x = per.get(st(c, "name")); json!({ "name": c["name"], "state": c["state"], "health": c["health"], "cpu": x.map(|x| &x["cpu"]), "mem": x.map(|x| &x["mem"]) }) }).collect::<Vec<_>>(),
            "issues": { "count": iss.as_array().map_or(0, |a| a.len()), "fail": n("fail"), "warn": n("warn") }, "tasks": actions::tasks(), "ages": cache::ages() });
        if s.write_all(format!("data: {body}\n\n").as_bytes()).and_then(|_| s.flush()).is_err() { break; }
        std::thread::sleep(Duration::from_secs(5));
    }
    STREAMS.fetch_sub(1, Ordering::SeqCst);
}
fn slow(key: &str, ttl: f64, f: cache::Fetch) -> Value {
    cache::refresh(key, ttl, f);
    cache::peek(key).map(|v| (*v).clone()).unwrap_or(json!({ "pending": true, "text": "reading, ask again in a minute" }))
}
fn answer(r: &Req) -> (u16, Value) {
    let g = |k: &str| r.q.get(k).map(String::as_str).unwrap_or("");
    let hours = g("hours").parse::<f64>().ok().filter(|h| h.is_finite()).unwrap_or(1.0).clamp(0.25, 24.0);
    let post = || serde_json::from_slice::<Value>(&r.body).ok().filter(Value::is_object);
    let v = match (r.method.as_str(), r.path.as_str()) {
        ("GET", "/api/all") => all(hours),
        ("GET", "/api/live") => sample::get(hours),
        ("GET", "/api/system") => json!({ "system": cached("system"), "alerts": cached("alerts") }),
        ("GET", "/api/storage") => cached("storage"),
        ("GET", "/api/containers") => cached("containers"),
        ("GET", "/api/jobs") => cached("jobs"),
        ("GET", "/api/activity") => server::activity(),
        ("GET", "/api/issues") => json!({ "issues": cached("issues"), "jobs": cache::peek("cronlist").map(|v| (*v).clone()).filter(Value::is_array).unwrap_or(json!([])) }),
        ("GET", "/api/apps") => cached("apps"),
        ("GET", "/api/history") if !g("range").is_empty() => sample::range(g("range")),
        ("GET", "/api/history") => server::history(),
        ("GET", "/api/uptime") => sample::uptime(),
        ("GET", "/api/performance") => (*cache::get("performance", 3.0, watch::performance)).clone(),
        ("GET", "/api/internet") => watch::internet(),
        ("GET", "/api/clients") => (*cache::get("clients", 20.0, watch::clients)).clone(),
        ("GET", "/api/snapshots") => watch::snapshots(g("name")),
        ("GET", "/api/backup") => slow("backup", if g("again") == "1" { 20.0 } else { 1800.0 }, guard::backup),
        ("GET", "/api/moment") => match g("t").parse::<i64>() { Ok(t) => guard::moment(t, g("minutes").parse().unwrap_or(10)), Err(_) => return (400, json!({ "ok": false, "error": "no time given" })) },
        ("GET", "/api/tasks") => actions::tasks(),
        ("GET", "/api/updates") => updates::view(),
        ("GET", "/api/logtail") => server::logtail(g("name"), g("lines").parse().unwrap_or(80)),
        ("GET", "/api/remove") => actions::remove_preview(g("name")),
        ("GET", "/api/cleanup") => slow("cleanup", if g("again") == "1" { 30.0 } else { 3600.0 }, cleanup::scan),
        ("GET", "/api/lostspace") => slow("lostspace", 3600.0, cleanup::lost_space),
        ("POST", "/api/cleanup/preview") => {
            let Some(b) = post() else { return (400, json!({ "ok": false, "error": "bad request" })) };
            let ids: Vec<String> = arr(&b, "items").iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
            cleanup::preview(&ids, &cache::good("cleanup"))
        }
        ("POST", "/api/action") => {
            let Some(b) = post() else { return (400, json!({ "ok": false, "error": "bad request" })) };
            return actions::handle(&b);
        }
        _ => return (404, json!({ "ok": false, "error": "unknown path" })),
    };
    (200, v)
}
fn serve(mut s: TcpStream) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(20)));
    let Ok(c) = s.try_clone() else { return };
    let r = match parse(&mut BufReader::new(c)) { Ok(r) => r, Err(code) => return send(&mut s, code, &json!({ "ok": false, "error": "bad request" })) };
    if r.method == "GET" && r.path == "/api/ping" { return send(&mut s, 200, &json!({ "ok": true, "name": "nas-agent", "version": VERSION })); }
    if !authorized(&r.auth) { return send(&mut s, 401, &json!({ "ok": false, "error": "token missing or wrong" })); }
    touch();
    if r.method == "GET" && r.path == "/api/stream" { return stream(&mut s); }
    let (code, v) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| answer(&r))).unwrap_or((500, json!({ "ok": false, "error": "error in the agent" })));
    send(&mut s, code, &v);
}
extern "C" fn quit(_: i32) {
    STOP.store(true, Ordering::SeqCst);
}
static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--version") { return println!("{VERSION}"); }
    match args.get(1).map(String::as_str) {
        None => {}
        Some("--init") => std::process::exit(init::run()),
        Some(_) => { eprintln!("NAS Agent {VERSION}\n  nas-agent            start the agent\n  nas-agent --init     make the access code and the settings file, once\n  nas-agent --version"); std::process::exit(2) }
    }
    if text(&here("token")).trim().len() < 16 { eprintln!("No access code of 16 characters or more in {}. Run: nas-agent --init", here("token").display()); std::process::exit(2); }
    if let Some(e) = conf::fault() { log(&e); eprintln!("{e}"); std::process::exit(2); }
    let port: u16 = std::env::var("NAS_AGENT_PORT").ok().or_else(|| Some(text(&here("port")))).and_then(|x| x.trim().parse().ok()).unwrap_or(30580);
    // SAFETY: plain libc calls with constant arguments; the handler only sets a flag
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
        libc::syscall(libc::SYS_ioprio_set, 1, 0, 3 << 13);
        libc::signal(libc::SIGTERM, quit as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, quit as *const () as libc::sighandler_t);
    }
    let l = match TcpListener::bind((if conf::word("listen").is_empty() { "0.0.0.0".to_string() } else { conf::word("listen") }.as_str(), port)) { Ok(l) => l, Err(e) => { log(&format!("port {port}: {e}")); eprintln!("port {port}: {e}"); std::process::exit(1) } };
    touch();
    sample::start();
    guard::start();
    std::thread::spawn(refresher);
    std::thread::spawn(events);
    std::thread::spawn(actions::weekly_loop);
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_millis(300));
        if STOP.load(Ordering::SeqCst) { sample::save(); log("stopped"); std::process::exit(0); }
    });
    log(&format!("NAS Agent {VERSION} listening on {port}"));
    for s in l.incoming().flatten() {
        // more than 32 at once is not one person with one app
        if OPEN.load(Ordering::SeqCst) >= 32 { continue; }
        OPEN.fetch_add(1, Ordering::SeqCst);
        std::thread::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(s)));
            OPEN.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requests_are_parsed_and_limits_hold() {
        let p = |t: &str| parse(&mut BufReader::new(t.as_bytes()));
        let r = p("GET /api/logtail?name=a%20b&x=1 HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer z\r\n\r\n").ok().unwrap();
        assert_eq!((r.path.as_str(), r.q["name"].as_str(), r.auth.as_str()), ("/api/logtail", "a b", "Bearer z"));
        assert_eq!(p("POST /api/action HTTP/1.1\r\nContent-Length: 999999\r\n\r\n").err(), Some(413));
        assert_eq!(p("POST /x HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n").err(), Some(400));
        assert_eq!(p("").err(), Some(400));
        assert_eq!(p(&format!("GET / HTTP/1.1\r\nA: {}\r\n\r\n", "x".repeat(20000))).err(), Some(400));
        assert!(same(b"ab", b"ab") && !same(b"ab", b"ac") && !same(b"a", b"ab"));
    }
}
