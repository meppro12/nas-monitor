//! The settings of this server, in agent.json next to the program. Everything here is optional:
//! without the file the agent reads the server and leaves out what it was not told about.
use crate::util::{arr, here, p, read_json, st, text};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::OnceLock;

/// Read once at the start: a change of agent.json needs a restart of the agent.
fn all() -> &'static Value {
    static C: OnceLock<Value> = OnceLock::new();
    C.get_or_init(|| read_json(&here("agent.json")).filter(Value::is_object).unwrap_or(json!({})))
}
/// A full path that cannot climb out of itself. A closing slash is dropped.
pub fn clean_path(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('/');
    (s.starts_with('/') && s.len() > 1 && !s.split('/').any(|x| x == "..") && !s.contains(['\0', '\n'])).then(|| s.to_string())
}
/// A folder as it is written in the settings, without the test root.
pub fn folder(key: &str) -> Option<String> {
    clean_path(st(all(), key))
}
pub fn file(key: &str) -> Option<PathBuf> {
    folder(key).map(|f| p(&f))
}
/// The text of that file, empty when it is not set or not there.
pub fn read(key: &str) -> String {
    file(key).map(|f| text(&f)).unwrap_or_default()
}
pub fn list(key: &str) -> Vec<String> {
    arr(all(), key).iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}
pub fn folders(key: &str) -> Vec<String> {
    list(key).iter().filter_map(|x| clean_path(x)).collect()
}
/// Every path in the settings, whatever its name.
pub fn places() -> Vec<String> {
    all().as_object().into_iter().flatten().flat_map(|(_, v)| match v { Value::String(s) => vec![s.clone()], Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(), _ => vec![] })
        .filter_map(|s| clean_path(&s)).collect()
}
pub fn word(key: &str) -> String {
    st(all(), key).trim().to_string()
}
/// A name of the health report -> the container that belongs to it.
pub fn container_of(check: &str) -> Option<String> {
    all()["health_containers"][check].as_str().map(str::to_string)
}
/// Something is wrong with the file itself: said at the start, not guessed.
pub fn fault() -> Option<String> {
    let t = text(&here("agent.json"));
    if t.trim().is_empty() { return None; }
    match serde_json::from_str::<Value>(&t) { Ok(v) if v.is_object() => None, Ok(_) => Some("agent.json is not a list of settings".into()), Err(e) => Some(format!("agent.json cannot be read, line {}: {e}", e.line())) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_full_paths_are_taken() {
        assert_eq!(clean_path("/mnt/tank/apps/").as_deref(), Some("/mnt/tank/apps"));
        for x in ["", "/", "apps", "/mnt/../etc", "/a\nb"] { assert_eq!(clean_path(x), None, "{x}"); }
    }
}
