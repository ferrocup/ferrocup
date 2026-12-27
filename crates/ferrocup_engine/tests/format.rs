//! What becomes of a text, for each thing that can be wrong with it and for each line ending.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::needless_raw_string_hashes,
    reason = "a helper that can't build its input fails the test, and expect-test writes every snapshot with hashes"
)]

use std::sync::Arc;
use std::thread;

use expect_test::{Expect, expect};
use ferrocup_config::{FERROCUP_VERSION, Settings, read};
use ferrocup_diagnostics::to_text;
use ferrocup_engine::{FileResult, Part, Reason, Reported, SYNTAX_ERRORS_SHOWN, format};
use ferrocup_java_syntax::STACK_SIZE;
use ferrocup_text::{Offset, SourceText, TextError, TextRange, apply_edits};
use proptest::prelude::*;

fn settings(java_version: u8, line_ending: &str) -> Settings {
    let toml = format!(
        "java-version = {java_version}\nferrocup-version = \"{FERROCUP_VERSION}\"\n\
         [formatter]\nline-ending = \"{line_ending}\"\n"
    );
    let file = read(&SourceText::from_string(toml).unwrap());
    assert_eq!(file.problems(), []);
    file.settings().unwrap().clone()
}

/// The result for a file of these bytes, on a thread with the stack that the engine asks for.
fn result(bytes: &[u8], settings: &Settings) -> FileResult {
    result_of(bytes, settings, Part::WholeFile)
}

fn result_of(bytes: &[u8], settings: &Settings, part: Part) -> FileResult {
    let text = SourceText::from_bytes(bytes.to_vec()).map(Arc::new);
    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, || format(text.as_ref(), settings, part))
            .unwrap()
            .join()
            .unwrap()
    })
}

fn reported(bytes: &[u8], settings: &Settings) -> Reported {
    match result(bytes, settings) {
        FileResult::Reported(reported) => reported,
        other => panic!("the file is reported, and not {other:?}"),
    }
}

/// The report as it is shown.
fn shown(bytes: &[u8], reported: &Reported) -> String {
    let text = SourceText::from_bytes(bytes.to_vec()).ok();
    let subject = reported.subject("A.java", text.as_ref());
    to_text(subject, reported.diagnostics(), 0).unwrap().text
}

#[track_caller]
fn check(bytes: &[u8], java_version: u8, reason: Reason, expected: &Expect) {
    let reported = reported(bytes, &settings(java_version, "lf"));
    assert_eq!((reported.reason(), reported.left_out()), (reason, 0));
    assert_eq!(reported.configuration(), None);
    expected.assert_eq(&shown(bytes, &reported));
}

#[test]
fn a_range_is_formatted_and_an_error_outside_it_is_reported() {
    let settings = settings(17, "lf");
    let part = Part::Range(TextRange::new(Offset::new(10), Offset::new(18)).unwrap());
    let text = "class A {\n int  a ;\n int  b ;\n}\n";
    let FileResult::Formatted { edits } = result_of(text.as_bytes(), &settings, part) else {
        panic!("the range is formatted");
    };
    let expected = "class A {\n  int a;\n int  b ;\n}\n";
    assert_eq!(apply_edits(text, &edits).unwrap(), expected);
    let text = "class A {\n int  a ;\n int  b\n}\n";
    let FileResult::Reported(reported) = result_of(text.as_bytes(), &settings, part) else {
        panic!("the file is reported");
    };
    assert_eq!(reported.reason(), Reason::SyntaxError);
}

