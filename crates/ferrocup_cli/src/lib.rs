//! The commands of `ferr`, and their frame: how arguments are read, the help and the version, the exit
//! codes, the one layer that all output goes through, and the report when Ferrocup itself fails.
//!
//! The binary's `main` opens the streams and calls [`run`] inside [`guard`], so everything here can
//! be tested with arguments and streams that a test makes.
//!
//! The design document of the frame is `docs/design/cli.md`, and each command has one of its own.

// Without unwinding, a panic could not be caught and reported.
#[cfg(not(panic = "unwind"))]
compile_error!("`ferr` needs a profile with `panic = \"unwind\"`");

mod arguments;
mod command;
mod config;
mod exit;
mod failure;
mod fmt;
mod help;
mod interrupt;
mod licenses;
mod lsp;
mod output;
mod path;

use std::ffi::OsString;
use std::io::Read;

use ferrocup_diagnostics::{Diagnostic, Subject, to_text};

use arguments::{Arguments, Request};
use exit::FrameExit;

pub use exit::Exit;
pub use failure::{Failures, Panic, guard};
pub use output::Output;

/// What `ferr --version` prints.
const VERSION: &str = concat!("ferr ", env!("CARGO_PKG_VERSION"), "\n");

/// Runs `ferr` with `arguments`, which leave out the program's own name. A failure of Ferrocup's own
/// that is no panic goes into `failures`. `input` is standard input, which is read only when the
/// arguments ask for it. The language server reads it on a thread of its own, which may still wait for
/// more when this returns.
pub fn run(
    arguments: impl IntoIterator<Item = OsString>,
    input: impl Read + Send + 'static,
    output: &mut Output<'_>,
    failures: &Failures,
) -> Exit {
    let mut arguments = Arguments::new(arguments);
    let result = match arguments::read(&mut arguments) {
        Ok(Request::Help) => help::ferr(),
        Ok(Request::Version) => VERSION.to_owned(),
        Ok(Request::Command(command)) => return command.run(arguments, input, output, failures),
        Err(mistake) => {
            report(Subject::Nothing, &[mistake], output, failures);
            return FrameExit::ArgumentsRefused.into();
        }
    };
    print(&result, FrameExit::OutputNotWritten, output, failures)
}

/// Writes the result of a run to standard output. The run ends with `not_written` when that fails.
fn print(
    result: &str,
    not_written: impl Into<Exit>,
    output: &mut Output<'_>,
    failures: &Failures,
) -> Exit {
    match output
        .result(result.as_bytes())
        .and_then(|()| output.flush())
    {
        Ok(()) => Exit::SUCCESS,
        Err(error) => {
            let diagnostic = output::not_written(&error);
            report(Subject::Nothing, &[diagnostic], output, failures);
            not_written.into()
        }
    }
}

/// Writes the diagnostics of one subject to standard error.
fn report(
    subject: Subject<'_>,
    diagnostics: &[Diagnostic],
    output: &mut Output<'_>,
    failures: &Failures,
) {
    report_first(subject, diagnostics, 0, output, failures);
}

/// The same for a file that has `left_out` more syntax errors than `diagnostics` holds.
fn report_first(
    subject: Subject<'_>,
    diagnostics: &[Diagnostic],
    left_out: u32,
    output: &mut Output<'_>,
    failures: &Failures,
) {
    match to_text(subject, diagnostics, left_out) {
        Ok(shown) => output.diagnostics(&shown),
        Err(error) => failures.hand_over(error.to_string()),
    }
}
