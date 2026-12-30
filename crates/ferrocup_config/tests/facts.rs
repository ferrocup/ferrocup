//! Which `ferrocup.toml` applies to a path, and the words for a path that has no settings.
#![expect(
    clippy::unwrap_used,
    clippy::needless_raw_string_hashes,
    reason = "a helper that can't build its input fails the test, and expect-test writes every snapshot with hashes"
)]

use std::sync::Arc;

use expect_test::{Expect, expect};
use ferrocup_config::{
    FERROCUP_VERSION, FactsError, FactsErrorKind, FactsWarning, Kind, NoSettings, ReadFailure,
    TextPath, closest, read,
};
use ferrocup_diagnostics::{Diagnostic, Subject, to_text};
use ferrocup_text::SourceText;

fn path(text: &str) -> TextPath {
    TextPath::new(text).unwrap()
}

#[track_caller]
fn check(subject: Subject<'_>, diagnostics: &[Diagnostic], expected: &Expect) {
    let shown = to_text(subject, diagnostics, 0).unwrap().text;
    expected.assert_eq(&shown.replace(FERROCUP_VERSION, "VERSION"));
}

#[track_caller]
fn check_no_settings(reason: &NoSettings, expected: &Expect) {
    check(
        reason.subject("a/A.java"),
        &reason.to_diagnostics(),
        expected,
    );
}

#[test]
fn the_deepest_file_at_or_above_a_path_applies() {
    let folders = ["a/b", "", "a", "a/b/c/d", "ab"].map(path);
    let find = |text: &str, kind| closest(&folders, &path(text), kind).map(TextPath::as_str);
    assert_eq!(find("a/b/c/A.java", Kind::File), Some("a/b"));
    assert_eq!(find("a/A.java", Kind::File), Some("a"));
    assert_eq!(find("abc/A.java", Kind::File), Some(""));
    assert_eq!(find("a/b/c/d", Kind::Folder), Some("a/b/c/d"));
    assert_eq!(find("", Kind::Folder), Some(""));
}

#[test]
fn a_file_is_not_a_folder_that_holds_one() {
    let folders = ["a"].map(path);
    assert_eq!(closest(&folders, &path("a"), Kind::File), None);
    assert_eq!(
        closest(&folders, &path("a"), Kind::Folder),
        Some(&folders[0])
    );
}

#[test]
fn no_file_applies_to_a_path_beside_it() {
    let folders = ["a/b"].map(path);
    for text in ["a", "a/c", "b", ""] {
        assert_eq!(closest(&folders, &path(text), Kind::Folder), None, "{text}");
    }
}

