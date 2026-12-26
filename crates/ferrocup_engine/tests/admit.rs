//! Whether a path is read, for each order in which its facts can answer.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::needless_raw_string_hashes,
    reason = "a helper that can't build its input fails the test, and expect-test writes every snapshot with hashes"
)]

use std::sync::Arc;

use expect_test::{Expect, expect};
use ferrocup_config::{
    FERROCUP_VERSION, Kind, NoSettings, PathFacts, PatternList, Settings, TextPath, left_out, read,
};
use ferrocup_diagnostics::to_text;
use ferrocup_engine::{Admission, Reason, Skipped, admit};
use ferrocup_text::{SourceText, TextError};

/// The folder that the `ferrocup.toml` and the `.gitignore` file are in.
static TOP: TextPath = TextPath::TOP;

fn text(text: &str) -> Arc<SourceText> {
    Arc::new(SourceText::from_string(text.to_owned()).unwrap())
}

/// A `ferrocup.toml` that leaves out `gen/`, and takes `*.jav` with the Java files.
fn settings() -> Settings {
    let toml = format!(
        "java-version = 17\nferrocup-version = \"{FERROCUP_VERSION}\"\n\
         include = [\"*.java\", \"*.jav\"]\nexclude = [\"/gen/\"]\n"
    );
    let file = read(&text(&toml));
    assert_eq!(file.problems(), []);
    file.settings().unwrap().clone()
}

fn with_problems() -> NoSettings {
    let text = text("java-version = 7\n");
    NoSettings::Problems {
        path: "ferrocup.toml".to_owned(),
        problems: read(&text).problems().to_vec(),
        text,
    }
}

/// What [`admit`] says of a path. Its facts are worked out as they are for a file on the disk, with
/// the settings in the top folder, and a `.gitignore` file there that ignores `build/`.
fn admitted<'a>(path: &str, settings: Result<&'a Settings, &'a NoSettings>) -> Admission<'a> {
    let path = TextPath::new(path).unwrap();
    let gitignore = PatternList::from_gitignore(b"build/\n");
    let facts = PathFacts {
        settings,
        settings_from: settings.is_ok().then_some(&TOP),
        left_out: left_out(
            settings.ok().map(|settings| (&TOP, settings)),
            &path,
            Kind::File,
            &[(&TOP, &gitignore)],
        ),
    };
    admit(&facts)
}

#[test]
fn a_path_that_nothing_leaves_out_is_read_with_its_settings() {
    let settings = settings();
    for path in ["A.java", "src/A.java", "src/A.jav"] {
        assert_eq!(admitted(path, Ok(&settings)), Admission::Read(&settings));
    }
}

#[test]
fn what_leaves_a_path_out_is_asked_in_order() {
    let settings = settings();
    for (path, skipped) in [
        ("build/A.java", Skipped::Ignored),
        ("build/notes.txt", Skipped::Ignored),
        ("notes.txt", Skipped::NotIncluded),
        ("gen/A.java", Skipped::Excluded),
        ("gen/notes.txt", Skipped::Excluded),
        ("gen/build/A.java", Skipped::Ignored),
    ] {
        assert_eq!(
            admitted(path, Ok(&settings)),
            Admission::Skip(skipped),
            "{path}"
        );
    }
}

#[test]
fn a_path_without_settings_is_reported_only_when_nothing_leaves_it_out() {
    let refused = NoSettings::Refused {
        path: "ferrocup.toml".to_owned(),
        error: TextError::ByteOrderMark,
    };
    for reason in [NoSettings::NoFile, with_problems(), refused] {
        for (path, skipped) in [
            ("build/A.java", Skipped::Ignored),
            ("notes.txt", Skipped::NotIncluded),
            // The `include` that would take it can't be read.
            ("A.jav", Skipped::NotIncluded),
        ] {
            assert_eq!(admitted(path, Err(&reason)), Admission::Skip(skipped));
        }
        // Nor can the `exclude` that would leave this one out.
        for path in ["A.java", "gen/A.java"] {
            let Admission::Report(reported) = admitted(path, Err(&reason)) else {
                panic!("{path} is reported");
            };
            assert_eq!(reported.reason(), Reason::NoSettings);
        }
    }
}

/// Checks what is shown for `src/A.java`, and which `ferrocup.toml` it is about.
#[track_caller]
fn check_report(reason: &NoSettings, configuration: Option<&str>, expected: &Expect) {
    let Admission::Report(reported) = admitted("src/A.java", Err(reason)) else {
        panic!("a path without settings is reported");
    };
    assert_eq!(reported.configuration(), configuration);
    let java = text("class A {}\n");
    let shown = |java| {
        let subject = reported.subject("src/A.java", java);
        to_text(subject, reported.diagnostics(), 0).unwrap().text
    };
    // A diagnostic about the whole file is shown the same with the file's text.
    assert_eq!(shown(Some(&java)), shown(None));
    expected.assert_eq(&shown(None).replace(FERROCUP_VERSION, "VERSION"));
}

#[test]
fn a_report_is_about_the_file_that_is_wrong() {
    check_report(
        &NoSettings::NoFile,
        None,
        &expect![[r#"
        src/A.java: error: no `ferrocup.toml` is at or above this path
          = help: create one in the top folder of the project, with the lines `java-version = 17` and `ferrocup-version = "VERSION"`
    "#]],
    );
    check_report(
        &with_problems(),
        Some("ferrocup.toml"),
        &expect![[r#"
        ferrocup.toml: error: `ferrocup-version` is missing
          = help: add it above the first table, such as `ferrocup-version = "VERSION"`

        ferrocup.toml:1:16: error: `java-version` is `7`, and Java 8 is the oldest version that Ferrocup reads
          |
        1 | java-version = 7
          |                ^
          = help: the versions are 8 to 27, such as `java-version = 17`
    "#]],
    );
    check_report(
        &NoSettings::Refused {
            path: "ferrocup.toml".to_owned(),
            error: TextError::ByteOrderMark,
        },
        Some("ferrocup.toml"),
        &expect![[r#"
            ferrocup.toml: error: this file starts with a byte-order mark
              = help: save it as UTF-8 without a byte-order mark
        "#]],
    );
}