#[test]
fn each_refused_text_is_reported() {
    check(
        b"\xEF\xBB\xBFclass A {}\n",
        17,
        Reason::Refused,
        &expect![[r#"
            A.java: error: this file starts with a byte-order mark
              = help: save it as UTF-8 without a byte-order mark
        "#]],
    );
    check(
        b"class A {}\n// caf\xE9\n",
        17,
        Reason::Refused,
        &expect![[r#"
            A.java: error: this file is not UTF-8: byte 7 of line 2 is not part of a character
              = help: save it as UTF-8
        "#]],
    );
    // No test makes a text this large.
    let error = TextError::TooLarge { len: 5_000_000_000 };
    let FileResult::Reported(reported) = format(Err(&error), &settings(17, "lf"), Part::WholeFile)
    else {
        panic!("the file is reported");
    };
    assert_eq!(reported.reason(), Reason::Refused);
    expect![[r#"
        A.java: error: this file has 5000000000 bytes, and Ferrocup reads at most 4294967295
    "#]]
    .assert_eq(&shown(b"", &reported));
}

#[test]
fn each_error_of_a_text_is_reported() {
    check(
        b"class A {\n  int a = 1\n  int = 2;\n}\n",
        17,
        Reason::SyntaxError,
        &expect![[r#"
            A.java:2:12: error: expected `;`
              |
            2 |   int a = 1
              |            ^

            A.java:3:6: error: expected a name
              |
            3 |   int = 2;
              |      ^
        "#]],
    );
}

#[test]
fn a_construct_that_is_newer_than_the_java_version_is_reported() {
    let text = b"record A(int a) {}\n";
    // The tree of such a text shows no error.
    check(
        text,
        11,
        Reason::SyntaxError,
        &expect![[r#"
        A.java:1:1: error: a record needs Java 16
          |
        1 | record A(int a) {}
          | ^^^^^^
    "#]],
    );
    assert_eq!(
        result(text, &settings(16, "lf")),
        FileResult::Formatted { edits: vec![] }
    );
}

#[test]
fn code_that_is_nested_too_deep_is_reported() {
    let deep = |levels: usize| {
        let (open, close) = ("{".repeat(levels), "}".repeat(levels));
        format!("class A {{ {{ {open}{close} }} }}\n")
    };
    let settings = settings(17, "lf");
    let reported = reported(deep(10_000).as_bytes(), &settings);
    assert_eq!(reported.reason(), Reason::SyntaxError);
    assert_eq!(
        reported.diagnostics()[0].message(),
        "this code is nested too deeply for Ferrocup to read"
    );
    assert!(matches!(
        result(deep(100).as_bytes(), &settings),
        FileResult::Formatted { .. }
    ));
}

#[test]
fn the_first_syntax_errors_are_shown_and_the_rest_are_counted() {
    let settings = settings(17, "lf");
    for (errors, left_out) in [(1, 0), (99, 0), (100, 0), (101, 1), (250, 150)] {
        // One error on each line after the first.
        let text = format!("class A {{\n{}}}\n", "  int a = #;\n".repeat(errors));
        let reported = reported(text.as_bytes(), &settings);
        let shown = reported.diagnostics();
        assert_eq!(shown.len(), errors.min(SYNTAX_ERRORS_SHOWN));
        assert_eq!(reported.left_out(), left_out);
        let text = SourceText::from_string(text).unwrap();
        for (index, diagnostic) in shown.iter().enumerate() {
            let line = text.line_range(u32::try_from(index).unwrap() + 1).unwrap();
            let range = diagnostic.range().unwrap();
            assert!(line.start() <= range.start() && range.end() <= line.end());
        }
    }
}

#[test]
fn a_text_with_another_line_ending_than_the_settings_name_is_not_formatted() {
    let endings = [("lf", "\n"), ("crlf", "\r\n"), ("cr", "\r")];
    let text = |ending| ["// a", "class A {}", ""].join(ending);
    for (name, configured) in endings {
        let settings = settings(17, name);
        for (_, used) in endings {
            let before = text(used);
            let FileResult::Formatted { edits } = result(before.as_bytes(), &settings) else {
                panic!("the text is formatted");
            };
            assert_eq!(edits.is_empty(), used == configured);
            assert_eq!(apply_edits(&before, &edits).unwrap(), text(configured));
        }
    }
}

/// A text made of pieces that are mostly right together.
fn any_text() -> impl Strategy<Value = Vec<u8>> {
    let pieces = [
        &b"class A {}"[..],
        b"int a = 1;",
        b"/** a */",
        b"// a",
        b"{",
        b"}",
        b"\"a\"",
        b"#",
        b" ",
        b"\n",
        b"\r\n",
        b"\r",
        b"\xEF\xBB\xBF",
        b"\xFF",
    ];
    prop::collection::vec(prop::sample::select(pieces.to_vec()), 0..12)
        .prop_map(|pieces| pieces.concat())
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn the_same_text_gives_the_same_result_again_and_on_several_threads(bytes in any_text()) {
        let settings = settings(17, "crlf");
        let first = result(&bytes, &settings);
        prop_assert_eq!(&first, &result(&bytes, &settings));
        thread::scope(|scope| {
            let threads: Vec<_> = (0..4)
                .map(|_| scope.spawn(|| result(&bytes, &settings)))
                .collect();
            for thread in threads {
                assert_eq!(first, thread.join().unwrap());
            }
        });
    }
}
