//! Checks on this laptop, every minute on Windows: programs that must run, folders that must answer, scheduled tasks
//! that must succeed. The person chooses them in Settings; there are none at first. Shown in the window, never notified.
//! A problem shows after two bad probes in a row (one hiccup is ignored), except at the very first probe.

// The probe runs on Windows only; on other systems the parts are still compiled and tested.
#![cfg_attr(not(windows), allow(dead_code))]

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Check {
    pub kind: String,
    pub value: String,
    pub title: String,
    /// a task: how old its last run may be, 0 is any age
    pub minutes: i64,
    /// a task: result codes from 0 up to this one are good (a copy with robocopy ends with 0 to 7)
    pub ok_to: i64,
}

/// What one check found. Programs and tasks come from PowerShell, folders from the file system.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Found {
    pub ok: bool,
    pub text: String,
    /// ISO time of the last run, UTC
    pub last: String,
    pub result: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lv {
    Ok,
    Warn,
    Fail,
}

impl Lv {
    fn as_str(self) -> &'static str {
        match self {
            Lv::Ok => "ok",
            Lv::Warn => "warn",
            Lv::Fail => "fail",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    pub key: String,
    pub title: String,
    pub level: Lv,
    pub detail: String,
}

fn ago(min: i64) -> String {
    match min {
        ..=1 => "in the last minute".into(),
        2..=119 => format!("{min} minutes ago"),
        120..=2879 => format!("{} hours ago", min / 60),
        _ => format!("{} days ago", min / 1440),
    }
}

/// One check and what was found, as a line. `now_ms` decides whether a task is late.
pub fn line(c: &Check, f: &Found, now_ms: i64) -> Line {
    let (level, detail) = match c.kind.as_str() {
        "program" if f.ok => (Lv::Ok, if f.text.is_empty() { "Running".into() } else { format!("Running, version {}", f.text) }),
        "program" => (Lv::Warn, "Not running".into()),
        "folder" if f.ok => (Lv::Ok, "Reachable".into()),
        "folder" => (Lv::Fail, format!("{} did not answer", c.value)),
        _ => match f.text.as_str() {
            "missing" | "" => (Lv::Fail, "There is no task with this name".into()),
            "Disabled" => (Lv::Fail, "The task is disabled".into()),
            "Running" => (Lv::Ok, "Running now".into()),
            _ => {
                let age = chrono::DateTime::parse_from_rfc3339(&f.last).ok().map(|t| (now_ms - t.timestamp_millis()) / 60_000);
                match (age, f.result.unwrap_or(-1)) {
                    (None, _) => (Lv::Fail, "The task never ran".into()),
                    (Some(a), _) if c.minutes > 0 && a > c.minutes => (Lv::Fail, format!("Late, it last ran {}", ago(a))),
                    (Some(a), r) if (0..=c.ok_to).contains(&r) => (Lv::Ok, format!("Ran {}", ago(a))),
                    (Some(a), r) => (Lv::Fail, format!("Failed {} (code {r})", ago(a))),
                }
            }
        },
    };
    Line { key: format!("{}:{}", c.kind, c.value), title: c.title.clone(), level, detail }
}

/// Two bad probes in a row before a line turns bad; recovery shows at once.
#[derive(Default)]
pub struct Steady {
    prev: Vec<(String, Lv)>,
    shown: Vec<(String, Lv)>,
}

impl Steady {
    pub fn feed(&mut self, now: &[Line]) -> Vec<Line> {
        let at = |v: &[(String, Lv)], k: &str| v.iter().find(|(x, _)| x == k).map(|x| x.1);
        let out: Vec<Line> = now
            .iter()
            .map(|l| {
                let before = at(&self.prev, &l.key);
                let shown = at(&self.shown, &l.key).unwrap_or(Lv::Ok);
                // a line that is new, for example a check just added, shows its state at once
                let level = if l.level == Lv::Ok || before.is_none() || before == Some(l.level) { l.level } else { shown };
                Line { level, ..l.clone() }
            })
            .collect();
        self.prev = now.iter().map(|l| (l.key.clone(), l.level)).collect();
        self.shown = out.iter().map(|l| (l.key.clone(), l.level)).collect();
        out
    }
}

pub fn to_json(lines: &[Line]) -> Value {
    json!(lines.iter().map(|l| json!({ "key": l.key, "title": l.title, "level": l.level.as_str(), "detail": l.detail })).collect::<Vec<_>>())
}

/// `%NAME%` becomes the value of that environment variable, so a check can say %USERPROFILE%\Documents.
pub fn expand(path: &str, get: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%').and_then(|b| get(&after[..b]).map(|v| (b, v))) {
            Some((b, v)) => {
                out.push_str(&v);
                rest = &after[b + 1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

// ---------------------------------------------------------------- Windows probe
/// The checks reach PowerShell as data in an environment variable, never as part of the command.
#[cfg(windows)]
const PS: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$out = @()
foreach ($c in @($env:NAS_CHECKS | ConvertFrom-Json)) {
  $r = [ordered]@{ ok = $false; text = ''; last = ''; result = $null }
  if ($c.kind -eq 'program') {
    $p = Get-Process | Where-Object { $_.ProcessName -eq $c.value } | Select-Object -First 1
    $r.ok = [bool]$p
    if ($p) { try { $r.text = [string]$p.MainModule.FileVersionInfo.ProductVersion } catch { } }
  } elseif ($c.kind -eq 'task') {
    $t = Get-ScheduledTask | Where-Object { $_.TaskName -eq $c.value } | Select-Object -First 1
    if ($t) {
      $i = $t | Get-ScheduledTaskInfo
      $r.ok = $true
      $r.text = [string]$t.State
      if ($i.LastRunTime -and $i.LastRunTime.Year -gt 2000) { $r.last = $i.LastRunTime.ToUniversalTime().ToString('o') }
      $r.result = [int64]$i.LastTaskResult
    } else { $r.text = 'missing' }
  }
  $out += [pscustomobject]$r
}
ConvertTo-Json -Compress -InputObject @($out)
"#;

#[cfg(windows)]
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

#[cfg(windows)]
fn run_probe(checks: &[Check]) -> Option<Vec<Found>> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut child = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", PS])
        .env("NAS_CHECKS", serde_json::to_string(checks).ok()?)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stdout, &mut bytes);
        let _ = tx.send(bytes);
    });
    // 30 s at most: then the child is killed (its pipe closes and the reader thread ends)
    let bytes = match rx.recv_timeout(PROBE_TIMEOUT) {
        Ok(b) => {
            let _ = child.wait();
            b
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    serde_json::from_str(text.trim().trim_start_matches('\u{feff}')).ok()
}

/// A share that hangs blocks its thread for a long time: a folder is asked again only when its last answer came.
#[cfg(windows)]
fn folder_answers(path: String) -> bool {
    use std::collections::HashSet;
    use std::sync::Mutex;
    static BUSY: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    let free = BUSY.lock().map(|mut b| b.get_or_insert_with(HashSet::new).insert(path.clone())).unwrap_or(false);
    if !free {
        return false;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let ok = std::fs::metadata(&path).is_ok();
        if let Ok(mut b) = BUSY.lock() {
            if let Some(b) = b.as_mut() {
                b.remove(&path);
            }
        }
        let _ = tx.send(ok);
    });
    rx.recv_timeout(Duration::from_secs(10)).unwrap_or(false)
}

#[cfg(windows)]
fn look(checks: &[Check]) -> Option<Vec<Line>> {
    let need: Vec<Check> = checks.iter().filter(|c| c.kind != "folder").cloned().collect();
    let mut found = if need.is_empty() { Vec::new() } else { run_probe(&need)? }.into_iter();
    let now = chrono::Utc::now().timestamp_millis();
    Some(
        checks
            .iter()
            .map(|c| {
                let f = if c.kind == "folder" {
                    Found { ok: folder_answers(expand(&c.value, &|n| std::env::var(n).ok())), ..Default::default() }
                } else {
                    found.next().unwrap_or_default()
                };
                line(c, &f, now)
            })
            .collect(),
    )
}

/// Runs forever on Windows; on other systems it does nothing.
pub async fn run(app: tauri::AppHandle, on_lines: impl Fn(Value) + Send + 'static) {
    #[cfg(windows)]
    {
        let mut steady = Steady::default();
        loop {
            let checks: Vec<Check> = serde_json::from_value(crate::prefs::load(&app)["laptopChecks"].clone()).unwrap_or_default();
            let got = tauri::async_runtime::spawn_blocking(move || look(&checks)).await.ok().flatten();
            let shown = match got {
                Some(l) => steady.feed(&l),
                None => vec![Line { key: "probe".into(), title: "Laptop checks".into(), level: Lv::Warn, detail: "The check could not run this minute.".into() }],
            };
            on_lines(to_json(&shown));
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (app, on_lines);
        let _ = Duration::from_secs(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_794_571_200_000; // 2026-11-13 12:00 UTC

    fn check(kind: &str) -> Check {
        Check { kind: kind.into(), value: "x".into(), title: "X".into(), minutes: 10, ok_to: 7 }
    }
    fn task(text: &str, last: &str, result: i64) -> Found {
        Found { ok: true, text: text.into(), last: last.into(), result: Some(result) }
    }
    fn at(min: i64) -> String {
        chrono::DateTime::from_timestamp_millis(NOW - min * 60_000).unwrap().to_rfc3339()
    }

    #[test]
    fn programs_and_folders() {
        let run = Found { ok: true, text: "1.2.3".into(), ..Default::default() };
        let l = line(&check("program"), &run, NOW);
        assert_eq!((l.level, l.detail.as_str(), l.key.as_str()), (Lv::Ok, "Running, version 1.2.3", "program:x"));
        assert_eq!(line(&check("program"), &Found::default(), NOW).level, Lv::Warn);
        assert_eq!(line(&check("folder"), &run, NOW).level, Lv::Ok);
        assert_eq!(line(&check("folder"), &Found::default(), NOW).detail, "x did not answer");
    }

    #[test]
    fn tasks() {
        let c = check("task");
        let lv = |f: &Found| line(&c, f, NOW).level;
        assert_eq!(lv(&task("Ready", &at(2), 1)), Lv::Ok);
        assert_eq!(lv(&task("Ready", &at(2), 8)), Lv::Fail, "a code above the good ones");
        assert_eq!(lv(&task("Ready", &at(30), 0)), Lv::Fail, "late");
        assert_eq!(line(&Check { minutes: 0, ..c.clone() }, &task("Ready", &at(3000), 0), NOW).level, Lv::Ok, "any age");
        assert_eq!(lv(&task("Ready", "", 0)), Lv::Fail, "never ran");
        assert_eq!(lv(&task("Disabled", &at(1), 0)), Lv::Fail);
        assert_eq!(lv(&task("missing", "", 0)), Lv::Fail);
        assert_eq!(lv(&task("Running", "", 0)), Lv::Ok);
    }

    #[test]
    fn one_hiccup_is_ignored() {
        let c = check("folder");
        let (good, bad) = (vec![line(&c, &Found { ok: true, ..Default::default() }, NOW)], vec![line(&c, &Found::default(), NOW)]);
        let mut s = Steady::default();
        assert_eq!(s.feed(&bad)[0].level, Lv::Fail, "the first probe shows at once");
        assert_eq!(s.feed(&good)[0].level, Lv::Ok, "recovery at once");
        assert_eq!(s.feed(&bad)[0].level, Lv::Ok, "one bad probe keeps OK");
        assert_eq!(s.feed(&bad)[0].level, Lv::Fail, "the second bad probe shows it");
    }

    #[test]
    fn variables_in_a_folder() {
        let get = |n: &str| (n == "HOME").then(|| r"C:\me".to_string());
        assert_eq!(expand(r"%HOME%\Documents", &get), r"C:\me\Documents");
        assert_eq!(expand(r"%NONE%\x 100%", &get), r"%NONE%\x 100%");
    }

    #[test]
    fn reads_the_answer_of_the_probe() {
        let f: Vec<Found> = serde_json::from_str(r#"[{"ok":true,"text":"Ready","last":"2026-11-13T11:58:00.0000000Z","result":0}]"#).unwrap();
        assert_eq!(line(&check("task"), &f[0], NOW).detail, "Ran 2 minutes ago");
        let c: Check = serde_json::from_value(serde_json::json!({ "kind": "task", "value": "a", "title": "A", "minutes": 5, "okTo": 3 })).unwrap();
        assert_eq!((c.ok_to, c.minutes), (3, 5));
    }
}
