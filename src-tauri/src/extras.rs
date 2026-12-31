//! Small window, web pages of the containers, saved reports.

use crate::{prefs, Shared};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize};

type Place = (PhysicalSize<u32>, PhysicalPosition<i32>, bool);
/// Where the big window was before it became small.
static BIG: Mutex<Option<Place>> = Mutex::new(None);
pub fn is_small() -> bool {
    BIG.lock().map(|b| b.is_some()).unwrap_or(false)
}
const SMALL: (f64, f64) = (360.0, 520.0);

/// A small window that stays on top, bottom right of the screen; the big one comes back where it was.
pub fn small(app: &AppHandle, on: bool) -> Result<(), String> {
    let w = app.get_webview_window("main").ok_or("no window")?;
    let e = |e: tauri::Error| e.to_string();
    let mut big = BIG.lock().map_err(|e| e.to_string())?;
    if on {
        if big.is_none() {
            let max = w.is_maximized().unwrap_or(false);
            if max {
                w.unmaximize().map_err(e)?;
            }
            *big = Some((w.inner_size().map_err(e)?, w.outer_position().map_err(e)?, max));
        }
        w.set_min_size(Some(LogicalSize::new(320.0, 380.0))).map_err(e)?;
        w.set_size(LogicalSize::new(SMALL.0, SMALL.1)).map_err(e)?;
        w.set_always_on_top(true).map_err(e)?;
        if let Ok(Some(m)) = w.current_monitor() {
            let (k, area) = (m.scale_factor(), m.work_area());
            let x = area.position.x + area.size.width as i32 - ((SMALL.0 + 16.0) * k) as i32;
            let y = area.position.y + area.size.height as i32 - ((SMALL.1 + 16.0) * k) as i32;
            w.set_position(PhysicalPosition::new(x, y)).map_err(e)?;
        }
    } else {
        w.set_always_on_top(false).map_err(e)?;
        w.set_min_size(Some(LogicalSize::new(1024.0, 680.0))).map_err(e)?;
        match big.take() {
            Some((size, pos, max)) => {
                w.set_size(size).map_err(e)?;
                w.set_position(pos).map_err(e)?;
                if max {
                    w.maximize().map_err(e)?;
                }
            }
            None => w.set_size(LogicalSize::new(1440.0, 900.0)).map_err(e)?,
        }
    }
    Ok(())
}

/// The web address of a port of the server. Only ports the server itself lists for its containers.
pub fn address(agent: &str, port: u16, containers: &Value) -> Option<String> {
    let host = agent.split_once("://")?.1.split(':').next()?;
    let listed = containers.as_array()?.iter().any(|c| c["ports"].as_array().is_some_and(|p| p.iter().any(|x| x.as_str() == Some(&port.to_string()))));
    if !listed || host.is_empty() {
        return None;
    }
    Some(match port {
        80 => format!("http://{host}/"),
        443 => format!("https://{host}/"),
        8443 | 9443 | 10443 => format!("https://{host}:{port}/"),
        _ => format!("http://{host}:{port}/"),
    })
}

fn open(what: &str) -> Result<(), String> {
    // a list of arguments, never a shell; what comes in is an address made above or a file made below
    let prog = if cfg!(windows) { "explorer.exe" } else { "xdg-open" };
    std::process::Command::new(prog).arg(what).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn open_port(app: &AppHandle, port: u16) -> Result<String, String> {
    let boxes = app.state::<Shared>().view.lock().map(|v| v["agent"]["data"]["containers"].clone()).unwrap_or(Value::Null);
    let a = address(&prefs::agent_address(app), port, &boxes).ok_or("This port is not in the list of the server.")?;
    open(&a)?;
    Ok(a)
}

pub fn file_name(name: &str) -> Option<String> {
    let (stem, ext) = name.rsplit_once('.')?;
    let ok = ["html", "csv", "json"].contains(&ext) && !stem.is_empty() && stem.len() < 90 && stem.chars().all(|c| c.is_ascii_alphanumeric() || " -_".contains(c));
    ok.then(|| format!("{}.{ext}", stem.trim()))
}
/// A name that is free: "x.csv", then "x 2.csv".
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "txt"));
    let mut p = dir.join(name);
    let mut i = 2;
    while p.exists() {
        p = dir.join(format!("{stem} {i}.{ext}"));
        i += 1;
    }
    p
}
/// Saves a report in Downloads and opens it. Never overwrites.
pub fn save_report(app: &AppHandle, name: &str, text: &str) -> Result<Value, String> {
    let name = file_name(name).ok_or("This name is not allowed.")?;
    if text.len() > 5_000_000 {
        return Err("The report is too large.".into());
    }
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let f = free_name(&dir, &name);
    std::fs::write(&f, text).map_err(|e| e.to_string())?;
    let shown = f.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or(name);
    // a settings file is for another computer, there is nothing to look at
    let opened = !shown.ends_with(".json") && open(&f.to_string_lossy()).is_ok();
    Ok(json!({ "file": shown, "opened": opened }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_listed_ports_get_an_address() {
        let c = json!([{ "ports": ["8080", "443"] }, { "ports": [] }]);
        assert_eq!(address("http://192.168.1.10:30580", 8080, &c).as_deref(), Some("http://192.168.1.10:8080/"));
        assert_eq!(address("http://nas.ts.net:30580", 443, &c).as_deref(), Some("https://nas.ts.net/"));
        assert_eq!(address("http://192.168.1.10:30580", 22, &c), None);
        assert_eq!(address("http://192.168.1.10:30580", 8080, &Value::Null), None);
    }
    #[test]
    fn report_names_stay_in_the_folder_and_never_overwrite() {
        assert_eq!(file_name("NAS report 2026-12-25.html").as_deref(), Some("NAS report 2026-12-25.html"));
        for bad in ["../x.html", "a\\b.csv", "x.exe", ".html", "a/b.html", "x"] {
            assert_eq!(file_name(bad), None, "{bad}");
        }
        let d = std::env::temp_dir().join(format!("nasmon_rep_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.csv"), "1").unwrap();
        assert_eq!(free_name(&d, "a.csv"), d.join("a 2.csv"));
        assert_eq!(free_name(&d, "b.csv"), d.join("b.csv"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
