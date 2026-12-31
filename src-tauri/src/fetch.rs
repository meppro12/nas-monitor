//! Finds the setup files in a folder, copies one safely, and says if it carries the same signature as this app.
use std::path::{Path, PathBuf};

/// The thumbprint in the two lines "status, thumbprint" of a signature, whatever the status is. None when unsigned.
pub fn thumbprint(output: &str) -> Option<String> {
    let mut lines = output.lines().map(str::trim).filter(|l| !l.is_empty());
    let (_, t, more) = (lines.next()?, lines.next()?, lines.next());
    (more.is_none() && t.len() == 40 && t.chars().all(|c| c.is_ascii_hexdigit())).then(|| t.to_uppercase())
}

/// Names of the files directly in `dir` that start with "NAS Monitor Setup " and end with ".exe", sorted.
/// Folders are left out. A folder that cannot be read is an Err with a short text.
pub fn setups(dir: &Path) -> Result<Vec<String>, String> {
    let mut entries = Vec::new();
    let dir_entries = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in dir_entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.starts_with("NAS Monitor Setup ") && name.ends_with(".exe") {
                    entries.push(name.to_string());
                }
            }
        }
    }
    entries.sort();
    Ok(entries)

}

/// Copies `from` to `to` and returns the number of bytes. First writes to the same path with ".part" added to the
/// full file name, checks that its size equals the size of `from`, then renames it to `to`.
/// An existing `to` is replaced. An empty `from` is an Err. On any Err no ".part" file is left.
pub fn copy_checked(from: &Path, to: &Path) -> Result<u64, String> {
    let from_metadata = std::fs::metadata(from).map_err(|e| e.to_string())?;
    let from_size = from_metadata.len();
    if from_size == 0 {
        return Err("Empty from".to_string());
    }

    let part_path = to.to_path_buf();
    let mut path_str = part_path.to_string_lossy().to_string();
    path_str.push_str(".part");
    let part_path = std::path::PathBuf::from(path_str);

    let copy_res = std::fs::copy(from, &part_path);
    if let Err(e) = copy_res {
        std::fs::remove_file(&part_path).ok();
        return Err(e.to_string());
    }
 
    let part_metadata = std::fs::metadata(&part_path).map_err(|e| {
        std::fs::remove_file(&part_path).ok();
        e.to_string()
    })?;
    if part_metadata.len() != from_size {
        std::fs::remove_file(&part_path).ok();
        return Err("Size mismatch".to_string());
    }

    if let Err(e) = std::fs::rename(&part_path, to) {
        std::fs::remove_file(&part_path).ok();
        return Err(e.to_string());
    }
    Ok(from_size)

}

/// `output` holds two lines: the signature status, then the thumbprint. True only when there are exactly two lines
/// that are not blank, the first is "Valid" and the second is `thumb` (upper or lower case). Spaces and \r around a
/// line do not matter.
pub fn signed_like(output: &str, thumb: &str) -> bool {
    let lines: Vec<&str> = output.lines().collect();
    let mut cleaned_lines = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            cleaned_lines.push(trimmed);
        }
    }

    if cleaned_lines.len() != 2 {
        return false;
    }

    let first_line = cleaned_lines[0];
    let second_line = cleaned_lines[1].to_lowercase();

    let is_valid = first_line == "Valid";
    let is_thumb = !thumb.is_empty() && second_line == thumb.to_lowercase();

    is_valid && is_thumb
}

pub const NOT_SAME: &str = "The setup was not started: Windows does not confirm that it is signed by the maker of this app.";

