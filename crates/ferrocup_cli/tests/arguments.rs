//! What `ferr` makes of its arguments, tested through the library.
#![expect(
    clippy::unwrap_used,
    reason = "output that is not UTF-8 fails the test"
)]

use std::ffi::OsString;
use std::iter;

use expect_test::{Expect, expect};
use ferrocup_cli::{Failures, Output, run};
use proptest::prelude::*;

/// The exit code, and what was written to standard output and to standard error.
fn ferr(arguments: impl IntoIterator<Item = OsString>) -> (u8, String, String) {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let exit = run(
        arguments,
        &mut Output::new(&mut stdout, &mut stderr),
        &Failures::default(),
    );
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (exit.number(), text(stdout), text(stderr))
}

/// Each list of arguments with the message it gives. All of them are mistakes.
#[track_caller]
fn check(cases: &[&[&str]], expected: &Expect) {
    let message = |arguments: &&[&str]| {
        let (exit, stdout, stderr) = ferr(arguments.iter().map(OsString::from));
        assert_eq!((exit, stdout.as_str()), (1, ""), "{arguments:?}");
        [
            &format!("{arguments:?}: "),
            stderr.lines().next().unwrap(),
            "\n",
        ]
        .concat()
    };
    expected.assert_eq(&cases.iter().map(message).collect::<String>());
}

// What `lexopt` makes of an unusual argument was found by running it. Its source was not read.

