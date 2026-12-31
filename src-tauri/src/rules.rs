//! Notification rules: few notices, and only for what needs a person.
//! A Windows notice only for a failing check of something that should always run, once it has lasted
//! `notice_after_min` minutes, and only once. Warnings, laptop lines, scheduled jobs, portals, emails,
//! snapshots, indexes and short blips stay in the window. "Fixed" only follows a notice that was sent.
//! No "all good" summary; the daily summary only lists real problems still open. Reminders off by default.
//! Pure functions: the clock is passed in, so every rule is tested without waiting.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Ok,
    Warn,
    Fail,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub group: String,
    pub level: Level,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub since: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Fault {
    pub key: String,
    pub title: String,
    pub group: String,
    pub level: Level,
    pub detail: String,
    pub first_seen: i64,
    pub noticed: bool,
    pub last_notice: Option<i64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct State {
    pub faults: Vec<Fault>,
    pub failed_polls: u32,
    /// no answer for a while (3 minutes, two polls): the window says "NAS slow to answer"
    pub slow: bool,
    /// first failed poll of the current silence, when the server never answered before
    pub first_fail: Option<i64>,
    /// no answer for 10 minutes: "NAS not reachable"
    pub unreachable: bool,
    pub unreach_noticed: bool,
    pub last_ok: Option<i64>,
    pub last_summary_day: String,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    New,
    Repeat,
    Cleared,
    Unreachable,
    Reachable,
    Summary,
}

#[derive(Clone, Debug, Serialize)]
pub struct Note {
    pub kind: Kind,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug)]
pub struct Rules {
    pub notice_after_min: i64,
    /// 0 = never remind again
    pub repeat_hours: i64,
    /// minutes after local midnight
    pub summary_at: u32,
    pub day_start_hour: u32,
    pub day_end_hour: u32,
    /// quiet hours, minutes after midnight, may run over midnight: a problem waits for the end, it is not lost
    pub quiet: Option<(u32, u32)>,
    /// a pause set by hand
    pub paused: bool,
}

impl Rules {
    pub fn hush(&self, minutes: u32) -> bool {
        self.paused || self.quiet.is_some_and(|(a, b)| if a <= b { minutes >= a && minutes < b } else { minutes >= a || minutes < b })
    }
}

impl Default for Rules {
    fn default() -> Self {
        Rules { notice_after_min: 10, repeat_hours: 0, summary_at: 8 * 60 + 30, day_start_hour: 8, day_end_hour: 20, quiet: None, paused: false }
    }
}

/// Wall clock, injected so tests control it.
#[derive(Clone, Debug)]
pub struct Clock {
    pub now_ms: i64,
    pub local_minutes: u32,
    pub local_day: String,
}

const MIN: i64 = 60_000;
const HOUR: i64 = 3_600_000;
/// "NAS not reachable" only after this long without an answer
const UNREACHABLE_AFTER_MIN: i64 = 10;

/// Kinds that do not run all the time, or are not services: shown in the window, never notified.
/// Matched exactly against the group or the kind (the part of the key before a colon), never inside a name.
const QUIET: &[&str] = &[
    "scheduled jobs", "scheduled job", "jobs", "job", "portals", "portal", "emails", "email", "snapshots", "snapshot",
    "indexes", "index", "laptop", "warnings", "warning",
];
/// Rows of a health check script reach the app as id "doctor:<check name>". These are never always-on services.
/// A person adds own names in the setting quietChecks. Exact names, lower case.
const QUIET_CHECKS: &[&str] = &["email", "zfs snapshots", "snapshots", "library", "stale", "missing"];
static QUIET_OWN: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

pub fn set_quiet(names: Vec<String>) {
    if let Ok(mut q) = QUIET_OWN.write() { *q = names; }
}

/// Containers and always-on services are never quiet, whatever their name.
const ALWAYS_LOUD: &[&str] = &["container", "containers", "service", "services", "app", "apps"];

