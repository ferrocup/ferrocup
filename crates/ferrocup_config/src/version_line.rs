//! The line that sets `ferrocup-version`, as a reader without a TOML parser finds it.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

/// The version of Ferrocup that reads a file. Every crate has the one version of the workspace, so
/// it is the version of the `ferr` this crate is built into.
pub const FERROCUP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The regular expression that an editor's extension and a build tool find `ferrocup-version` with.
/// They copy it from `docs/design/config.md`.
///
/// It is searched for in the whole text, with no flag, and the first match counts. Its one group is
/// the version. It is written without `.`, and without `^` or `$` at the ends of lines, because
/// engines differ on which characters end a line.
pub const FERROCUP_VERSION_EXPRESSION: &str = r#"(?:^|\n)[ \t]*ferrocup-version[ \t]*=[ \t]*"((?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*))"[ \t]*(?:#[^\n]*)?\r?(?:\n|$)"#;

#[expect(
    clippy::expect_used,
    reason = "the expression is a constant, and every test of this crate that reads a file compiles it"
)]
static EXPRESSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(FERROCUP_VERSION_EXPRESSION).expect("the expression for the line is valid")
});

/// Where the key is on the first line that has the fixed form, whatever that line is a part of.
pub(crate) fn first_line_of_the_form(text: &str) -> Option<Range<usize>> {
    const KEY: &str = "ferrocup-version";
    let found = EXPRESSION.find(text)?;
    // Only a line feed, spaces and tabs come before the key in a match.
    let start = found.start() + found.as_str().find(KEY)?;
    Some(start..start + KEY.len())
}

/// Whether `version` is one exact version: three decimal numbers with no leading zero, joined by
/// full stops, as `docs/design/release.md` says.
pub(crate) fn is_exact(version: &str) -> bool {
    let numbers: Vec<&str> = version.split('.').collect();
    numbers.len() == 3
        && numbers.iter().all(|number| {
            !number.is_empty()
                && number.bytes().all(|byte| byte.is_ascii_digit())
                && (*number == "0" || !number.starts_with('0'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The version that the expression gives, as another reader would take it.
    fn found(text: &str) -> Option<String> {
        EXPRESSION
            .captures(text)
            .map(|captures| captures[1].to_owned())
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test reads the document that others copy the expression from"
    )]
    fn the_design_document_holds_the_expression() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/design/config.md");
        let document = std::fs::read_to_string(path).unwrap();
        let block = format!("```text\n{FERROCUP_VERSION_EXPRESSION}\n```");
        assert!(document.contains(&block), "{block}");
    }

    #[test]
    fn the_running_version_is_exact() {
        assert!(is_exact(FERROCUP_VERSION));
    }

    #[test]
    fn the_fixed_form_is_found() {
        for line in [
            "ferrocup-version = \"0.3.0\"",
            "ferrocup-version=\"0.3.0\"",
            " \t ferrocup-version\t=\t\"0.3.0\" \t",
            "ferrocup-version = \"0.3.0\" # why",
            "ferrocup-version = \"0.3.0\"# a \u{2028} b",
        ] {
            for ending in ["", "\n", "\r\n", "\njava-version = 17\n"] {
                for before in ["", "\n", "java-version = 17\r\n", "# a comment\n\n"] {
                    let text = format!("{before}{line}{ending}");
                    assert_eq!(found(&text).as_deref(), Some("0.3.0"), "{text:?}");
                    let key = first_line_of_the_form(&text).unwrap();
                    assert_eq!(text.get(key), Some("ferrocup-version"));
                }
            }
        }
    }

    #[test]
    fn another_form_is_not_found() {
        for line in [
            "",
            "\"ferrocup-version\" = \"0.3.0\"",
            "ferrocup-version = '0.3.0'",
            "ferrocup-version = \"\"\"0.3.0\"\"\"",
            "ferrocup-version = \"0.3\"",
            "ferrocup-version = \"0.3.0.1\"",
            "ferrocup-version = \"00.3.0\"",
            "ferrocup-version = \"0.3.0-rc.1\"",
            "ferrocup-version = \"^0.3.0\"",
            "ferrocup-version = \" 0.3.0\"",
            "ferrocup-version = \"0.3.0\" x",
            "ferrocup-version = \"0.3.0\"\u{2028}",
            "ferrocup-version = 0.3",
            "ferrocup-versions = \"0.3.0\"",
            "x ferrocup-version = \"0.3.0\"",
            "# ferrocup-version = \"0.3.0\"",
            "java-version = 17\rferrocup-version = \"0.3.0\"",
        ] {
            assert_eq!(found(&format!("{line}\n")), None, "{line:?}");
        }
    }

    #[test]
    fn the_first_match_counts() {
        let text = "ferrocup-version = \"0.1\"\nferrocup-version = \"0.2.0\"\nferrocup-version = \"0.3.0\"\n";
        assert_eq!(found(text).as_deref(), Some("0.2.0"));
        assert_eq!(first_line_of_the_form(text), Some(25..41));
    }

    #[test]
    fn an_exact_version_is_three_numbers() {
        for version in ["0.0.0", "0.3.0", "10.20.30", "1.0.99999999999999999999999"] {
            assert!(is_exact(version), "{version:?}");
        }
        for version in [
            "",
            ".",
            "..",
            "0.3",
            "0.3.0.0",
            "0.3.",
            "v0.3.0",
            "0.3.x",
            "0.03.0",
            "0.3.00",
            "+1.0.0",
            "0.3.0 ",
            "0.3.0-rc.1",
            "0.3.0+1",
            ">=0.3.0",
            "٠.٣.٠",
        ] {
            assert!(!is_exact(version), "{version:?}");
        }
    }
}
