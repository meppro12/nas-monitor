//! Paths, commands with a time limit, text helpers, log.
use chrono::{Local, TimeZone};
use fancy_regex::Regex;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Every absolute path goes through here: a test sets NAS_AGENT_ROOT to a folder that looks like the server.
pub fn p(path: &str) -> PathBuf {
    static ROOT: OnceLock<String> = OnceLock::new();
    let r = ROOT.get_or_init(|| std::env::var("NAS_AGENT_ROOT").unwrap_or_default());
    PathBuf::from(format!("{r}{path}"))
}
/// The folder of the agent: token, port, history, logs.
pub fn here(name: &str) -> PathBuf {
    static HERE: OnceLock<PathBuf> = OnceLock::new();
    HERE.get_or_init(|| std::env::var("NAS_AGENT_HOME").map(PathBuf::from).unwrap_or_else(|_| std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from(".")))).join(name)
}

pub fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}
pub fn stamp(fmt: &str) -> String {
    Local::now().format(fmt).to_string()
}
pub fn local_ts(text: &str, fmt: &str) -> Option<i64> {
    let n = chrono::NaiveDateTime::parse_from_str(text, fmt).ok()?;
    Local.from_local_datetime(&n).earliest().map(|d| d.timestamp())
}

pub fn log(msg: &str) {
    static L: Mutex<()> = Mutex::new(());
    let _g = L.lock();
    let f = here("agent.log");
    if f.metadata().map(|m| m.len() > 2_000_000).unwrap_or(false) {
        let _ = std::fs::rename(&f, here("agent.log.1"));
    }
    if let Ok(mut h) = std::fs::OpenOptions::new().create(true).append(true).open(&f) {
        let _ = writeln!(h, "{} {}", stamp("%Y-%m-%d %H:%M:%S"), msg.replace('\n', " "));
    }
}

pub struct Out {
    pub code: i32,
    pub out: String,
    pub err: String,
}
impl Out {
    pub fn ok(&self) -> bool {
        self.code == 0
    }
    /// What the command said: the error first, else its output, cut.
    pub fn said(&self, n: usize) -> String {
        let t = if self.err.trim().is_empty() { self.out.trim() } else { self.err.trim() };
        cut(t, n)
    }
}

/// Run a command (a list, never a shell). 127: not found, 124: too slow and stopped.
pub fn run<S: AsRef<str>>(cmd: &[S], timeout_s: u64) -> Out {
    let prog = cmd[0].as_ref();
    let child = Command::new(prog).args(cmd[1..].iter().map(|s| s.as_ref())).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let mut c = match child {
        Ok(c) => c,
        Err(e) => return Out { code: 127, out: String::new(), err: format!("{prog}: {e}") },
    };
    fn reader<R: Read + Send + 'static>(r: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(mut r) = r {
                let _ = r.read_to_end(&mut b);
            }
            b
        })
    }
    let (o, e) = (reader(c.stdout.take()), reader(c.stderr.take()));
    let end = Instant::now() + Duration::from_secs(timeout_s);
    let mut nap = 4;
    let code = loop {
        match c.try_wait() {
            Ok(Some(s)) => break s.code().unwrap_or(1),
            Ok(None) if Instant::now() > end => {
                let _ = c.kill();
                let _ = c.wait();
                return Out { code: 124, out: String::new(), err: format!("{prog} timed out after {timeout_s} s") };
            }
            Ok(None) => {
                std::thread::sleep(Duration::from_millis(nap));
                nap = (nap * 2).min(100);
            }
            Err(e) => return Out { code: 1, out: String::new(), err: e.to_string() },
        }
    };
    let text = |h: std::thread::JoinHandle<Vec<u8>>| String::from_utf8_lossy(&h.join().unwrap_or_default()).into_owned();
    Out { code, out: text(o), err: text(e) }
}

/// TrueNAS answers through its own command. On another Linux server there is none, and its parts stay empty.
pub fn truenas() -> bool {
    static T: OnceLock<bool> = OnceLock::new();
    *T.get_or_init(|| has("midclt"))
}
pub fn has(prog: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|v| std::env::split_paths(&v).any(|d| d.join(prog).is_file()))
}
pub fn midclt(method: &str, args: &[Value], timeout_s: u64) -> Result<Value, String> {
    if !truenas() {
        return if [".query", ".list", ".get_jobs"].iter().any(|x| method.ends_with(x)) { Ok(json!([])) } else { Err("this server does not run TrueNAS".into()) };
    }
    let mut cmd = vec!["midclt".to_string(), "call".into(), method.into()];
    cmd.extend(args.iter().map(|a| a.as_str().map(str::to_string).unwrap_or_else(|| a.to_string())));
    let r = run(&cmd, timeout_s);
    if !r.ok() {
        let t = r.said(200);
        return Err(if t.is_empty() { format!("midclt {method} failed") } else { t });
    }
    if r.out.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(r.out.trim()).map_err(|e| e.to_string())
}

