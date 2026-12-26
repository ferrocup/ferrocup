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
    clippy::disallowed_types,
    clippy::needless_raw_string_hashes,
    reason = "a test that starts itself and has its own `main`, so Clippy does not know it for one, and expect-test writes every snapshot with hashes"
)]

use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::io::{ErrorKind, Read, Write};
use std::process::{Command, ExitCode, Output as Ended, Stdio};
use std::time::{Duration, Instant};
use std::{env, io, panic, thread};

use expect_test::{Expect, expect};
use ferrocup_cli::{Exit, Failures, Output, guard};

/// How a flush of [`Made`] ends.
#[derive(Clone, Copy)]
enum Flush {
    Fails,
    Panics,
}

/// A standard output that is made here, so that it can fail as a pipe can't, and count what was
/// tried.
struct Made {
    /// Whether each write fails.
    writes_fail: bool,
    flush: Flush,
    /// The flushes that were tried.
    flushes: usize,
}

impl Write for Made {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.writes_fail {
            Err(ErrorKind::Other.into())
        } else {
            Ok(bytes.len())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes += 1;
        match self.flush {
            Flush::Fails => Err(ErrorKind::Other.into()),
            Flush::Panics => panic!("the flush"),
        }
    }
}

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
    a_panic_while_an_error_is_handed_over_is_reported();
    each_panic_that_other_threads_caught_is_reported_when_the_run_ends();
    a_caught_panic_that_nobody_told_the_frame_of_still_ends_with_101();
    a_panic_that_is_taken_out_of_the_list_changes_nothing();
    a_panic_during_a_panic_reports_the_first_before_the_abort();
    a_panic_whose_message_panics_ends_without_a_report();
    a_panic_of_the_thread_that_reads_ends_the_language_server();
    a_run_that_does_not_fail_keeps_its_exit_code();
    output_that_a_run_did_not_flush_is_written_when_it_ends();
    output_that_could_not_be_written_when_the_run_ended_is_a_failure();
    a_run_that_reported_its_own_flush_is_not_flushed_again();
    a_flush_that_the_run_reported_is_not_tried_again_after_a_panic();
    a_write_that_failed_is_not_tried_again_when_the_run_ends();
    a_stream_that_panics_when_it_is_flushed_is_reported();
    a_stream_that_panics_after_the_run_did_is_in_the_same_report();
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

/// Panics when it is made into the text that is handed over.
struct PanicsWhenHandedOver;

impl From<PanicsWhenHandedOver> for String {
    fn from(_: PanicsWhenHandedOver) -> Self {
        panic!("while it was handed over");
    }
}

/// Panics when it is shown.
struct PanicsWhenShown;

impl Display for PanicsWhenShown {
    fn fmt(&self, _: &mut Formatter<'_>) -> fmt::Result {
        panic!("while the message was made");
    }
}

/// Panics when it is read.
struct PanicsWhenRead;

impl Read for PanicsWhenRead {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        panic!("the input panicked");
    }
}

/// The program that fails.
fn fail(case: &str) -> ExitCode {
    if let Some(ended) = fail_with_a_stream_made_here(case) {
        return ended;
    }
    let (mut stdout, mut stderr) = (io::stdout(), io::stderr());
    let mut output = Output::new(&mut stdout, &mut stderr);
    assert_ne!(case, "no guard", "nothing catches this");
    let exit = guard(&mut output, io::stderr(), |output, failures| {
        match case {
            "message" => panic!("the first line\nthe second line"),
            "no message" => panic::panic_any(7),
            "message panics" => panic!("{}", PanicsWhenShown),
            "after output" => {
                output
                    .result(b"some output\n")
                    .expect("a pipe that is read");
                panic!("after the output");
            }
            "not flushed" => output
                .result(b"some output\n")
                .expect("output that is held back"),
            "language server" => {
                return ferrocup_cli::run(["lsp".into()], PanicsWhenRead, output, failures);
            }
            "handed over" => failures.hand_over("two edits overlap"),
            "panics when handed over" => failures.hand_over(PanicsWhenHandedOver),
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
            "none" => {}
            _ => panic!("there is no case `{case}`"),
        }
        Exit::SUCCESS
    });
    exit.into()
}