#[test]
fn a_value_that_names_no_command() {
    check(
        &[
            &["-"],
            &[""],
            &["Help"],
            &["a b\n\t"],
            &["x", "--help"],
            &["x", "--"],
        ],
        &expect![[r#"
            ["-"]: error: unknown command `-`
            [""]: error: unknown command ``
            ["Help"]: error: unknown command `Help`
            ["a b\n\t"]: error: unknown command `a b<U+000A><U+0009>`
            ["x", "--help"]: error: unknown command `x`
            ["x", "--"]: error: unknown command `x`
        "#]],
    );
}

#[test]
fn after_a_double_dash_every_argument_is_a_value() {
    check(
        &[
            &["--", "--help"],
            &["--", "--"],
            &["--", "-h", "--"],
            &["--help", "--", "-h"],
        ],
        &expect![[r#"
            ["--", "--help"]: error: unknown command `--help`
            ["--", "--"]: error: unknown command `--`
            ["--", "-h", "--"]: error: unknown command `-h`
            ["--help", "--", "-h"]: error: unexpected argument `-h` after `--help`
        "#]],
    );
}

#[test]
fn a_double_dash_at_the_end_is_a_mistake_after_any_that_come_before_it() {
    check(
        &[
            &["--"],
            &["--help", "--"],
            &["--version", "--"],
            &["--fast", "--"],
            &["-hx", "--"],
        ],
        &expect![[r#"
            ["--"]: error: nothing follows `--`
            ["--help", "--"]: error: nothing follows `--`
            ["--version", "--"]: error: nothing follows `--`
            ["--fast", "--"]: error: unknown option `--fast`
            ["-hx", "--"]: error: unexpected argument `-x` after `-h`
        "#]],
    );
}

#[test]
fn a_long_option_is_matched_whole_and_as_it_is_written() {
    check(
        &[
            &["--hel"],
            &["--Help"],
            &["---"],
            &["---help"],
            &["--he lp"],
            &["-help"],
            &["--fast=x"],
        ],
        &expect![[r#"
            ["--hel"]: error: unknown option `--hel`
            ["--Help"]: error: unknown option `--Help`
            ["---"]: error: unknown option `---`
            ["---help"]: error: unknown option `---help`
            ["--he lp"]: error: unknown option `--he lp`
            ["-help"]: error: unexpected argument `-e` after `-h`
            ["--fast=x"]: error: unknown option `--fast`
        "#]],
    );
}

#[test]
fn an_option_with_no_name_is_shown_as_it_was_typed() {
    check(
        &[&["--="], &["--=x"], &["-="], &["-=x"]],
        &expect![[r#"
        ["--="]: error: unknown option `--=`
        ["--=x"]: error: unknown option `--=x`
        ["-="]: error: unknown option `-=`
        ["-=x"]: error: unknown option `-=`
    "#]],
    );
}

#[test]
fn short_options_may_share_a_dash_and_each_is_an_argument() {
    check(
        &[
            &["-hh"],
            &["-hV"],
            &["-h-"],
            &["-Vh"],
            &["-é"],
            &["-h", "-h"],
        ],
        &expect![[r#"
            ["-hh"]: error: unexpected argument `-h` after `-h`
            ["-hV"]: error: unexpected argument `-V` after `-h`
            ["-h-"]: error: unexpected argument `-` after `-h`
            ["-Vh"]: error: unknown option `-V`
            ["-é"]: error: unknown option `-é`
            ["-h", "-h"]: error: unexpected argument `-h` after `-h`
        "#]],
    );
}

#[test]
fn a_value_joined_to_an_option_that_takes_none() {
    check(
        &[
            &["--help="],
            &["--help=x"],
            &["-h="],
            &["-h=x"],
            &["--version=1"],
            &["--help", "-h=x"],
        ],
        &expect![[r#"
            ["--help="]: error: option `--help` takes no value
            ["--help=x"]: error: option `--help` takes no value
            ["-h="]: error: option `-h` takes no value
            ["-h=x"]: error: option `-h` takes no value
            ["--version=1"]: error: option `--version` takes no value
            ["--help", "-h=x"]: error: unexpected argument `-h` after `--help`
        "#]],
    );
}

/// `before` and `after` with something between them that is not valid Unicode: a byte that is not
/// UTF-8.
#[cfg(unix)]
fn not_unicode(before: &str, after: &str) -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec([before.as_bytes(), b"\xFF", after.as_bytes()].concat())
}

/// `before` and `after` with something between them that is not valid Unicode: half of a surrogate
/// pair.
#[cfg(windows)]
fn not_unicode(before: &str, after: &str) -> OsString {
    use std::os::windows::ffi::OsStringExt;
    let units = before
        .encode_utf16()
        .chain([0xD800])
        .chain(after.encode_utf16());
    OsString::from_wide(&units.collect::<Vec<_>>())
}

#[test]
fn what_is_not_valid_unicode_is_shown_as_u_fffd() {
    let cases = [
        (
            vec![not_unicode("fr", "mt")],
            "unknown command `fr\u{FFFD}mt`",
        ),
        (
            vec![not_unicode("--he", "lp")],
            "unknown option `--he\u{FFFD}lp`",
        ),
        (vec![not_unicode("--=", "")], "unknown option `--=\u{FFFD}`"),
        (
            vec![not_unicode("--help=", "")],
            "option `--help` takes no value",
        ),
        (
            vec!["-h".into(), not_unicode("", "")],
            "unexpected argument `\u{FFFD}` after `-h`",
        ),
    ];
    for (arguments, message) in cases {
        let (exit, _, stderr) = ferr(arguments);
        assert_eq!(exit, 1);
        assert_eq!(stderr.lines().next().unwrap(), format!("error: {message}"));
    }
}

/// An argument made of pieces that mean something to `ferr`, or of any characters, and sometimes
/// not valid Unicode.
fn argument() -> impl Strategy<Value = OsString> {
    let pieces = vec![
        "-",
        "--",
        "=",
        "h",
        "-h",
        "help",
        "--help",
        "--version",
        "x",
        " ",
        "\n",
        "é",
    ];
    let text = prop::collection::vec(
        prop_oneof![
            4 => prop::sample::select(pieces).prop_map(str::to_owned),
            1 => any::<char>().prop_map(String::from),
        ],
        0..4,
    )
    .prop_map(|pieces| pieces.concat());
    prop_oneof![
        4 => text.clone().prop_map(OsString::from),
        1 => (text.clone(), text).prop_map(|(before, after)| not_unicode(&before, &after)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn any_arguments_give_a_result_or_one_mistake(
        arguments in prop::collection::vec(argument(), 0..5),
    ) {
        let (exit, stdout, stderr) = ferr(arguments);
        match exit {
            0 => prop_assert!(!stdout.is_empty() && stderr.is_empty()),
            1 => {
                prop_assert!(stdout.is_empty() && stderr.starts_with("error: "));
                prop_assert_eq!(stderr.lines().count(), 2);
            }
            _ => prop_assert!(false, "exit code {}", exit),
        }
    }

    // The tests run in the folder of this package, and none above it has a `ferrocup.toml`.
    #[test]
    fn any_arguments_of_config_give_an_answer_or_a_diagnostic(
        arguments in prop::collection::vec(argument(), 0..3),
    ) {
        let (exit, stdout, stderr) = ferr(iter::once("config".into()).chain(arguments));
        match exit {
            0 => prop_assert!(!stdout.is_empty() && stderr.is_empty()),
            1 | 2 => prop_assert!(stdout.is_empty() && stderr.contains("error: ")),
            _ => prop_assert!(false, "exit code {}", exit),
        }
    }
}
