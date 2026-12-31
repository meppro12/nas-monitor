//! Theme files for the Customize panel: Documents\NAS Monitor\Themes\<name>.json.
//! Only checked names, only small JSON objects marked nasMonitorTheme 1; an existing file is never overwritten.

use serde_json::Value;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const MAX_BYTES: usize = 32 * 1024;

/// Letters, digits, spaces, hyphen and underscore; 1 to 60 characters after trimming.
pub fn safe_name(n: &str) -> Option<String> {
    let n = n.trim();
    if n.is_empty() || n.len() > 60 || n.starts_with('.') {
        return None;
    }
    if !n.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '_') {
        return None;
    }
    // Windows device names are not files: CON, PRN, AUX, NUL, COM1 to COM9, LPT1 to LPT9
    let up = n.to_ascii_uppercase();
    let dev = matches!(up.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((up.starts_with("COM") || up.starts_with("LPT")) && up.len() == 4 && up.as_bytes()[3].is_ascii_digit() && up.as_bytes()[3] != b'0');
    if dev {
        return None;
    }
    Some(n.to_string())
}

/// A theme file must be a JSON object with nasMonitorTheme 1 and a ui object, under 32 KB.
pub fn valid_theme(text: &str) -> bool {
    if text.len() > MAX_BYTES {
        return false;
    }
    match serde_json::from_str::<Value>(text) {
        Ok(v) => v.get("nasMonitorTheme").and_then(Value::as_i64) == Some(1) && v.get("ui").is_some_and(Value::is_object),
        Err(_) => false,
    }
}

fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().document_dir().map_err(|e| e.to_string())?.join("NAS Monitor").join("Themes"))
}

pub fn list(app: &AppHandle) -> Result<Vec<String>, String> {
    let d = dir(app)?;
    if !d.exists() {
        return Ok(Vec::new());
    }
    let mut names: Vec<String> = std::fs::read_dir(&d)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                return None;
            }
            p.file_stem().and_then(|s| s.to_str()).and_then(safe_name)
        })
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.truncate(100);
    Ok(names)
}

pub fn save(app: &AppHandle, name: &str, text: &str) -> Result<String, String> {
    let name = safe_name(name).ok_or("Use letters, digits, spaces or hyphens for the theme name (60 at most).")?;
    if !valid_theme(text) {
        return Err("That is not a NAS Monitor theme.".into());
    }
    let d = dir(app)?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let path = d.join(format!("{name}.json"));
    if path.exists() {
        return Err(format!("A theme named {name} exists already. Choose another name."));
    }
    let tmp = d.join(format!("{name}.json.tmp"));
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(name)
}

pub fn load(app: &AppHandle, name: &str) -> Result<String, String> {
    let name = safe_name(name).ok_or("Bad theme name.")?;
    let path = dir(app)?.join(format!("{name}.json"));
    let meta = std::fs::metadata(&path).map_err(|_| format!("Theme {name} was not found."))?;
    if meta.len() as usize > MAX_BYTES {
        return Err("That theme file is too large.".into());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    if !valid_theme(&text) {
        return Err("That file is not a NAS Monitor theme.".into());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_names_are_checked() {
        assert_eq!(safe_name("  My look 2 "), Some("My look 2".into()));
        assert_eq!(safe_name("Console"), Some("Console".into()));
        for bad in ["", "   ", "../x", "a/b", "a\\b", ".hidden", "con:", "x".repeat(61).as_str(), "nuit\u{e9}", "CON", "nul", "Aux", "com1", "LPT9"] {
            assert_eq!(safe_name(bad), None, "{bad} must be refused");
        }
    }

    #[test]
    fn theme_content_is_checked() {
        assert!(valid_theme(r#"{"nasMonitorTheme":1,"name":"a","ui":{"accent":"teal"}}"#));
        assert!(!valid_theme(r#"{"nasMonitorTheme":2,"ui":{}}"#));
        assert!(!valid_theme(r#"{"nasMonitorTheme":1,"ui":"x"}"#));
        assert!(!valid_theme("not json"));
        let big = format!(r#"{{"nasMonitorTheme":1,"ui":{{"x":"{}"}}}}"#, "a".repeat(MAX_BYTES));
        assert!(!valid_theme(&big));
    }
}