pub fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
/// The last n characters.
pub fn tail(s: &str, n: usize) -> String {
    let c = s.chars().count();
    s.chars().skip(c.saturating_sub(n)).collect()
}
/// One line, no control characters, cut: request text never forges log lines.
pub fn clean(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in s.chars() {
        if (c as u32) < 32 || c as u32 == 127 || c == '|' {
            if !gap { out.push(' '); }
            gap = true;
        } else {
            out.push(c);
            gap = false;
        }
    }
    cut(&out, n)
}
pub fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.as_bytes()[0].is_ascii_alphanumeric() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}
pub fn valid_dataset(s: &str) -> bool {
    !s.is_empty() && s.len() < 256 && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.split('/').all(|x| !x.is_empty() && x != ".." && x.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.:- ".contains(&b)))
}
pub fn rx(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("pattern"))
}
#[macro_export]
macro_rules! re {
    ($pat:expr) => {{
        static R: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
        $crate::util::rx(&R, $pat)
    }};
}
pub fn hit(r: &Regex, s: &str) -> bool {
    r.is_match(s).unwrap_or(false)
}
pub fn cap(r: &Regex, s: &str, i: usize) -> Option<String> {
    r.captures(s).ok().flatten().and_then(|c| c.get(i).map(|m| m.as_str().to_string()))
}

/// Hide keys, tokens and passwords in text sent to the app.
pub fn mask(text: &str) -> String {
    let r = crate::re!(concat!(
        r"((?<![A-Za-z0-9])sk-[A-Za-z0-9_-]{16,}|(?<![A-Za-z0-9])nvapi-[A-Za-z0-9_-]{20,}|(?<![A-Za-z0-9])gsk_[A-Za-z0-9]{20,}|",
        r"(?<![A-Za-z0-9])gh[pousr]_[A-Za-z0-9]{20,}|(?<![A-Za-z0-9])AIza[0-9A-Za-z_-]{30,}|",
        r"\b[0-9]{8,10}:[A-Za-z0-9_-]{30,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|",
        r"Bearer\s+[A-Za-z0-9._~+/=-]{8,}|Basic\s+[A-Za-z0-9+/=]{8,}|(?<=://)[^/\s:@]+:[^/\s@]+(?=@)|",
        r#"(?i:(?:(?<![A-Za-z0-9])[A-Za-z0-9_.-]*(?:key|pass|passwd|password|pwd|secret|token|credential)|password|passwd|pwd|token|secret|api[_-]?key|authorization)["']?\s*[:=]\s*["']?)(?:(?:Basic|Bearer)\s+)?[^\s"',;]+)"#
    ));
    // line by line: one very long line cannot slow the rest, and a line the pattern gives up on is hidden, not shown
    text.split('\n').map(|l| r.try_replacen(l, 0, "[hidden]").map(|c| c.into_owned()).unwrap_or_else(|_| "[hidden]".into())).collect::<Vec<_>>().join("\n")
}

pub fn parse_size(s: &str) -> u64 {
    let s = s.trim();
    let i = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let n: f64 = s[..i].parse().unwrap_or(0.0);
    let m = match s[i..].split_whitespace().next().unwrap_or("B").to_ascii_lowercase().as_str() {
        "kb" => 1e3, "mb" => 1e6, "gb" => 1e9, "tb" => 1e12,
        "kib" => 1024.0, "mib" => 1048576.0, "gib" => 1073741824.0, "tib" => 1099511627776.0,
        _ => 1.0,
    };
    (n * m) as u64
}
pub fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

pub fn read_json(f: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok()
}
/// Written next to the file first, then swapped, so a power cut never leaves half a file.
pub fn write_json(f: &Path, v: &Value) {
    let tmp = f.with_extension("tmp");
    let done = std::fs::write(&tmp, v.to_string()).and_then(|_| std::fs::rename(&tmp, f));
    if let Err(e) = done {
        log(&format!("{} not saved: {e}", f.display()));
    }
}
pub fn append(f: &Path, line: &str) {
    if let Ok(mut h) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
        let _ = h.write_all(line.as_bytes());
    }
}
pub fn text(f: &Path) -> String {
    std::fs::read(f).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}
pub fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[])
}
pub fn st<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
pub fn oops(e: impl std::fmt::Display) -> Value {
    json!({ "error": cut(&e.to_string(), 300) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn secrets_are_hidden() {
        for t in ["OPENAI_API_KEY=abcdef123456", "password: hunter2", "http://user:pw@host/x", "Bearer abcdefgh12345", "x sk-abcdefghijklmnop1234", "\"token\": \"abc\""] {
            let m = mask(t);
            assert!(m.contains("[hidden]"), "{t} -> {m}");
            assert!(!m.contains("hunter2") && !m.contains("abcdef123456") && !m.contains("user:pw"), "{m}");
        }
        assert_eq!(mask("container started on port 8096"), "container started on port 8096");
    }
    #[test]
    fn sizes_and_names() {
        assert_eq!(parse_size("1.5GiB"), 1610612736);
        assert_eq!(parse_size("24.2GB (37%)"), 24_200_000_000);
        assert_eq!(parse_size("191B"), 191);
        assert_eq!(parse_size("2.4kB"), 2400);
        assert!(valid_name("ix-jellyfin-jellyfin-1") && !valid_name("-rf") && !valid_name("a b") && !valid_name("a;b") && !valid_name(""));
        assert!(valid_dataset("tank/my_files") && !valid_dataset("data/../x") && !valid_dataset("a@b") && !valid_dataset("/data"));
    }
    #[test]
    fn a_line_cannot_be_forged() {
        assert_eq!(clean("a\n- 2026 | x", 80), "a - 2026   x");
        assert_eq!(tail("abcdef", 3), "def");
    }
    #[test]
    fn a_slow_command_is_stopped() {
        assert_eq!(run(&["sleep", "5"], 1).code, 124);
        assert_eq!(run(&["no-such-program-here"], 1).code, 127);
        assert_eq!(run(&["echo", "x"], 5).out.trim(), "x");
    }
}
