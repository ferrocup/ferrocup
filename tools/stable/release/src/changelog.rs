//! What `CHANGELOG.md` says of a version.

/// The folder of the user guide, as a page of the repository at the tag of `version`.
fn guide(form: &str, version: &str) -> String {
    format!("https://github.com/ferrocup/ferrocup/{form}/v{version}/docs/guide")
}

/// The text under the heading of `version`, without the empty lines around it. The heading is `##`
/// and the version, which more may follow after a space, such as a date.
pub(crate) fn section(changelog: &str, version: &str) -> Option<String> {
    let mut lines = changelog.lines();
    lines.find(|line| {
        line.strip_prefix("## ")
            .is_some_and(|heading| heading.split(' ').next() == Some(version))
    })?;
    let text: Vec<&str> = lines.take_while(|line| !line.starts_with("## ")).collect();
    Some(text.join("\n").trim().to_owned())
}

/// The notes of a release: its section, which must hold something.
pub(crate) fn notes(changelog: &str, version: &str) -> Result<String, String> {
    section(changelog, version)
        .filter(|section| !section.is_empty())
        .ok_or_else(|| format!("CHANGELOG.md says nothing under `## {version}`"))
}

/// What is missing for `version` in the change log.
pub(crate) fn problem(changelog: &str, version: &str) -> Option<String> {
    let Some(section) = section(changelog, version) else {
        return Some(format!("CHANGELOG.md has no heading `## {version}`"));
    };
    let has_link = ["blob", "tree"].iter().any(|form| {
        let guide = guide(form, version);
        section.match_indices(&guide).any(|(at, _)| {
            // The folder itself, or a page in it, and not a folder whose name only starts so.
            let after = section.get(at + guide.len()..).unwrap_or_default();
            !after.starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_')
        })
    });
    (!has_link).then(|| {
        format!(
            "CHANGELOG.md has no link to the user guide at the tag under `## {version}`: {}",
            guide("tree", version)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "# Changes\n\n## 1.2.0 (2027-01-02)\n\nNew.\n\n### More\n\n\
        [Guide](https://github.com/ferrocup/ferrocup/blob/v1.2.0/docs/guide/README.md)\n\n\
        ## 1.1.0\n\nOld. [Guide](https://github.com/ferrocup/ferrocup/tree/v1.1.0/docs/guide)\n";

    #[test]
    fn the_notes_are_never_empty() {
        assert!(notes(LOG, "1.1.0").unwrap().starts_with("Old. "));
        assert!(notes(LOG, "1.3.0").is_err());
        assert!(notes("## 1.3.0\n\n## 1.2.0\n\nOld.\n", "1.3.0").is_err());
    }

    #[test]
    fn a_section_is_what_is_under_the_heading_of_its_version() {
        let section = section(LOG, "1.2.0").unwrap();
        assert!(section.starts_with("New.\n\n### More\n"), "{section}");
        assert!(section.ends_with("README.md)"), "{section}");
        assert_eq!(super::section(LOG, "1.2"), None);
        assert_eq!(super::section(LOG, "2.0"), None);
        assert_eq!(super::section("### 1.2.0\n", "1.2.0"), None);
    }

    /// Every version in the repository's own change log can be released with what is said of it.
    #[test]
    fn the_change_log_is_in_the_right_form() {
        let log = include_str!("../../../../CHANGELOG.md");
        let versions: Vec<&str> = log
            .lines()
            .filter_map(|line| line.strip_prefix("## ")?.split(' ').next())
            .collect();
        assert_ne!(versions, [""; 0]);
        for version in versions {
            assert_eq!(problem(log, version), None);
            assert!(notes(log, version).is_ok(), "{version}");
        }
    }

    #[test]
    fn a_link_may_end_a_sentence() {
        let link = guide("tree", "1.2.0");
        for after in ["", ".", ", and", ")", "/", " is it"] {
            let log = format!("## 1.2.0\nThe guide is {link}{after}\n");
            assert_eq!(problem(&log, "1.2.0"), None, "{after:?}");
        }
        for after in ["s", "-old", "_old"] {
            let log = format!("## 1.2.0\nThe guide is {link}{after}\n");
            assert!(problem(&log, "1.2.0").is_some(), "{after:?}");
        }
    }

    #[test]
    fn a_version_needs_a_heading_and_a_link_to_the_guide_at_its_own_tag() {
        assert_eq!(problem(LOG, "1.2.0"), None);
        assert_eq!(problem(LOG, "1.1.0"), None);
        assert!(problem(LOG, "1.3.0").unwrap().contains("no heading"));
        for (from, to) in [
            ("blob/v1.2.0", "blob/main"),
            ("blob/v1.2.0", "blob/v1.1.0"),
            ("guide/README.md", "guidelines"),
        ] {
            let changed = LOG.replacen(from, to, 1);
            assert!(
                problem(&changed, "1.2.0").unwrap().contains("no link"),
                "{to}"
            );
        }
    }
}