/// The cases whose standard output is a [`Made`], or `None` for any other case. Each also checks
/// how many flushes were tried.
fn fail_with_a_stream_made_here(case: &str) -> Option<ExitCode> {
    let (writes_fail, flush, flushes) = match case {
        "flushed by the run" | "flushed by the run, then panics" | "not flushed, flush fails" => {
            (false, Flush::Fails, 1)
        }
        "not flushed, flush panics" | "panics, flush panics" => (false, Flush::Panics, 1),
        "write failed" => (true, Flush::Fails, 0),
        _ => return None,
    };
    let mut stdout = Made {
        writes_fail,
        flush,
        flushes: 0,
    };
    let mut stderr = io::stderr();
    let mut output = Output::new(&mut stdout, &mut stderr);
    let exit = guard(&mut output, io::stderr(), |output, failures| match case {
        // `ferr --help` flushes its result itself, and reports a flush that fails.
        "flushed by the run" | "flushed by the run, then panics" => {
            let exit = ferrocup_cli::run([OsString::from("--help")], io::empty(), output, failures);
            assert_ne!(case, "flushed by the run, then panics", "after the flush");
            exit
        }
        "write failed" => {
            // More than the output holds back, so the write is tried before the run ends.
            assert!(output.result(&[b'x'; 9 * 1024]).is_err());
            Exit::SUCCESS
        }
        _ => {
            output
                .result(b"some output\n")
                .expect("output that is held back");
            assert_ne!(case, "panics, flush panics", "the run");
            Exit::SUCCESS
        }
    });
    assert_eq!(stdout.flushes, flushes, "the flushes that were tried");
    Some(exit.into())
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

/// This program once more, as the one that fails in `case`.
fn program(case: &str, backtrace: bool) -> Command {
    let mut program = Command::new(env::current_exe().expect("this program has a path"));
    program
        .env(CASE, case)
        .env_remove("NO_COLOR")
        .env_remove("RUST_LIB_BACKTRACE")
        .env("RUST_BACKTRACE", if backtrace { "1" } else { "0" })
        .stdin(Stdio::null());
    program
}

/// Runs a case, and gives its exit code, if it has one, and what it wrote to each stream. The line
/// and column of each place in this file are hidden, so that a line added above changes nothing.
fn run(case: &str, backtrace: bool) -> (Option<i32>, String, String) {
    let ended = program(case, backtrace)
        .output()
        .expect("this program can be started");
    shown(ended)
}

/// Runs a case that could wait for ever, and gives what [`run`] gives. A program that has not ended
/// in time is stopped, and the test fails. The case writes too little to fill a pipe, so nothing
/// has to read while it runs.
fn run_to_its_end(case: &str) -> (Option<i32>, String, String) {
    let mut child = program(case, false)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("this program can be started");
    let started = Instant::now();
    while child.try_wait().expect("an answer").is_none() {
        if started.elapsed() > Duration::from_secs(60) {
            child.kill().expect("a program that can be stopped");
            child.wait().expect("an exit code");
            panic!("the case `{case}` did not end");
        }
        thread::sleep(Duration::from_millis(10));
    }
    shown(child.wait_with_output().expect("what it wrote"))
}

/// The exit code of a program that has ended, if it has one, and what it wrote to each stream, with
/// the line and column of each place in this file hidden.
fn shown(output: Ended) -> (Option<i32>, String, String) {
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
              = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
        "#]],
    );
}

