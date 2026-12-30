//! The problems of a `ferrocup.toml` that is open.
#![expect(
    clippy::needless_raw_string_hashes,
    reason = "expect-test writes every snapshot with hashes"
)]

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use serde_json::{Value, json};

use crate::INITIALIZE;
use crate::formatting::{IN_BYTES, messages, open};
use crate::project::toml;

const URI: &str = "file:///C:/p/ferrocup.toml";

/// The problems that are shown in a session, each with the version of the text and its place. A line
/// with `none` is a notice that takes back all that were shown.
fn shown(bodies: &[&str]) -> String {
    let mut story = String::new();
    for message in messages(bodies) {
        if message["method"] != "textDocument/publishDiagnostics" {
            continue;
        }
        let params = &message["params"];
        assert_eq!(params["uri"], URI);
        let version = &params["version"];
        let problems = params["diagnostics"].as_array().unwrap();
        if problems.is_empty() {
            writeln!(story, "{version}: none").unwrap();
        }
        for problem in problems {
            assert_eq!(problem["source"], "ferrocup");
            let at = |end: &str| {
                let end = &problem["range"][end];
                format!("{}:{}", end["line"], end["character"])
            };
            let (start, end) = (at("start"), at("end"));
            let (severity, code) = (&problem["severity"], &problem["code"]);
            let words = problem["message"].as_str().unwrap();
            writeln!(story, "{version}: {start}-{end} {severity} {code}: {words}").unwrap();
        }
    }
    story.replace(env!("CARGO_PKG_VERSION"), "…")
}

#[track_caller]
fn check(text: &str, expected: &Expect) {
    expected.assert_eq(&shown(&[INITIALIZE, &open(URI, text)]));
}

fn change(version: i32, change: &Value) -> String {
    let document = json!({ "uri": URI, "version": version });
    let params = json!({ "textDocument": document, "contentChanges": [change] });
    json!({ "method": "textDocument/didChange", "params": params }).to_string()
}

fn close() -> String {
    let params = json!({ "textDocument": { "uri": URI } });
    json!({ "method": "textDocument/didClose", "params": params }).to_string()
}

#[test]
fn each_problem_has_its_place_its_code_and_its_help() {
    check(
        &toml(""),
        &expect![[r#"
        1: none
    "#]],
    );
    check(
        "java-version = 5\r\n\r\nfoo = 1\r\n",
        &expect![[r#"
        1: 0:0-0:0 1 "missing-key": `ferrocup-version` is missing
        help: add it above the first table, such as `ferrocup-version = "…"`
        1: 0:15-0:16 1 "unsupported-java-version": `java-version` is `5`, and Java 8 is the oldest version that Ferrocup reads
        help: the versions are 8 to 27, such as `java-version = 17`
        1: 2:0-2:3 1 "unknown-key": unknown key `foo`
        help: the closest known key is `linter`
    "#]],
    );
    // It has no place, and the text is one that source text refuses.
    check(
        "\u{FEFF}java-version = 17\n",
        &expect![[r#"
        1: 0:0-0:0 1 null: this file starts with a byte-order mark
        help: save it as UTF-8 without a byte-order mark
    "#]],
    );
    // It is not TOML, up to the end of a line.
    check(
        "java-version = \r\n",
        &expect![[r#"
        1: 0:15-0:15 1 "invalid-toml": this is not valid TOML: string values must be quoted, expected literal string
    "#]],
    );
    // A character that would reorder the line is shown as its code point.
    check(
        &toml("\"\u{202E}\" = 1\n"),
        &expect![[r#"
        1: 2:0-2:3 1 "unknown-key": unknown key `<U+202E>`
        help: the closest known key is `linter`
    "#]],
    );
}

#[test]
fn a_place_counts_in_the_unit_agreed() {
    let text = toml("\"é😀\" = 1\n");
    let open = open(URI, &text);
    let places = [INITIALIZE, IN_BYTES].map(|initialize| shown(&[initialize, &open]));
    expect![[r#"
        1: 2:0-2:5 1 "unknown-key": unknown key `é😀`
        help: the closest known key is `linter`
        1: 2:0-2:8 1 "unknown-key": unknown key `é😀`
        help: the closest known key is `linter`
    "#]]
    .assert_eq(&places.concat());
}

#[test]
fn problems_follow_the_text_and_go_when_it_does() {
    // The input ends after each, so that the problems of the last text are the ones shown.
    let open = open(URI, &toml("foo = 1\n"));
    let end = json!({ "line": 2, "character": 7 });
    let start = json!({ "line": 2, "character": 0 });
    let fixed = change(
        2,
        &json!({ "range": { "start": start, "end": end }, "text": "" }),
    );
    let last = |bodies: &[&str]| {
        let story = shown(&[&[INITIALIZE, &open], bodies].concat());
        story.lines().last().unwrap().to_owned()
    };
    assert_eq!(last(&[&fixed]), "2: none");
    assert_eq!(last(&[&close()]), "null: none");
    // Nobody can say what these changed.
    assert_eq!(last(&[&change(1, &json!({ "text": "" }))]), "null: none");
    assert_eq!(last(&["[]"]), "null: none");
}

#[test]
fn only_a_file_of_that_name_has_problems() {
    for uri in [
        "file:///C:/p/A.java",
        "file:///C:/p/my-ferrocup.toml",
        "file:///C:/ferrocup.toml/A.java",
        "untitled:ferrocup.toml",
    ] {
        assert_eq!(shown(&[INITIALIZE, &open(uri, "foo"), "[]"]), "", "{uri}");
    }
}

#[test]
fn a_file_with_very_many_problems_shows_the_first_of_them() {
    let blank = toml(&format!("exclude = [{}]\n", "'', ".repeat(60_000)));
    let shown = shown(&[INITIALIZE, &open(URI, &blank)]);
    assert_eq!(
        shown
            .lines()
            .filter(|line| line.contains("invalid-pattern"))
            .count(),
        100
    );
    let last = shown.lines().last().unwrap();
    assert!(
        last.ends_with("59900 more problems are not shown"),
        "{last}"
    );
}