pub fn is_quiet(group: &str, key: &str) -> bool {
    let g = group.trim().to_lowercase();
    let kind = key.split(':').next().unwrap_or("").trim().to_lowercase();
    if kind == "doctor" && key.contains(':') {
        let name = key.split_once(':').map_or("", |x| x.1).trim().to_lowercase();
        return QUIET_CHECKS.contains(&name.as_str()) || QUIET_OWN.read().is_ok_and(|q| q.contains(&name));
    }
    if ALWAYS_LOUD.contains(&g.as_str()) || (key.contains(':') && ALWAYS_LOUD.contains(&kind.as_str())) {
        return false;
    }
    QUIET.contains(&g.as_str()) || (key.contains(':') && QUIET.contains(&kind.as_str()))
}

pub fn loud(level: Level, group: &str, key: &str) -> bool {
    // a limit the person set is there to be told about, warning or not
    (level == Level::Fail && !is_quiet(group, key)) || (level != Level::Ok && key.starts_with("limit:"))
}

/// The state kept across app restarts: missing or corrupt file gives an empty state.
pub fn load_state(path: &Path) -> State {
    let Ok(text) = std::fs::read_to_string(path) else { return State::default() };
    let Ok(mut st) = serde_json::from_str::<State>(&text) else { return State::default() };
    // only the faults and the daily summary day carry over; reachability starts fresh
    st.failed_polls = 0;
    st.slow = false;
    st.first_fail = None;
    st.unreachable = false;
    st.unreach_noticed = false;
    st.last_ok = None;
    st
}

pub fn save_state(path: &Path, st: &State) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string(st).map_err(|e| e.to_string())?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// At most 3 Windows notices per poll: if more are due, 2 plus one line that counts the rest.
pub fn to_send(notes: &[Note]) -> Vec<Note> {
    if notes.len() <= 3 {
        return notes.to_vec();
    }
    let mut out: Vec<Note> = notes.iter().take(2).cloned().collect();
    out.push(Note {
        kind: Kind::Summary,
        title: format!("{} more problems, open NAS Monitor", notes.len() - 2),
        body: "Open NAS Monitor for details.".into(),
    });
    out
}

/// Tray icon state: off (grey) without an answer, fail (red) for a fault, warn (amber light) for warnings or a slow server, else ok.
pub fn tray_level(fails: usize, warns: usize, unreachable: bool, slow: bool) -> &'static str {
    if unreachable {
        "off"
    } else if fails > 0 {
        "fail"
    } else if warns > 0 || slow {
        "warn"
    } else {
        "ok"
    }
}

/// Tray tooltip.
pub fn tray_tip(fails: usize, warns: usize, unreachable: bool, slow: bool) -> String {
    if unreachable {
        "NAS Monitor: NAS not reachable".to_string()
    } else if slow {
        "NAS Monitor: NAS slow to answer".to_string()
    } else if fails > 0 {
        format!("NAS Monitor: {fails} problem{}", if fails > 1 { "s" } else { "" })
    } else if warns > 0 {
        format!("NAS Monitor: all running, {warns} to check")
    } else {
        "NAS Monitor: all running".to_string()
    }
}

fn mark_answered(st: &mut State, notes: &mut Vec<Note>, now: i64) {
    if st.unreachable && st.unreach_noticed {
        notes.push(Note { kind: Kind::Reachable, title: "Server reachable again".into(), body: "The NAS answers again.".into() });
    }
    st.unreach_noticed = false;
    st.unreachable = false;
    st.slow = false;
    st.first_fail = None;
    st.failed_polls = 0;
    st.last_ok = Some(now);
}

/// The server answered but the issue list could not be read: only the reachability moves, the faults stay as they were.
pub fn answered_only(prev: &State, clock: &Clock) -> (State, Vec<Note>) {
    let mut st = prev.clone();
    let mut notes = Vec::new();
    mark_answered(&mut st, &mut notes, clock.now_ms);
    (st, notes)
}

fn detail_or_hint(d: &str) -> String {
    if d.trim().is_empty() { "Open NAS Monitor for details.".into() } else { d.to_string() }
}