fn a_panic_without_a_message_is_reported_with_its_place() {
    check(
        "no message",
        &expect![[r#"
        error: Ferrocup failed, and that is a bug in Ferrocup
          = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN
          = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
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
          = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
    "#]],
    );
}

/// The list of failures is locked only once the text is made. Locked before, the panic's own record
/// waited for the lock on the thread that held it, and the run never ended.
fn a_panic_while_an_error_is_handed_over_is_reported() {
    let (exit, stdout, stderr) = run_to_its_end("panics when handed over");
    assert_eq!((exit, stdout.as_str()), (Some(101), ""), "{stderr}");
    expect![[r#"
        error: Ferrocup failed, and that is a bug in Ferrocup
          = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: while it was handed over
          = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
    "#]]
    .assert_eq(&stderr);
}

fn each_panic_that_other_threads_caught_is_reported_when_the_run_ends() {
    check(
        "caught",
        &expect![[r#"
            error: Ferrocup failed, and that is a bug in Ferrocup
              = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: on a thread
              = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: on a thread
              = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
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

/// Rust makes the message before it calls the hook, and aborts when that panics. So nothing of
/// Ferrocup's runs.
fn a_panic_whose_message_panics_ends_without_a_report() {
    let (exit, _, stderr) = run("message panics", false);
    // How the process ends and what Rust prints for the abort are the platform's.
    assert_ne!(exit, Some(0));
    assert!(!stderr.contains("Ferrocup failed"), "{stderr}");
}

fn a_panic_of_the_thread_that_reads_ends_the_language_server() {
    check(
        "language server",
        &expect![[r#"
        error: Ferrocup failed, and that is a bug in Ferrocup
          = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: the input panicked
          = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
    "#]],
    );
}

fn a_run_that_does_not_fail_keeps_its_exit_code() {
    assert_eq!(run("none", false), (Some(0), String::new(), String::new()));
}

fn output_that_a_run_did_not_flush_is_written_when_it_ends() {
    let written = (Some(0), "some output\n".to_owned(), String::new());
    assert_eq!(run("not flushed", false), written);
}

/// The guard has no exit code for output that could not be written, so it is Ferrocup that failed.
/// The flush is tried once.
fn output_that_could_not_be_written_when_the_run_ended_is_a_failure() {
    check(
        "not flushed, flush fails",
        &expect![[r#"
            error: Ferrocup failed, and that is a bug in Ferrocup
              = note: the run ended with output that was not flushed, and it could not be written
              = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
        "#]],
    );
}

/// The run has reported the flush that failed, and how it ends is the run's to say.
fn a_run_that_reported_its_own_flush_is_not_flushed_again() {
    let (exit, stdout, stderr) = run("flushed by the run", false);
    assert_eq!((exit, stdout.as_str()), (Some(2), ""), "{stderr}");
    expect![[r#"
        error: Ferrocup could not write its output to standard output
    "#]]
    .assert_eq(&stderr);
}

fn a_flush_that_the_run_reported_is_not_tried_again_after_a_panic() {
    check(
        "flushed by the run, then panics",
        &expect![[r#"
            error: Ferrocup could not write its output to standard output

            error: Ferrocup failed, and that is a bug in Ferrocup
              = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: assertion `left != right` failed: after the flush
                        left: "flushed by the run, then panics"
                       right: "flushed by the run, then panics"
              = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
        "#]],
    );
}

/// The run was given the error of its write, so how it ends is the run's to say.
fn a_write_that_failed_is_not_tried_again_when_the_run_ends() {
    let ended = (Some(0), String::new(), String::new());
    assert_eq!(run("write failed", false), ended);
}

/// The stream is not Ferrocup's code either, so its panic is caught as one of the run is.
fn a_stream_that_panics_when_it_is_flushed_is_reported() {
    check(
        "not flushed, flush panics",
        &expect![[r#"
            error: Ferrocup failed, and that is a bug in Ferrocup
              = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: the flush
              = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
        "#]],
    );
}

/// The panic of the run was caught before the flush, so the panic of the flush is not one that
/// happens while another unwinds, and nothing is reported before the run ends.
fn a_stream_that_panics_after_the_run_did_is_in_the_same_report() {
    check(
        "panics, flush panics",
        &expect![[r#"
            error: Ferrocup failed, and that is a bug in Ferrocup
              = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: assertion `left != right` failed: the run
                        left: "panics, flush panics"
                       right: "panics, flush panics"
              = note: panicked at crates/ferrocup_cli/tests/failure.rs:LINE:COLUMN: the flush
              = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
        "#]],
    );
}

fn a_panic_that_no_guard_catches_ends_with_101_too() {
    let (exit, _, stderr) = run("no guard", false);
    assert_eq!(exit, Some(101));
    assert!(stderr.contains("nothing catches this") && !stderr.contains("Ferrocup failed"));
}