/// Finds, copies and checks an update.
/// 1. Names from setups(share). 2. The one to take from crate::update::newest(current, &names); None gives Ok(None).
/// 3. Creates the folder `local` when it is missing and copies the setup into it under the same name with copy_checked.
/// 4. Calls check with the path of the local copy. When signed_like says yes to its text: Ok(Some(local path)).
/// 5. Otherwise deletes the local copy and returns Err(NOT_SAME).
///
/// Never changes anything in `share`.
pub fn prepare(share: &Path, local: &Path, current: &str, thumb: &str, check: &dyn Fn(&Path) -> String) -> Result<Option<PathBuf>, String> {
    let names = setups(share)?;
    match crate::update::newest(current, &names) {
        None => Ok(None),
        Some(name) => {
            std::fs::create_dir_all(local).map_err(|e| e.to_string())?;
            let dest = local.join(name);
            copy_checked(&share.join(name), &dest)?;
            if signed_like(&check(&dest), thumb) {
                Ok(Some(dest))
            } else {
                std::fs::remove_file(&dest).ok();
                Err(NOT_SAME.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const THUMB: &str = "00112233445566778899AABBCCDDEEFF00112233";

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nas_fetch_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn lists_only_setup_files() {
        let d = folder("list");
        for n in ["NAS Monitor Setup 4.3.1.exe", "NAS Monitor Setup 4.3.0.exe", "other.exe", "NAS Monitor Setup 4.3.1.exe.part", "note.txt"] {
            fs::write(d.join(n), "x").unwrap();
        }
        fs::create_dir(d.join("NAS Monitor Setup 9.9.9.exe")).unwrap();
        assert_eq!(setups(&d).unwrap(), ["NAS Monitor Setup 4.3.0.exe", "NAS Monitor Setup 4.3.1.exe"]);
        assert!(setups(&d.join("missing")).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn copies_and_replaces() {
        let d = folder("copy");
        let (a, b) = (d.join("a.exe"), d.join("b.exe"));
        fs::write(&a, "new content").unwrap();
        fs::write(&b, "old").unwrap();
        assert_eq!(copy_checked(&a, &b), Ok(11));
        assert_eq!(fs::read_to_string(&b).unwrap(), "new content");
        assert!(!d.join("b.exe.part").exists());
        assert!(a.exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_bad_copy_leaves_nothing_and_keeps_the_old_file() {
        let d = folder("bad");
        let (empty, b) = (d.join("empty.exe"), d.join("b.exe"));
        fs::write(&empty, "").unwrap();
        fs::write(&b, "old").unwrap();
        assert!(copy_checked(&empty, &b).is_err());
        assert!(copy_checked(&d.join("missing.exe"), &b).is_err());
        assert!(copy_checked(&d, &b).is_err());
        assert!(!d.join("b.exe.part").exists());
        assert_eq!(fs::read_to_string(&b).unwrap(), "old");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn accepts_only_my_signature() {
        assert!(signed_like("Valid\r\n00112233445566778899AABBCCDDEEFF00112233\r\n", THUMB));
        assert!(signed_like("\n  Valid \n\n 00112233445566778899aabbccddeeff00112233 \n", THUMB));
        for bad in [
            "",
            "Valid",
            "Valid\n",
            "00112233445566778899AABBCCDDEEFF00112233\nValid",
            "NotSigned\n00112233445566778899AABBCCDDEEFF00112233",
            "UnknownError\n00112233445566778899AABBCCDDEEFF00112233",
            "NotValid\n00112233445566778899AABBCCDDEEFF00112233",
            "valid\n00112233445566778899AABBCCDDEEFF00112233",
            "Valid\n813933191D81AA1ADE5702E3464351E9829CBDBA",
            "Valid\n00112233445566778899AABBCCDDEEFF001122330",
            "Valid\n00112233445566778899AABBCCDDEEFF00112233\nextra",
        ] {
            assert!(!signed_like(bad, THUMB), "{bad:?}");
        }
    }

    #[test]
    fn a_failed_rename_leaves_no_part_file() {
        let d = folder("rename");
        let (a, b) = (d.join("a.exe"), d.join("b.exe"));
        fs::write(&a, "new content").unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(b.join("inside.txt"), "x").unwrap();
        assert!(copy_checked(&a, &b).is_err());
        assert!(!d.join("b.exe.part").exists());
        assert!(b.join("inside.txt").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn prepares_the_newest_signed_setup() {
        let d = folder("prepare");
        let (share, local) = (d.join("share"), d.join("local"));
        fs::create_dir(&share).unwrap();
        fs::write(share.join("NAS Monitor Setup 4.9.0.exe"), "nine").unwrap();
        fs::write(share.join("NAS Monitor Setup 4.10.0.exe"), "ten").unwrap();
        let want = local.join("NAS Monitor Setup 4.10.0.exe");
        let good = |p: &Path| { assert_eq!(p, want); assert!(p.exists()); format!("Valid\r\n{THUMB}\r\n") };
        assert_eq!(prepare(&share, &local, "4.3.0", THUMB, &good), Ok(Some(want.clone())));
        assert_eq!(fs::read_to_string(&want).unwrap(), "ten");
        assert_eq!(prepare(&share, &local, "4.10.0", THUMB, &|_: &Path| panic!("nothing to check")), Ok(None));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_setup_without_my_signature_is_removed_from_the_laptop_only() {
        let d = folder("unsigned");
        let (share, local) = (d.join("share"), d.join("local"));
        fs::create_dir(&share).unwrap();
        let name = "NAS Monitor Setup 4.10.0.exe";
        fs::write(share.join(name), "ten").unwrap();
        assert!(prepare(&share, &local, "4.3.0", THUMB, &|_: &Path| format!("NotSigned\n{THUMB}")).is_err());
        assert!(!local.join(name).exists());
        assert!(share.join(name).exists());
        assert!(prepare(&d.join("missing"), &local, "4.3.0", THUMB, &|_: &Path| String::new()).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn only_the_same_certificate_counts() {
        assert_eq!(thumbprint(&format!("UnknownError\r\n{}\r\n", THUMB.to_lowercase())).as_deref(), Some(THUMB));
        assert_eq!(thumbprint("NotSigned\r\n"), None);
        assert_eq!(thumbprint("Valid\nshort"), None);
        assert!(!signed_like("Valid\n", ""));
        assert!(!signed_like(&format!("Valid\n{THUMB}"), "FF112233445566778899AABBCCDDEEFF00112233"));
    }
}
