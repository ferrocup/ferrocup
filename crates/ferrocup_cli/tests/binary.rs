//! The built `ferr`, run as a person runs it. A snapshot holds its exit code and what it wrote to
//! each stream. The snapshots are the same on every platform, which shows that the bytes are.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_types,
    clippy::needless_raw_string_hashes,
    reason = "a test starts the binary, one that can't be run fails the test, and expect-test writes every snapshot with hashes"
)]

use std::process::{Command, Output, Stdio};

use expect_test::{Expect, expect};

/// Runs `ferr`, and gives its exit code and what it wrote to each stream.
fn ferr(arguments: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_ferr"))
        .args(arguments)
        // So that a color that should not be there is seen on every machine.
        .env_remove("NO_COLOR")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    snapshot(output)
}

fn snapshot(output: Output) -> String {
    format!(
        "exit code: {}\n--- standard output\n{}--- standard error\n{}",
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[track_caller]
fn check(arguments: &[&str], expected: &Expect) {
    expected.assert_eq(&ferr(arguments));
}

#[test]
fn help_is_printed_when_it_is_asked_for_and_when_nothing_is() {
    check(
        &["--help"],
        &expect![[r#"
            exit code: 0
            --- standard output
            Ferrocup formats and lints Java code.

            Usage: ferr [COMMAND]

            Commands:
              config    Show the settings for a path, and what leaves it out
              fmt       Format Java files
              licenses  Print the licenses of Ferrocup and of what it is built from
              lsp       Run the language server, which an editor starts

            Options:
              -h, --help     Print this help
                  --version  Print the version
            --- standard error
        "#]],
    );
    let help = ferr(&["--help"]);
    assert_eq!(ferr(&["-h"]), help);
    assert_eq!(ferr(&[]), help);
}

#[test]
fn the_version_is_one_line_with_the_version_of_the_package() {
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(
        ferr(&["--version"]),
        format!("exit code: 0\n--- standard output\nferr {version}\n--- standard error\n")
    );
}

#[test]
fn an_unknown_command() {
    check(
        &["frmt"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: unknown command `frmt`
          = help: run `ferr --help` to see what `ferr` can do
    "#]],
    );
}

#[test]
fn an_unknown_option() {
    check(
        &["--fast"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: unknown option `--fast`
          = help: run `ferr --help` to see the options
    "#]],
    );
    // There is no short form of `--version`.
    check(
        &["-V"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: unknown option `-V`
          = help: run `ferr --help` to see the options
    "#]],
    );
}

#[test]
fn an_argument_after_one_that_stands_alone() {
    check(
        &["--help", "x"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: unexpected argument `x` after `--help`
          = help: `--help` and `--version` are each used alone
    "#]],
    );
    check(
        &["--help", "--version"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: unexpected argument `--version` after `--help`
          = help: `--help` and `--version` are each used alone
    "#]],
    );
}

#[test]
fn a_value_given_to_an_option_that_takes_none() {
    check(
        &["--help=x"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: option `--help` takes no value
          = help: run `ferr --help` to see the options
    "#]],
    );
}

#[test]
fn a_double_dash_with_nothing_after_it() {
    check(
        &["--"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: nothing follows `--`
          = help: remove the `--`
    "#]],
    );
}

/// The standard library throws away what is written to a standard output that was closed before the
/// program started, or that was opened for reading only, and reports no failure.
///
/// This was found by running it on macOS and on Linux, and has not been tried on Windows. A shell
/// opens the output, because a test can't close it without `unsafe` code.
#[test]
#[cfg(unix)]
fn a_standard_output_that_never_could_be_written_to_is_success() {
    for redirection in [">&-", "1</dev/null"] {
        let output = Command::new("sh")
            .args(["-c", &format!("exec \"$0\" --help {redirection}")])
            .arg(env!("CARGO_BIN_EXE_ferr"))
            .output()
            .unwrap();
        assert_eq!(
            snapshot(output),
            "exit code: 0\n--- standard output\n--- standard error\n",
            "{redirection}"
        );
    }
}

// `ferr` for Windows holds the C runtime. The setting is in `.cargo/config.toml`, and is the same for
// this file as for `ferr`. Here Clippy finds it missing too, on any machine.
#[cfg(all(windows, target_env = "msvc"))]
const _: () = assert!(cfg!(target_feature = "crt-static"));