#[test]
fn a_path_with_no_ferrocup_toml() {
    check_no_settings(
        &NoSettings::NoFile,
        &expect![[r#"
            a/A.java: error: no `ferrocup.toml` is at or above this path
              = help: create one in the top folder of the project, with the lines `java-version = 17` and `ferrocup-version = "VERSION"`
        "#]],
    );
}

#[test]
fn a_ferrocup_toml_with_problems() {
    let text = SourceText::from_string("java-version = 7\n".to_owned()).unwrap();
    let problems = read(&text).problems().to_vec();
    check_no_settings(
        &NoSettings::Problems {
            path: "a/ferrocup.toml".to_owned(),
            text: Arc::new(text),
            problems,
        },
        &expect![[r#"
            a/ferrocup.toml: error: `ferrocup-version` is missing
              = help: add it above the first table, such as `ferrocup-version = "VERSION"`

            a/ferrocup.toml:1:16: error: `java-version` is `7`, and Java 8 is the oldest version that Ferrocup reads
              |
            1 | java-version = 7
              |                ^
              = help: the versions are 8 to 27, such as `java-version = 17`
        "#]],
    );
}

#[test]
fn a_ferrocup_toml_with_more_problems_than_are_shown() {
    let shown = |unknown: usize, more: &str| {
        let keys: Vec<String> = (1..=unknown).map(|key| format!("k{key} = 1\n")).collect();
        let text = format!(
            "java-version = 17\nferrocup-version = \"{FERROCUP_VERSION}\"\n{}{more}",
            keys.concat()
        );
        let text = SourceText::from_string(text).unwrap();
        let problems = read(&text).problems().to_vec();
        let count = problems.len();
        let reason = NoSettings::Problems {
            path: "ferrocup.toml".to_owned(),
            text: Arc::new(text),
            problems,
        };
        let shown = to_text(reason.subject(""), &reason.to_diagnostics(), 0).unwrap();
        let last = shown.text.lines().last().unwrap().to_owned();
        (count, shown.text.matches(": error: ").count(), last)
    };
    let last = |message: &str| format!("ferrocup.toml: error: {message}");
    let (count, headers, line) = shown(100, "");
    assert_eq!((count, headers), (100, 100));
    assert!(!line.contains("more problem"), "{line}");
    let one = last("1 more problem is not shown");
    assert_eq!(shown(101, ""), (101, 101, one.clone()));
    let many = last("4900 more problems are not shown");
    assert_eq!(shown(5_000, ""), (5_000, 101, many));
    // The last one that is shown and the first that is not are at the same place.
    let marker = "[formatter]\noff-marker = \" */ \"\n";
    assert_eq!(shown(99, marker), (101, 101, one));
}

#[test]
fn a_ferrocup_toml_that_is_refused() {
    for (bytes, expected) in [
        (
            &b"\xEF\xBB\xBFa = 1\n"[..],
            expect![[r#"
            a/ferrocup.toml: error: this file starts with a byte-order mark
              = help: save it as UTF-8 without a byte-order mark
        "#]],
        ),
        (
            &b"a = 1\nb = '\xFF'\n"[..],
            expect![[r#"
            a/ferrocup.toml: error: this file is not UTF-8: byte 6 of line 2 is not part of a character
              = help: save it as UTF-8
        "#]],
        ),
    ] {
        let error = SourceText::from_bytes(bytes.to_vec()).unwrap_err();
        let path = "a/ferrocup.toml".to_owned();
        check_no_settings(&NoSettings::Refused { path, error }, &expected);
    }
    let error = ferrocup_text::TextError::TooLarge { len: 5_000_000_000 };
    let path = "a/ferrocup.toml".to_owned();
    check_no_settings(
        &NoSettings::Refused { path, error },
        &expect![[r#"
        a/ferrocup.toml: error: this file has 5000000000 bytes, and Ferrocup reads at most 4294967295
    "#]],
    );
}

#[test]
fn facts_that_cannot_be_given() {
    for (path, kind, expected) in [
        (
            "a/ferrocup.toml",
            FactsErrorKind::Configuration(ReadFailure::PermissionDenied),
            expect![[r#"
                a/ferrocup.toml: error: cannot read this `ferrocup.toml`: permission is denied
            "#]],
        ),
        (
            "a/ferrocup.toml",
            FactsErrorKind::Configuration(ReadFailure::WrongKind),
            expect![[r#"
                a/ferrocup.toml: error: cannot read this `ferrocup.toml`: it is not a file
            "#]],
        ),
        (
            "a/.gitignore",
            FactsErrorKind::Gitignore(ReadFailure::TooLarge),
            expect![[r#"
                a/.gitignore: error: cannot read this `.gitignore`: it is too large
            "#]],
        ),
        (
            "a/.gitignore",
            FactsErrorKind::Gitignore(ReadFailure::NotFound),
            expect![[r#"
                a/.gitignore: error: cannot read this `.gitignore`: it is no longer there
            "#]],
        ),
        (
            "a",
            FactsErrorKind::Folder(ReadFailure::Other),
            expect![[r#"
                a: error: cannot look into this folder: the system reports an error
            "#]],
        ),
        (
            "a/ferrocup.toml",
            FactsErrorKind::Configuration(ReadFailure::InUse),
            expect![[r#"
                a/ferrocup.toml: error: cannot read this `ferrocup.toml`: another program holds it
            "#]],
        ),
        (
            "a/A.java",
            FactsErrorKind::Folder(ReadFailure::WrongKind),
            expect![[r#"
                a/A.java: error: cannot look into this folder: it is not a folder
            "#]],
        ),
    ] {
        let error = FactsError {
            path: path.to_owned(),
            kind,
        };
        check(error.subject(), &[error.to_diagnostic()], &expected);
    }
}

#[test]
fn a_gitignore_that_is_a_link() {
    let warning = FactsWarning::LinkedGitignore {
        path: "a/.gitignore".to_owned(),
    };
    check(
        warning.subject(),
        &[warning.to_diagnostic()],
        &expect![[r#"
            a/.gitignore: warning: this `.gitignore` is a symbolic link, so it is not read
              = note: Git does not read one that is a link either
              = help: put a file in its place
        "#]],
    );
}
