//! Finds a newer NAS Monitor setup file by its name.

/// Reads "X.Y.Z" as three numbers. Anything else is None.
fn triple(text: &str) -> Option<(u32, u32, u32)> {
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() == 3 && parts.iter().all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())) {
        let nums: Vec<u32> = parts.iter().filter_map(|s| s.parse().ok()).collect();
        if nums.len() == 3 {
            return Some((nums[0], nums[1], nums[2]));
        }
    }
    None
}

/// The version in exactly "NAS Monitor Setup X.Y.Z.exe". Any other name is None.
pub fn setup_version(name: &str) -> Option<(u32, u32, u32)> {
    let stripped = name.strip_prefix("NAS Monitor Setup ")?
        .strip_suffix(".exe")?;
    triple(stripped)
}

/// The name with the highest version that is higher than `current` (a bare version, "4.3.0").
pub fn newest<'a>(current: &str, names: &'a [String]) -> Option<&'a str> {
    let current_v = triple(current)?;

    names.iter()
        .filter_map(|name| {
            let version = setup_version(name)?;
            if version > current_v {
                Some((name, version))
            } else {
                None
            }
        })
        .max_by_key(|&(_, version)| version)
        .map(|(name, _)| name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(versions: &[&str]) -> Vec<String> {
        versions.iter().map(|v| format!("NAS Monitor Setup {v}.exe")).collect()
    }

    #[test]
    fn reads_a_good_name() {
        assert_eq!(setup_version("NAS Monitor Setup 1.2.3.exe"), Some((1, 2, 3)));
    }

    #[test]
    fn refuses_every_other_name() {
        for name in [
            "",
            "NAS Monitor Setup .exe",
            "NAS Monitor Setup 4.3.1",
            "NAS Monitor Setup 4.3.exe",
            "NAS Monitor Setup 4.3.1.2.exe",
            "NAS Monitor Setup 4.3.1a.exe",
            "NAS Monitor Setup +4.3.1.exe",
            "NAS Monitor Setup 4..1.exe",
            "NAS Monitor Setup 99999999999.0.0.exe",
            "nas monitor setup 4.3.1.exe",
            "..\\NAS Monitor Setup 4.3.1.exe",
            "NAS Monitor Setup 4.3.1.exe.txt",
        ] {
            assert_eq!(setup_version(name), None, "{name}");
        }
    }

    #[test]
    fn compares_as_numbers_in_any_order() {
        for versions in [["4.9.0", "4.10.0"], ["4.10.0", "4.9.0"]] {
            assert_eq!(newest("4.3.0", &list(&versions)), Some("NAS Monitor Setup 4.10.0.exe"));
        }
    }

    #[test]
    fn offers_nothing_when_nothing_is_newer() {
        let names = list(&["4.9.0", "4.10.0"]);
        assert_eq!(newest("4.10.0", &names), None);
        assert_eq!(newest("5.0.0", &names), None);
        assert_eq!(newest("4.3.0", &[]), None);
    }

    #[test]
    fn a_bad_current_version_offers_nothing() {
        assert_eq!(newest("invalid", &list(&["4.10.0"])), None);
    }
}
