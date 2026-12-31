//! "nas-agent --init": makes the access code and an empty settings file next to the program. Never replaces either.
use crate::util::*;
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;

const EXAMPLE: &str = include_str!("../agent.example.json");

fn new_file(name: &str, body: &str) -> std::io::Result<()> {
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(here(name)).and_then(|mut f| f.write_all(body.as_bytes()))
}
pub fn code() -> std::io::Result<String> {
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}
pub fn run() -> i32 {
    let fail = |what: &str, e: std::io::Error| { eprintln!("{what}: {e}"); 1 };
    if text(&here("token")).trim().is_empty() {
        let c = match code() { Ok(c) => c, Err(e) => return fail("no random numbers", e) };
        let _ = std::fs::remove_file(here("token")); // an empty one
        if let Err(e) = new_file("token", &format!("{c}\n")) { return fail("access code not saved", e); }
        println!("Access code for NAS Monitor, keep it private:\n\n    {c}\n");
    } else {
        println!("There is an access code already, in {}", here("token").display());
    }
    match new_file("agent.json", EXAMPLE) {
        Ok(()) => println!("Settings file made: {}", here("agent.json").display()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => println!("Settings file kept as it is: {}", here("agent.json").display()),
        Err(e) => return fail("settings file not saved", e),
    }
    println!("Next: start the agent at every boot, see the guide. In NAS Monitor use the address http://<this server>:30580");
    0
}

#[cfg(test)]
mod tests {
    #[test]
    fn codes_are_long_and_never_the_same() {
        let (a, b) = (super::code().unwrap(), super::code().unwrap());
        assert!(a.len() == 64 && a != b);
        assert!(serde_json::from_str::<serde_json::Value>(super::EXAMPLE).unwrap().is_object());
    }
}
