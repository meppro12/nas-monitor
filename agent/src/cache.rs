//! Values read at most every ttl seconds. An old value is answered at once and refreshed in the background, so a slow
//! docker or zfs read never holds a request. One reader per key; errors are kept as text.
use crate::util::{log, now, oops, round1};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

pub type Fetch = fn() -> Result<Value, String>;
#[derive(Default)]
struct State {
    data: HashMap<String, (f64, Arc<Value>)>,
    busy: HashSet<String>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
static READY: Condvar = Condvar::new();

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(State::default))
}
fn compute(key: &str, f: impl FnOnce() -> Result<Value, String>) -> Arc<Value> {
    let v = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => { log(&format!("{key} failed: {e}")); oops(e) }
        Err(_) => { log(&format!("{key} stopped by an error in the agent")); oops("could not be read") }
    };
    let v = Arc::new(v);
    with(|s| { s.data.insert(key.into(), (now(), v.clone())); s.busy.remove(key); });
    READY.notify_all();
    v
}
pub fn get(key: &str, ttl: f64, f: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Arc<Value> {
    let (hit, start) = with(|s| {
        // time below 0: changed by an action, the next reader waits for the new value
        let hit = s.data.get(key).filter(|x| x.0 >= 0.0).cloned();
        if let Some((t, _)) = &hit { if now() - t < ttl { return (hit, false); } }
        (hit, s.busy.insert(key.into()))
    });
    if let Some((_, v)) = hit {
        if start { let k = key.to_string(); std::thread::spawn(move || compute(&k, f)); }
        return v;
    }
    if start { return compute(key, f); }
    let g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let (g, _) = READY.wait_timeout_while(g, Duration::from_secs(90), |s| s.as_ref().is_some_and(|s| s.busy.contains(key))).unwrap_or_else(|e| e.into_inner());
    g.as_ref().and_then(|s| s.data.get(key)).map(|x| x.1.clone()).unwrap_or_else(|| Arc::new(oops("still reading, try again in a minute")))
}
/// A value the agent knows is right, without reading again.
pub fn put(key: &str, v: Value) {
    with(|s| { s.data.insert(key.into(), (now(), Arc::new(v))); });
}
/// Start a background read when the value is older than ttl and none runs. Never waits.
pub fn refresh(key: &str, ttl: f64, f: impl FnOnce() -> Result<Value, String> + Send + 'static) {
    let go = with(|s| !s.data.get(key).is_some_and(|(t, _)| now() - t < ttl) && s.busy.insert(key.into()));
    if go { let k = key.to_string(); std::thread::spawn(move || compute(&k, f)); }
}
pub fn peek(key: &str) -> Option<Arc<Value>> {
    with(|s| s.data.get(key).map(|x| x.1.clone()))
}
/// The last value, if it is not an error text.
pub fn good(key: &str) -> Arc<Value> {
    peek(key).filter(|v| v.get("error").is_none()).unwrap_or_default()
}
pub fn time_of(key: &str) -> Option<f64> {
    with(|s| s.data.get(key).map(|x| x.0).filter(|t| *t >= 0.0))
}
/// Read again before the next answer. Who only looks (the live stream) keeps the last value meanwhile.
pub fn drop_key(key: &str) {
    with(|s| if let Some(x) = s.data.get_mut(key) { x.0 = -1.0; });
}
pub fn ages() -> Value {
    let t = now();
    with(|s| Value::Object(s.data.iter().filter(|(k, _)| !k.contains(':')).map(|(k, v)| (k.clone(), json!(round1((t - v.0.max(0.0)).min(1e6))))).collect::<Map<_, _>>()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values_are_kept_and_errors_never_break() {
        assert_eq!(*get("t1", 60.0, || Ok(json!(1))), json!(1));
        assert_eq!(*get("t1", 60.0, || Ok(json!(2))), json!(1));
        assert!(get("t2", 60.0, || Err("no".into())).get("error").is_some());
        assert!(good("t2").is_null());
        assert!(get("t3", 60.0, || panic!("x")).get("error").is_some());
        drop_key("t1");
        assert_eq!(*peek("t1").unwrap(), json!(1));
        assert_eq!(*get("t1", 60.0, || Ok(json!(3))), json!(3));
    }
}
