//! What `ferr` does when a stream fails, tested through the library with streams made here.
#![expect(
    clippy::unwrap_used,
    clippy::needless_raw_string_hashes,
    reason = "output that is not UTF-8 fails the test, and expect-test writes every snapshot with hashes"
)]

use std::ffi::OsString;
use std::io::{self, ErrorKind, Write};

use expect_test::{Expect, expect};
use ferrocup_cli::{Output, run};

/// A stream that fails each write, or only the flush, and counts what was tried.
struct Failing {
    kind: ErrorKind,
    only_the_flush: bool,
    writes: usize,
}

impl Failing {
    fn each_write(kind: ErrorKind) -> Self {
        Self {
            kind,
            only_the_flush: false,
            writes: 0,
        }
    }

    fn only_the_flush(kind: ErrorKind) -> Self {
        Self {
            only_the_flush: true,
            ..Self::each_write(kind)
        }
    }
}

impl Write for Failing {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        if self.only_the_flush {
            Ok(bytes.len())
        } else {
            Err(self.kind.into())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(self.kind.into())
    }
}

/// Runs `ferr` with one argument, and gives its exit code.
fn ferr(argument: &str, stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    run([OsString::from(argument)], &mut Output::new(stdout, stderr)).number()
}

/// Runs `ferr` with a standard output that fails, and compares what is reported.
#[track_caller]
fn check(argument: &str, mut stdout: Failing, expected: &Expect) {
    let mut stderr = Vec::new();
    assert_eq!(ferr(argument, &mut stdout, &mut stderr), 2);
    // It stops at the failure, and does not try again.
    assert_eq!(stdout.writes, 1);
    expected.assert_eq(&String::from_utf8(stderr).unwrap());
}

#[test]
fn a_reader_that_has_gone_is_reported_with_a_note() {
    check(
        "--help",
        Failing::each_write(ErrorKind::BrokenPipe),
        &expect![[r#"
            error: Ferrocup could not write its output to standard output
              = note: the program reading it stopped before the end
        "#]],
    );
}

#[test]
fn an_output_that_is_full_is_reported_without_the_note() {
    check(
        "--version",
        Failing::each_write(ErrorKind::StorageFull),
        &expect![[r#"
            error: Ferrocup could not write its output to standard output
        "#]],
    );
}

#[test]
fn a_flush_that_fails_is_reported_as_a_write_is() {
    check(
        "--help",
        Failing::only_the_flush(ErrorKind::BrokenPipe),
        &expect![[r#"
            error: Ferrocup could not write its output to standard output
              = note: the program reading it stopped before the end
        "#]],
    );
    check(
        "--help",
        Failing::only_the_flush(ErrorKind::Other),
        &expect![[r#"
            error: Ferrocup could not write its output to standard output
        "#]],
    );
}

#[test]
fn a_report_that_could_not_be_written_changes_no_exit_code() {
    let mut stdout = Failing::each_write(ErrorKind::BrokenPipe);
    let mut stderr = Failing::each_write(ErrorKind::BrokenPipe);
    assert_eq!(ferr("--help", &mut stdout, &mut stderr), 2);
    assert_eq!((stdout.writes, stderr.writes), (1, 1));
}

#[test]
fn a_standard_error_that_fails_changes_no_exit_code() {
    let mut stderr = Failing::each_write(ErrorKind::BrokenPipe);
    assert_eq!(ferr("--fast", &mut Vec::new(), &mut stderr), 1);
    assert_eq!(stderr.writes, 1);
}

#[test]
fn a_standard_output_that_keeps_nothing_is_success() {
    let mut stderr = Vec::new();
    assert_eq!(ferr("--help", &mut io::sink(), &mut stderr), 0);
    assert_eq!(stderr, b"");
}
