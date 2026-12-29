//! The built `ferr lsp`, run as an editor runs it.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::needless_raw_string_hashes,
    reason = "a test starts the binary, a helper of these tests stops at the first thing that is wrong, and expect-test writes every snapshot with hashes"
)]

mod client;
mod corpus;
#[expect(dead_code, reason = "no test here changes a document as a person does")]
#[path = "../../../ferrocup_lsp/src/editor_model.rs"]
mod editor_model;
#[path = "../fmt/nested.rs"]
mod nested;
mod nesting;
#[expect(dead_code, reason = "it is written for the tests of `ferr fmt`")]
#[path = "../fmt/project.rs"]
mod project;
mod same_as_fmt;

use std::fmt::Write as _;
use std::time::Duration;

use expect_test::{Expect, expect};
use ferrocup_lsp::write_message;
use serde_json::{Value, json};

use client::{Client, run};

#[test]
fn the_exit_code_says_how_the_server_was_stopped() {
    for sends_exit in [true, false] {
        let client = Client::start(&json!({}));
        assert_eq!(client.stop(sends_exit), 1);
        let mut client = Client::start(&json!({}));
        assert_eq!(
            client.request("shutdown", &Value::Null),
            (Value::Null, vec![])
        );
        assert_eq!(client.stop(sends_exit), 0);
    }
}

#[test]
#[should_panic(expected = "the server wrote nothing for")]
fn a_server_that_does_not_answer_is_not_waited_for_without_end() {
    let mut client = Client::start(&json!({}));
    // Nothing was asked, so nothing comes.
    client.next(Duration::from_millis(100));
}

/// Compares the exit code and what was written of a run on this input.
#[track_caller]
fn check(arguments: &[&str], input: &[u8], expected: &Expect) {
    let (exit, stdout, stderr) = run(arguments, input);
    let stdout = String::from_utf8(stdout).unwrap();
    expected.assert_eq(&format!(
        "exit code: {exit}\n--- standard output\n{stdout}--- standard error\n{stderr}"
    ));
}

#[test]
fn a_stream_that_is_broken_is_said_on_standard_error() {
    check(
        &[],
        b"Content-Length: 5\r\n\r\n{}",
        &expect![[r#"
        exit code: 3
        --- standard output
        --- standard error
        error: the editor's messages can no longer be read: the input ended inside a message
    "#]],
    );
    check(
        &[],
        b"{}\n",
        &expect![[r#"
        exit code: 3
        --- standard output
        --- standard error
        error: the editor's messages can no longer be read: a line of a message's header has no colon
    "#]],
    );
}

#[test]
fn the_help() {
    check(
        &["--help"],
        b"",
        &expect![[r#"
        exit code: 0
        --- standard output
        Runs the language server on standard input and standard output. An editor starts it.

        Usage: ferr lsp [--stdio]

        Options:
              --stdio  Changes nothing: it is taken because many editors pass it
          -h, --help   Print this help
        --- standard error
    "#]],
    );
    assert_eq!(run(&["-h"], b""), run(&["--help"], b""));
}

#[test]
fn stdio_changes_nothing() {
    let mut frame = Vec::new();
    write_message(&mut frame, br#"{"id":1,"method":"initialize"}"#).unwrap();
    let with = run(&["--stdio"], &frame);
    assert_eq!(with.0, 1);
    assert!(with.1.starts_with(b"Content-Length: "));
    assert_eq!(with, run(&[], &frame));
}

#[test]
fn arguments_that_cannot_be_used_have_a_code_of_their_own() {
    let arguments: [&[&str]; 9] = [
        &["--port"],
        &["file.java"],
        &["--stdio", "--stdio"],
        &["--stdio", "--pipe"],
        &["--stdio", "x"],
        &["--stdio", "--help"],
        &["--help", "--stdio"],
        &["--stdio=x"],
        &["--"],
    ];
    let mut story = String::new();
    for arguments in arguments {
        let (exit, stdout, stderr) = run(arguments, b"");
        assert_eq!((exit, stdout), (2, vec![]), "{arguments:?}");
        writeln!(story, "{arguments:?}\n{}", stderr.trim_end()).unwrap();
    }
    expect![[r#"
        ["--port"]
        error: unknown option `--port`
          = help: run `ferr lsp --help` to see the options
        ["file.java"]
        error: unexpected argument `file.java`
          = help: run `ferr lsp --help` to see the options
        ["--stdio", "--stdio"]
        error: option `--stdio` is given more than once
          = help: run `ferr lsp --help` to see the options
        ["--stdio", "--pipe"]
        error: unknown option `--pipe`
          = help: run `ferr lsp --help` to see the options
        ["--stdio", "x"]
        error: unexpected argument `x`
          = help: run `ferr lsp --help` to see the options
        ["--stdio", "--help"]
        error: unexpected argument `--help`
          = help: run `ferr lsp --help` to see the options
        ["--help", "--stdio"]
        error: unexpected argument `--stdio`
          = help: run `ferr lsp --help` to see the options
        ["--stdio=x"]
        error: option `--stdio` takes no value
          = help: run `ferr lsp --help` to see the options
        ["--"]
        error: nothing follows `--`
          = help: remove the `--`
    "#]]
    .assert_eq(&story);
}
