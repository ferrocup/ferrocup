//! The version of a release.

/// Whether `text` is three decimal numbers with no leading zero, such as `1.2.0`.
pub(crate) fn is_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_digit())
                && (*part == "0" || !part.starts_with('0'))
        })
}

/// The version in the root `Cargo.toml`: the `version` line of its `[workspace.package]`.
pub(crate) fn of_workspace(cargo_toml: &str) -> Option<&str> {
    cargo_toml
        .lines()
        .skip_while(|line| *line != "[workspace.package]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_three_plain_numbers_are_a_version() {
        for good in ["0.0.1", "1.2.0", "10.20.30"] {
            assert!(is_version(good), "{good}");
        }
        for bad in [
            "",
            "1.2",
            "1.2.3.4",
            "v1.2.0",
            "1.2.0 ",
            "1.02.0",
            "1.2.0-rc1",
            "1..0",
            "1.2.0\n",
            "+1.2.0",
            "1.2.٣",
        ] {
            assert!(!is_version(bad), "{bad:?}");
        }
    }

    #[test]
    fn the_version_is_the_one_of_the_workspaces_packages() {
        let text = "[workspace]\nversion = \"9.9.9\"\n[workspace.package]\n# A note.\nversion = \"1.2.0\"\n";
        assert_eq!(of_workspace(text), Some("1.2.0"));
        let elsewhere = "[workspace.package]\nedition = \"2024\"\n[other]\nversion = \"1.2.0\"\n";
        assert_eq!(of_workspace(elsewhere), None);
        assert_eq!(of_workspace(""), None);
    }
}
