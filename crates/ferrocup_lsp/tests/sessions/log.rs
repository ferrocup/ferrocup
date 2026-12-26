//! What the log says of a document that a request to format left as it is.
#![expect(
    clippy::needless_raw_string_hashes,
    reason = "expect-test writes every snapshot with hashes"
)]

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use serde_json::json;

use crate::INITIALIZE;
use crate::formatting::{format, messages, open};
use crate::project::Project;

/// What the server says before it answers a request to format a document with `text`, in the form
/// `kind: text`. The folder of the project and the version of Ferrocup are shown as `…`.
fn said(project: &Project, path: &str, text: &str) -> String {
    let uri = project.uri(path);
    let messages = messages(&[INITIALIZE, &open(&uri, text), &format(7, &uri)]);
    let [_, said @ .., answer] = &messages[..] else {
        panic!("{messages:?}")
    };
    assert_eq!(answer["result"], json!([]), "{answer}");
    let mut story = String::new();
    for message in said {
        // Nothing pops up.
        assert_eq!(message["method"], "window/logMessage");
        let text = message["params"]["message"].as_str().unwrap();
        let kind = &message["params"]["type"];
        writeln!(story, "{kind}: {text}").unwrap();
    }
    let version = concat!('"', env!("CARGO_PKG_VERSION"), '"');
    story
        .replace(&project.shown(), "…")
        .replace(version, "\"…\"")
}

#[track_caller]
fn check(project: &Project, path: &str, text: &str, expected: &Expect) {
    expected.assert_eq(&said(project, path, text));
}

#[test]
fn nothing_is_said_of_a_document_that_is_formatted_already() {
    assert_eq!(said(&Project::new(""), "A.java", "class A {}\n"), "");
}

#[test]
fn a_text_that_is_not_understood_is_reported_as_the_command_line_does() {
    let project = Project::new("");
    check(
        &project,
        "src/A.java",
        "class A {\n    int é = ;\n}\n",
        &expect![[r#"
            1: …/src/A.java:2:12: error: expected a value for the variable
              |
            2 |     int é = ;
              |            ^
        "#]],
    );
    check(
        &project,
        "A.java",
        "\u{FEFF}class A {}\n",
        &expect![[r#"
        1: …/A.java: error: this file starts with a byte-order mark
          = help: save it as UTF-8 without a byte-order mark
    "#]],
    );
    let many = said(&project, "A.java", &"int = ;\n".repeat(102));
    let (_, last) = many.rsplit_once("\n\n").unwrap();
    expect![[r#"
        …/A.java: error: 2 more syntax errors are not shown
    "#]]
    .assert_eq(last);
}

#[test]
fn settings_that_cannot_be_used_are_reported_at_their_own_file() {
    check(
        &Project::without_settings(),
        "A.java",
        "",
        &expect![[r#"
        1: …/A.java: error: no `ferrocup.toml` is at or above this path
          = help: create one in the top folder of the project, with the lines `java-version = 17` and `ferrocup-version = "…"`
    "#]],
    );
    let project = Project::without_settings();
    project.file("ferrocup.toml", "java-version = 17\nfoo = 1\n");
    check(
        &project,
        "A.java",
        "",
        &expect![[r#"
        1: …/ferrocup.toml: error: `ferrocup-version` is missing
          = help: add it above the first table, such as `ferrocup-version = "…"`

        …/ferrocup.toml:2:1: error: unknown key `foo`
          |
        2 | foo = 1
          | ^^^
          = help: the closest known key is `linter`
    "#]],
    );
}

#[test]
fn a_file_that_cannot_be_read_is_named() {
    let project = Project::without_settings();
    // A folder is there in the place of the file.
    project.file("ferrocup.toml/x", "");
    check(
        &project,
        "A.java",
        "",
        &expect![[r#"
        1: …/ferrocup.toml: error: cannot read this `ferrocup.toml`: it is not a file
    "#]],
    );
}

#[test]
fn a_document_that_is_left_out_gets_one_line_that_names_what_leaves_it_out() {
    let project = Project::new("exclude = [\"out\"]\n");
    project.file(".gitignore", "# made by a tool\ngen/\n");
    // The text has a syntax error, which nobody looks for.
    let texts = ["gen/a/A.java", "out/a/A.java", "A.txt"];
    let mut story = texts.map(|path| said(&project, path, "}")).concat();
    story += &said(&Project::without_settings(), "A.txt", "}");
    // A character that would reorder the line is shown as its code point.
    story += &said(&project, "\u{202E}.txt", "}");
    expect![[r#"
        3: …/gen/a/A.java: this file is left out: line 2 of `…/.gitignore` ignores it: `gen/`
        3: …/out/a/A.java: this file is left out: `exclude` in `…/ferrocup.toml` matches it: `out`
        3: …/A.txt: this file is left out: no entry of `include` matches it, with the settings of `…/ferrocup.toml`
        3: …/A.txt: this file is left out: no entry of the default `include` matches it
        3: …/<U+202E>.txt: this file is left out: no entry of `include` matches it, with the settings of `…/ferrocup.toml`
    "#]].assert_eq(&story);
}

#[test]
fn a_default_that_stands_in_for_broken_settings_is_named_as_one() {
    let project = Project::new("include = [\"**/*.jav\"]\nfoo = 1\n");
    check(
        &project,
        "A.jav",
        "",
        &expect![[r#"
        3: …/A.jav: this file is left out: no entry of the default `include` matches it, and `…/ferrocup.toml` gives no settings
    "#]],
    );
}

// Windows lets only some people make a link.
#[cfg(unix)]
#[test]
fn a_gitignore_that_is_a_link_is_named_whatever_comes_after_it() {
    let project = Project::new("");
    project.link(".gitignore", "elsewhere");
    project.file("gen/.gitignore/x", "");
    let story = ["A.java", "gen/A.java"].map(|path| said(&project, path, "class A {}\n"));
    expect![[r#"
        2: …/.gitignore: warning: this `.gitignore` is a symbolic link, so it is not read
          = note: Git does not read one that is a link either
          = help: put a file in its place
        2: …/.gitignore: warning: this `.gitignore` is a symbolic link, so it is not read
          = note: Git does not read one that is a link either
          = help: put a file in its place
        1: …/gen/.gitignore: error: cannot read this `.gitignore`: it is not a file
    "#]]
    .assert_eq(&story.concat());
}
