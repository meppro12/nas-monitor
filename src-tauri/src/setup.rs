//! Looks for a newer setup in the folder chosen in Settings and starts it after its signature was checked:
//! it must be valid in Windows and made with the same certificate as this app.

use crate::{fetch, prefs, update};
use serde_json::Value;
use std::path::Path;
use tauri::{AppHandle, Manager};

#[cfg(windows)]
const SIGNATURE: &str = "$s = Get-AuthenticodeSignature -LiteralPath $env:NAS_SETUP; $s.Status; $s.SignerCertificate.Thumbprint";

fn signature(file: &Path) -> String {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        match Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", SIGNATURE])
            .env("NAS_SETUP", file)
            .creation_flags(0x0800_0000)
            .stdin(Stdio::null())
            .output()
        {
            Ok(output) => String::from_utf8_lossy(&output.stdout).to_string(),
            Err(_) => String::new(),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        String::new()
    }
}

fn folder(app: &AppHandle) -> String {
    prefs::load(app)["updateFolder"].as_str().unwrap_or("").to_string()
}

fn version(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

pub async fn look(app: &AppHandle) -> Result<Value, String> {
    let (current, from) = (version(app), folder(app));
    if from.is_empty() {
        return Ok(serde_json::json!({ "current": current, "newer": null, "error": null, "folder": false }));
    }
    let setups = tauri::async_runtime::spawn_blocking(move || {
        fetch::setups(Path::new(&from))
    }).await.map_err(|e| e.to_string())?;
    match setups {
        Err(e) => Ok(serde_json::json!({ "current": current, "newer": null, "error": format!("The update folder does not answer: {e}") })),
        Ok(names) => {
            let newer = update::newest(&current, &names)
                .and_then(|name| name.strip_prefix("NAS Monitor Setup ").and_then(|s| s.strip_suffix(".exe")))
                .map(|v| v.to_string());
            Ok(serde_json::json!({ "current": current, "newer": newer, "error": null }))
        }
    }
}

pub async fn start(app: &AppHandle) -> Result<(), String> {
    let local = app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("updates");
    let (current, from) = (version(app), folder(app));
    if from.is_empty() {
        return Err("Choose the update folder in Settings first.".to_string());
    }
    match tauri::async_runtime::spawn_blocking(move || {
        let own = std::env::current_exe().ok().and_then(|e| fetch::thumbprint(&signature(&e)))
            .ok_or("This copy of the app is not signed, so it cannot update itself. Install the new version by hand.")?;
        fetch::prepare(Path::new(&from), &local, &current, &own, &signature)
    }).await.map_err(|e| e.to_string())? {
        Ok(None) => Err("There is no newer version.".to_string()),
        Ok(Some(file)) => {
            std::process::Command::new(&file).arg("/UPDATE").spawn().map_err(|e| e.to_string())?;
            Ok(())
        }
        Err(e) => Err(e),
    }
}
