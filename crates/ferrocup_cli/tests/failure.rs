//! The report when Ferrocup itself fails.
//!
//! `ferr` has no way to be made to fail on purpose, and the panic hook belongs to a whole process.
//! So this file is built as a program of its own. Started by Cargo, it is the test: it starts itself
//! once more for each case, with the case's name in the environment. Started that way, it fails
//! inside the guard that `ferr` uses.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::disallowed_methods,
    clippy::needless_raw_string_hashes,
    reason = "a test that has its own `main`, so Clippy does not know it for one, and expect-test writes every snapshot with hashes"
)]

use std::io::Read;
use std::process::{Command, ExitCode, Stdio};
use std::{env, io, panic, thread};

use expect_test::{Expect, expect};
use ferrocup_cli::{Exit, Failures, Output, guard};

/// The variable that holds the name of the case.
const CASE: &str = "FERROCUP_FAILURE_CASE";

fn main() -> ExitCode {
    if let Ok(case) = env::var(CASE) {
        return fail(&case);
    }
    a_panic_is_reported_with_its_place_and_message();
    a_panic_without_a_message_is_reported_with_its_place();
    what_was_written_before_the_panic_comes_first();
    a_backtrace_is_a_note_when_the_environment_asks_for_one();
    an_error_that_should_not_be_possible_gets_the_same_report();
    each_panic_that_other_threads_caught_is_reported_when_the_run_ends();
    a_caught_panic_that_nobody_told_the_frame_of_still_ends_with_101();
    a_panic_that_is_taken_out_of_the_list_changes_nothing();
    a_panic_during_a_panic_reports_the_first_before_the_abort();
    a_run_that_does_not_fail_keeps_its_exit_code();
    a_panic_that_no_guard_catches_ends_with_101_too();
    println!("failure: every case was as expected");
    ExitCode::SUCCESS
}

/// Panics when it is dropped.
struct PanicsWhenDropped;

impl Drop for PanicsWhenDropped {
    fn drop(&mut self) {
        panic!("the second panic");
    }
}

/// The program that fails.
fn fail(case: &str) -> ExitCode {
    let (mut stdout, mut stderr) = (io::stdout(), io::stderr());
    let mut output = Output::new(&mut stdout, &mut stderr);
    assert_ne!(case, "no guard", "nothing catches this");
    let exit = guard(&mut output, io::stderr(), |output, failures| {
        match case {
            "message" => panic!("the first line\nthe second line"),
            "no message" => panic::panic_any(7),
            "after output" => {
                output
                    .result(b"some output\n")
                    .expect("a pipe that is read");
                panic!("after the output");
            }
            "handed over" => failures.hand_over("two edits overlap"),
            "caught" => on_a_thread_twice(failures, Failures::caught),
            "not told" => on_a_thread_twice(failures, |_| {}),
            "taken" => on_a_thread_twice(failures, |failures| {
                let panic = failures.take_caught().expect("a panic that was caught");
                assert_eq!(panic.message.as_deref(), Some("on a thread"));
                assert_eq!(failures.take_caught(), None);
            }),
            "during a panic" => {
                let _dropped = PanicsWhenDropped;
                panic!("the first panic");
            }
            _ => {}
        }
        Exit::SUCCESS
    });
    exit.into()
}

/// Panics twice on one thread, which catches each panic and hands it to `then`.
fn on_a_thread_twice(failures: &Failures, then: fn(&Failures)) {
    thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..2 {
                assert!(panic::catch_unwind(|| panic!("on a thread")).is_err());
                then(failures);
            }
        });
    });
}

/// Runs a case, and gives its exit code, if it has one, and what it wrote to each stream. The line
/// and column of each place in this file are hidden, so that a line added above changes nothing.
fn run(case: &str, backtrace: bool) -> (Option<i32>, String, String) {
    let output = Command::new(env::current_exe().expect("this program has a path"))
        .env(CASE, case)
        .env_remove("NO_COLOR")
        .env_remove("RUST_LIB_BACKTRACE")
        .env("RUST_BACKTRACE", if backtrace { "1" } else { "0" })
        .stdin(Stdio::null())
        .output()
        .expect("this program can be started");
    let text = |bytes| String::from_utf8(bytes).expect("UTF-8");
    let stderr = text(output.stderr);
    let mut pieces = stderr.split("tests/failure.rs:");
    let mut hidden = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        let is_digit = |character: char| character.is_ascii_digit();
        let after_line = piece.trim_start_matches(is_digit);
        let after_place = after_line
            .strip_prefix(':')
            .expect("a column after the line")
            .trim_start_matches(is_digit);
        hidden += "tests/failure.rs:LINE:COLUMN";
        hidden += after_place;
    }
    (output.status.code(), text(output.stdout), hidden)
}

