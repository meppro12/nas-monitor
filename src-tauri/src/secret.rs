//! The NAS Agent key: set once in Settings, kept in Windows Credential Manager, never sent to the window.

pub const UNAVAILABLE: &str = "Credential Manager not available, try again";

#[cfg(windows)]
fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("NAS Monitor", "nas-agent-key").map_err(|_| UNAVAILABLE.to_string())
}

/// Ok(None): no key stored yet. Err: Credential Manager itself failed (not the same as a missing key).
#[cfg(windows)]
pub fn get() -> Result<Option<String>, String> {
    match entry()?.get_password() {
        Ok(k) => Ok(Some(k).filter(|k| !k.trim().is_empty())),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(UNAVAILABLE.to_string()),
    }
}

/// Forget the stored key (the agent address changed: the key must be pasted again).
#[cfg(windows)]
pub fn clear() -> Result<(), String> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(UNAVAILABLE.to_string()),
    }
}

#[cfg(windows)]
pub fn set(key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() || key.len() > 512 {
        return Err("The key is empty or too long.".into());
    }
    entry()?.set_password(key).map_err(|_| UNAVAILABLE.to_string())
}

// Other systems (tests and checks on the server): memory only.
#[cfg(not(windows))]
static KEY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

#[cfg(not(windows))]
pub fn get() -> Result<Option<String>, String> {
    Ok(KEY.lock().map_err(|_| UNAVAILABLE.to_string())?.clone())
}

#[cfg(not(windows))]
pub fn clear() -> Result<(), String> {
    *KEY.lock().map_err(|_| UNAVAILABLE.to_string())? = None;
    Ok(())
}

#[cfg(not(windows))]
pub fn set(key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() || key.len() > 512 {
        return Err("The key is empty or too long.".into());
    }
    *KEY.lock().map_err(|e| e.to_string())? = Some(key.to_string());
    Ok(())
}
