//! What `ferr` does when a stream fails, tested through the library with streams made here.

use std::ffi::OsString;
use std::io::{self, ErrorKind, Write};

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

#[test]
fn a_result_that_could_not_be_written_is_exit_code_2_and_is_not_tried_again() {
    for argument in ["--help", "--version"] {
        for mut stdout in [
            Failing::each_write(ErrorKind::BrokenPipe),
            Failing::each_write(ErrorKind::StorageFull),
            Failing::only_the_flush(ErrorKind::BrokenPipe),
        ] {
            assert_eq!(ferr(argument, &mut stdout, &mut Vec::new()), 2);
            assert_eq!(stdout.writes, 1);
        }
    }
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