/// Runs a case that ends with the report.
#[track_caller]
fn check(case: &str, expected: &Expect) {
    let (exit, stdout, stderr) = run(case, false);
    assert_eq!((exit, stdout.as_str()), (Some(101), ""), "{stderr}");
    expected.assert_eq(&stderr);
}

fn a_panic_is_reported_with_its_place_and_message() {
    check(
        "message",
        &expect![[r#"
            error: Ferrocup failed, and that is a bug in Ferrocup
              = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: the first line
                      the second line
              = help: please report it at https://github.com/nrayburn-tech/ferrocup/issues, with the command you ran and this message
        "#]],
    );
}

fn a_panic_without_a_message_is_reported_with_its_place() {
    check(
        "no message",
        &expect![[r#"
        error: Ferrocup failed, and that is a bug in Ferrocup
          = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN
          = help: please report it at https://github.com/nrayburn-tech/ferrocup/issues, with the command you ran and this message
    "#]],
    );
}

fn what_was_written_before_the_panic_comes_first() {
    // One pipe for both streams, so that their order is seen.
    let (mut reader, writer) = io::pipe().expect("a pipe");
    let mut child = Command::new(env::current_exe().expect("this program has a path"))
        .env(CASE, "after output")
        .stdin(Stdio::null())
        .stdout(writer.try_clone().expect("the writing end once more"))
        .stderr(writer)
        .spawn()
        .expect("this program can be started");
    let mut written = String::new();
    reader.read_to_string(&mut written).expect("UTF-8");
    assert_eq!(child.wait().expect("an exit code").code(), Some(101));
    assert!(
        written.starts_with("some output\nerror: Ferrocup failed, "),
        "{written}"
    );
}

fn an_error_that_should_not_be_possible_gets_the_same_report() {
    check(
        "handed over",
        &expect![[r#"
        error: Ferrocup failed, and that is a bug in Ferrocup
          = note: two edits overlap
          = help: please report it at https://github.com/nrayburn-tech/ferrocup/issues, with the command you ran and this message
    "#]],
    );
}

fn each_panic_that_other_threads_caught_is_reported_when_the_run_ends() {
    check(
        "caught",
        &expect![[r#"
            error: Ferrocup failed, and that is a bug in Ferrocup
              = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: on a thread
              = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: on a thread
              = help: please report it at https://github.com/nrayburn-tech/ferrocup/issues, with the command you ran and this message
        "#]],
    );
}

fn a_caught_panic_that_nobody_told_the_frame_of_still_ends_with_101() {
    let (exit, _, stderr) = run("not told", false);
    assert_eq!(exit, Some(101));
    // The second panic was taken for one that ends in an abort, so the first is reported at once,
    // and both are when the run ends.
    assert_eq!(stderr.matches(": on a thread").count(), 3, "{stderr}");
}

fn a_backtrace_is_a_note_when_the_environment_asks_for_one() {
    let (exit, _, stderr) = run("message", true);
    assert_eq!(exit, Some(101));
    // The frames are the platform's. The rest is the report without one.
    let (_, _, plain) = run("message", false);
    let (before, rest) = stderr
        .split_once("  = note: backtrace:\n")
        .expect("a backtrace");
    let (frames, after) = rest.split_once("  = help: ").expect("the help after it");
    assert!(!frames.is_empty() && frames.lines().all(|line| line.starts_with("          ")));
    assert_eq!(format!("{before}  = help: {after}"), plain);
}

fn a_panic_that_is_taken_out_of_the_list_changes_nothing() {
    assert_eq!(run("taken", false), (Some(0), String::new(), String::new()));
}

fn a_panic_during_a_panic_reports_the_first_before_the_abort() {
    let (exit, _, stderr) = run("during a panic", false);
    // How the process ends and what Rust prints for the abort are the platform's.
    assert_ne!(exit, Some(0));
    let report = "error: Ferrocup failed, and that is a bug in Ferrocup\n  = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: the first panic\n  = help: please report it at ";
    assert!(stderr.starts_with(report), "{stderr}");
    assert_eq!(stderr.matches("Ferrocup failed").count(), 1, "{stderr}");
}

fn a_run_that_does_not_fail_keeps_its_exit_code() {
    assert_eq!(run("none", false), (Some(0), String::new(), String::new()));
}

fn a_panic_that_no_guard_catches_ends_with_101_too() {
    let (exit, _, stderr) = run("no guard", false);
    assert_eq!(exit, Some(101));
    assert!(stderr.contains("nothing catches this") && !stderr.contains("Ferrocup failed"));
}