/// One poll. `checks` is None when the server could not be read.
/// Group of a problem the person has handled: no notice, no colour, and no "Fixed" either.
pub const HANDLED: &str = "handled";

pub fn evaluate(prev: &State, checks: Option<&[Check]>, clock: &Clock, r: &Rules) -> (State, Vec<Note>) {
    let mut st = prev.clone();
    let mut notes = Vec::new();
    let now = clock.now_ms;
    let hush = r.hush(clock.local_minutes);
    let is_day = {
        let h = clock.local_minutes / 60;
        h >= r.day_start_hour && h < r.day_end_hour
    };

    let Some(checks) = checks else {
        st.failed_polls += 1;
        if st.first_fail.is_none() {
            st.first_fail = Some(now);
        }
        let long_enough = match st.last_ok {
            Some(t) => now - t >= 3 * MIN,
            None => true,
        };
        if st.failed_polls >= 2 && long_enough {
            st.slow = true;
        }
        let silent_since = st.last_ok.or(st.first_fail).unwrap_or(now);
        if st.slow && now - silent_since >= UNREACHABLE_AFTER_MIN * MIN {
            st.unreachable = true;
        }
        // one notice, only if the server answered before and has been silent long enough
        if !hush && st.unreachable && !st.unreach_noticed && st.last_ok.is_some_and(|t| now - t >= r.notice_after_min * MIN) {
            st.unreach_noticed = true;
            notes.push(Note {
                kind: Kind::Unreachable,
                title: "Server cannot be reached".into(),
                body: "Your laptop cannot reach the NAS. Office network or VPN off, or the server is off.".into(),
            });
        }
        return (st, notes);
    };

    mark_answered(&mut st, &mut notes, now);

    let old: HashMap<&str, &Fault> = prev.faults.iter().map(|f| (f.key.as_str(), f)).collect();
    let mut current = Vec::new();
    for c in checks.iter().filter(|c| c.level != Level::Ok) {
        let o = old.get(c.key.as_str());
        let mut f = Fault {
            key: c.key.clone(),
            title: c.title.clone(),
            group: c.group.clone(),
            level: c.level,
            detail: c.detail.clone(),
            // an unseen check starts when the agent says it started (never in the future)
            first_seen: o.map_or_else(|| c.since.map_or(now, |s| s.min(now)), |o| o.first_seen),
            noticed: o.is_some_and(|o| o.noticed),
            last_notice: o.and_then(|o| if o.noticed { o.last_notice.or(Some(now)) } else { None }),
        };
        if !hush && loud(f.level, &f.group, &f.key) {
            if !f.noticed {
                if now - f.first_seen >= r.notice_after_min * MIN {
                    notes.push(Note { kind: Kind::New, title: format!("Problem: {}", f.title), body: detail_or_hint(&f.detail) });
                    f.noticed = true;
                    f.last_notice = Some(now);
                }
            } else if r.repeat_hours > 0 && is_day && now - f.last_notice.unwrap_or(now) >= r.repeat_hours * HOUR {
                notes.push(Note { kind: Kind::Repeat, title: format!("Still not fixed: {}", f.title), body: detail_or_hint(&f.detail) });
                f.last_notice = Some(now);
            }
        }
        current.push(f);
    }
    for o in &prev.faults {
        if o.noticed && !current.iter().any(|f| f.key == o.key) && !checks.iter().any(|c| c.key == o.key && c.group == HANDLED) {
            notes.push(Note { kind: Kind::Cleared, title: format!("Fixed: {}", o.title), body: "It works again.".into() });
        }
    }
    if !hush && clock.local_minutes >= r.summary_at && st.last_summary_day != clock.local_day {
        let open: Vec<&Fault> = current.iter().filter(|f| loud(f.level, &f.group, &f.key)).collect();
        if !open.is_empty() {
            let names: Vec<&str> = open.iter().take(4).map(|f| f.title.as_str()).collect();
            let more = open.len().saturating_sub(4);
            let mut body = names.join(", ");
            if more > 0 {
                body.push_str(&format!(" and {more} more"));
            }
            notes.push(Note {
                kind: Kind::Summary,
                title: format!("Daily check: {} problem{} still open", open.len(), if open.len() > 1 { "s" } else { "" }),
                body,
            });
        }
        st.last_summary_day = clock.local_day.clone();
    }
    st.faults = current;
    (st, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clk(now_ms: i64) -> Clock {
        Clock { now_ms, local_minutes: 12 * 60, local_day: "2026-11-13".into() }
    }
    fn night(now_ms: i64) -> Clock {
        Clock { now_ms, local_minutes: 23 * 60, local_day: "2026-11-13".into() }
    }
    fn chk(key: &str, title: &str, group: &str, level: Level) -> Check {
        Check { key: key.into(), title: title.into(), group: group.into(), level, detail: String::new(), since: None }
    }
    const T0: i64 = 1_794_000_000_000;
    fn no_summary() -> Rules {
        Rules { summary_at: 24 * 60, ..Rules::default() }
    }

    #[test]
    fn service_down_notified_once_after_ten_minutes_then_fixed() {
        let r = no_summary();
        let fail = vec![chk("Webshop", "Webshop", "Services", Level::Fail)];
        let ok: Vec<Check> = vec![];
        let (s, n) = evaluate(&State::default(), Some(&fail), &clk(T0), &r);
        assert!(n.is_empty(), "nothing at first sight");
        let (s, n) = evaluate(&s, Some(&fail), &clk(T0 + 5 * MIN), &r);
        assert!(n.is_empty(), "nothing before 10 minutes");
        let (s, n) = evaluate(&s, Some(&fail), &clk(T0 + 10 * MIN), &r);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].kind, Kind::New);
        assert_eq!(n[0].title, "Problem: Webshop");
        let (s, n) = evaluate(&s, Some(&fail), &clk(T0 + 60 * MIN), &r);
        assert!(n.is_empty(), "not again, reminders are off");
        let (_, n) = evaluate(&s, Some(&ok), &clk(T0 + 61 * MIN), &r);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].title, "Fixed: Webshop");
    }

    #[test]
    fn quiet_things_and_warnings_never_notify() {
        let r = no_summary();
        let list = vec![
            chk("mail", "Daily email", "Emails", Level::Fail),
            chk("sync-app", "Sync app", "Laptop", Level::Fail),
            chk("portal", "Tender portal scan", "Scheduled jobs", Level::Fail),
            chk("zfs-snap", "ZFS snapshots", "Snapshots", Level::Fail),
            chk("Helper", "Helper", "Services", Level::Warn),
        ];
        let (s, _) = evaluate(&State::default(), Some(&list), &clk(T0), &r);
        let (s, n) = evaluate(&s, Some(&list), &clk(T0 + 3 * HOUR), &r);
        assert!(n.is_empty());
        assert_eq!(s.faults.len(), 5, "all still shown in the window");
        let (_, n) = evaluate(&s, Some(&[]), &clk(T0 + 4 * HOUR), &r);
        assert!(n.is_empty(), "no Fixed for what was never notified");
    }

    #[test]
    fn a_handled_problem_is_not_called_fixed() {
        let fail = vec![chk("reader", "Reader", "Docker", Level::Fail)];
        let (s, _) = evaluate(&State::default(), Some(&fail), &clk(T0), &no_summary());
        let (s, n) = evaluate(&s, Some(&fail), &clk(T0 + HOUR), &no_summary());
        assert_eq!(n.len(), 1);
        let (s, n) = evaluate(&s, Some(&[chk("reader", "Reader", HANDLED, Level::Ok)]), &clk(T0 + 2 * HOUR), &no_summary());
        assert!(n.is_empty() && s.faults.is_empty());
        let (_, n) = evaluate(&s, Some(&[]), &clk(T0 + 3 * HOUR), &no_summary());
        assert!(n.is_empty());
    }

    #[test]
    fn quiet_hours_and_a_pause_hold_a_problem_back_but_do_not_lose_it() {
        let q = Rules { quiet: Some((22 * 60, 7 * 60)), ..no_summary() };
        assert!(q.hush(23 * 60) && q.hush(6 * 60 + 59) && !q.hush(7 * 60) && !q.hush(12 * 60));
        assert!(!Rules::default().hush(0));
        let fail = vec![chk("Webshop", "Webshop", "Services", Level::Fail)];
        let (s, _) = evaluate(&State::default(), Some(&fail), &night(T0), &q);
        let (s, n) = evaluate(&s, Some(&fail), &night(T0 + 60 * MIN), &q);
        assert!(n.is_empty() && !s.faults[0].noticed);
        let (s, n) = evaluate(&s, Some(&fail), &clk(T0 + 12 * HOUR), &q);
        assert_eq!(n.len(), 1, "sent when the quiet hours are over");
        let p = Rules { paused: true, ..no_summary() };
        let (_, n) = evaluate(&State::default(), Some(&fail), &clk(T0 + HOUR), &p);
        assert!(n.is_empty());
        assert!(s.faults[0].noticed);
    }

    #[test]
    fn short_blip_is_silent() {
        let r = no_summary();
        let fail = vec![chk("Webshop", "Webshop", "Services", Level::Fail)];
        let (s, _) = evaluate(&State::default(), Some(&fail), &clk(T0), &r);
        let (s, n1) = evaluate(&s, Some(&[]), &clk(T0 + 5 * MIN), &r);
        let (_, n2) = evaluate(&s, Some(&fail), &clk(T0 + 7 * MIN), &r);
        assert!(n1.is_empty() && n2.is_empty());
    }

    #[test]
    fn tray_level_follows_the_worst_state() {
        assert_eq!(tray_level(0, 0, false, false), "ok");
        assert_eq!(tray_level(0, 2, false, false), "warn");
        assert_eq!(tray_level(0, 0, false, true), "warn");
        assert_eq!(tray_level(1, 3, false, false), "fail");
        assert_eq!(tray_level(0, 0, true, true), "off");
    }

    #[test]
    fn unreachable_once_after_ten_minutes_and_back() {
        let r = no_summary();
        let prev = State { last_ok: Some(T0 - MIN), ..State::default() };
        let (s, n) = evaluate(&prev, None, &clk(T0), &r);
        assert!(!s.unreachable && n.is_empty());
        let (s, n) = evaluate(&s, None, &clk(T0 + 5 * MIN), &r);
        assert!(s.slow && !s.unreachable && n.is_empty(), "slow to answer, not unreachable, no notice yet");
        let (s, n) = evaluate(&s, None, &clk(T0 + 10 * MIN), &r);
        assert!(s.unreachable);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].kind, Kind::Unreachable);
        let (s, n) = evaluate(&s, None, &clk(T0 + 15 * MIN), &r);
        assert!(n.is_empty(), "not repeated");
        let (_, n) = evaluate(&s, Some(&[]), &clk(T0 + 20 * MIN), &r);
        assert_eq!(n[0].kind, Kind::Reachable);
    }

    #[test]
    fn slow_until_ten_minutes_then_not_reachable() {
        let r = no_summary();
        let prev = State { last_ok: Some(T0), ..State::default() };
        let (s, _) = evaluate(&prev, None, &clk(T0 + 4 * MIN), &r);
        let (s, _) = evaluate(&s, None, &clk(T0 + 5 * MIN), &r);
        assert!(s.slow && !s.unreachable);
        assert_eq!(tray_tip(0, 0, s.unreachable, s.slow), "NAS Monitor: NAS slow to answer");
        let (s, _) = evaluate(&s, None, &clk(T0 + 9 * MIN), &r);
        assert!(!s.unreachable, "9 minutes is still slow");
        let (s, _) = evaluate(&s, None, &clk(T0 + 10 * MIN), &r);
        assert!(s.unreachable);
        assert_eq!(tray_tip(0, 0, s.unreachable, s.slow), "NAS Monitor: NAS not reachable");
        let (s, _) = evaluate(&s, Some(&[]), &clk(T0 + 11 * MIN), &r);
        assert!(!s.slow && !s.unreachable);
    }

    #[test]
    fn issues_unreadable_keeps_faults_and_counts_no_failure() {
        let r = no_summary();
        let fail = vec![chk("Webshop", "Webshop", "Services", Level::Fail)];
        let (s, _) = evaluate(&State::default(), Some(&fail), &clk(T0), &r);
        let (s2, n) = answered_only(&s, &clk(T0 + 15 * MIN));
        assert!(n.is_empty());
        assert_eq!(s2.faults, s.faults, "faults kept, no false Fixed");
        assert_eq!(s2.failed_polls, 0);
        assert_eq!(s2.last_ok, Some(T0 + 15 * MIN));
    }

    #[test]
    fn since_from_the_agent_is_the_first_seen() {
        let r = no_summary();
        let mut c = chk("Webshop", "Webshop", "Services", Level::Fail);
        c.since = Some(T0 - 30 * MIN);
        let (s, n) = evaluate(&State::default(), Some(&[c]), &clk(T0), &r);
        assert_eq!(s.faults[0].first_seen, T0 - 30 * MIN);
        assert_eq!(n.len(), 1, "already older than 10 minutes");
    }

    #[test]
    fn state_survives_a_restart_and_bad_files_start_empty() {
        let dir = std::env::temp_dir().join(format!("nasmon_rules_{}", std::process::id()));
        let path = dir.join("rules_state.json");
        assert_eq!(load_state(&path), State::default(), "missing file");
        let r = no_summary();
        let fail = vec![chk("Webshop", "Webshop", "Services", Level::Fail)];
        let (s, _) = evaluate(&State::default(), Some(&fail), &clk(T0), &r);
        let (s, n) = evaluate(&s, Some(&fail), &clk(T0 + 10 * MIN), &r);
        assert_eq!(n.len(), 1);
        let s = State { last_summary_day: "2026-11-13".into(), ..s };
        save_state(&path, &s).unwrap();
        let back = load_state(&path);
        assert_eq!(back.faults, s.faults);
        assert!(back.faults[0].noticed);
        assert_eq!(back.faults[0].first_seen, T0);
        assert_eq!(back.last_summary_day, "2026-11-13");
        let (_, n) = evaluate(&back, Some(&fail), &clk(T0 + 20 * MIN), &r);
        assert!(n.is_empty(), "no second notice after the restart");
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(load_state(&path), State::default(), "corrupt file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quiet_is_exact_never_a_substring() {
        assert!(is_quiet("Scheduled jobs", "job:nightly"));
        assert!(is_quiet("Portals", "x"));
        assert!(is_quiet("Emails", "x"));
        assert!(is_quiet("Snapshots", "x"));
        assert!(is_quiet("Indexes", "x"));
        assert!(is_quiet("Laptop", "x"));
        assert!(is_quiet("Whatever", "snapshot:data"));
        assert!(!is_quiet("Containers", "mailcow"));
        assert!(!is_quiet("Services", "backup-db"));
        assert!(!is_quiet("Services", "portal-gateway"));
        assert!(!is_quiet("Doctor", "doctor:mailcow"));
        let r = no_summary();
        let list = vec![
            chk("mailcow", "mailcow", "Containers", Level::Fail),
            chk("backup-db", "backup-db", "Services", Level::Fail),
        ];
        let (s, _) = evaluate(&State::default(), Some(&list), &clk(T0), &r);
        let (_, n) = evaluate(&s, Some(&list), &clk(T0 + 10 * MIN), &r);
        assert_eq!(n.len(), 2, "both must be notified");
    }

    #[test]
    fn check_names_quiet_or_loud() {
        // as the agent sends them: id "doctor:<name>", source "Doctor (<time>)"
        let g = "Doctor (13/11/2026 21:30)";
        set_quiet(vec!["memory index".into(), "laptop heartbeat".into()]);
        for q in ["Email", "ZFS snapshots", "Memory index", "Laptop heartbeat"] {
            assert!(is_quiet(g, &format!("doctor:{q}")), "{q} must be quiet");
            assert!(!loud(Level::Fail, g, &format!("doctor:{q}")), "{q}");
        }
        for l in ["Web server", "Database", "SearXNG", "Uptime Kuma"] {
            assert!(loud(Level::Fail, g, &format!("doctor:{l}")), "{l} must notify");
            assert!(!loud(Level::Warn, g, &format!("doctor:{l}")), "{l} warning never notifies");
        }
        assert!(loud(Level::Fail, "Docker", "container:mailcow"));
        assert!(loud(Level::Fail, "Docker", "container:backup-db"));
        assert!(loud(Level::Fail, "ZFS", "pool:data"));
        assert!(loud(Level::Fail, "SMART", "disk:sda"));
    }

    #[test]
    fn more_than_three_notices_become_two_plus_a_count() {
        let mk = |i: usize| Note { kind: Kind::New, title: format!("Problem: {i}"), body: String::new() };
        let three: Vec<Note> = (0..3).map(mk).collect();
        assert_eq!(to_send(&three).len(), 3);
        let five: Vec<Note> = (0..5).map(mk).collect();
        let out = to_send(&five);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].title, "Problem: 0");
        assert_eq!(out[1].title, "Problem: 1");
        assert_eq!(out[2].title, "3 more problems, open NAS Monitor");
    }

    #[test]
    fn started_away_from_network_is_silent() {
        let r = no_summary();
        let (s, _) = evaluate(&State::default(), None, &clk(T0), &r);
        let (_, n) = evaluate(&s, None, &clk(T0 + 2 * HOUR), &r);
        assert!(n.is_empty());
    }

    #[test]
    fn summary_only_with_open_problem_and_once_a_day() {
        let r = Rules::default();
        let fail = vec![chk("Webshop", "Webshop", "Services", Level::Fail)];
        let prev = State { last_summary_day: "2026-11-12".into(), ..State::default() };
        let (_, n) = evaluate(&prev, Some(&[]), &clk(T0), &r);
        assert!(n.is_empty(), "good day: no all good notice");
        let (s, n) = evaluate(&prev, Some(&fail), &clk(T0), &r);
        assert!(n.iter().any(|x| x.kind == Kind::Summary && x.title == "Daily check: 1 problem still open"));
        let (_, n) = evaluate(&s, Some(&fail), &clk(T0 + 5 * MIN), &r);
        assert!(!n.iter().any(|x| x.kind == Kind::Summary), "not twice a day");
    }

    #[test]
    fn reminder_only_when_chosen_and_by_day() {
        let fail = vec![chk("Webshop", "Webshop", "Services", Level::Fail)];
        let prev = State {
            faults: vec![Fault {
                key: "Webshop".into(), title: "Webshop".into(), group: "Services".into(), level: Level::Fail,
                detail: String::new(), first_seen: T0 - 5 * HOUR, noticed: true, last_notice: Some(T0 - 4 * HOUR),
            }],
            last_summary_day: "2026-11-13".into(),
            ..State::default()
        };
        let (_, n) = evaluate(&prev, Some(&fail), &clk(T0), &Rules::default());
        assert!(n.is_empty(), "off by default");
        let r3 = Rules { repeat_hours: 3, ..Rules::default() };
        let (_, n) = evaluate(&prev, Some(&fail), &clk(T0), &r3);
        assert!(n.iter().any(|x| x.kind == Kind::Repeat));
        let (_, n) = evaluate(&prev, Some(&fail), &night(T0), &r3);
        assert!(!n.iter().any(|x| x.kind == Kind::Repeat), "never at night");
    }

    #[test]
    fn own_limits_are_told_and_backups_too() {
        assert!(loud(Level::Warn, "Your limit", "limit:temp") && !loud(Level::Ok, "handled", "limit:temp"));
        assert!(loud(Level::Fail, "Backup", "backup:copy:apps/money/backups") && loud(Level::Fail, "TrueNAS", "app:immich") && !loud(Level::Warn, "TrueNAS", "app:immich"));
    }
}
