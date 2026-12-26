//! The frame of `ferr`: how its arguments are read, its help and its version, its exit codes, the
//! one layer that all output goes through, and the report when Ferrocup itself fails.
//!
//! The binary's `main` opens the streams and calls [`run`] inside [`guard`], so everything here can
//! be tested with arguments and streams that a test makes.
//!
//! The design document is `docs/design/cli.md`.

// Without unwinding, a panic could not be caught and reported.
#[cfg(not(panic = "unwind"))]
compile_error!("`ferr` needs a profile with `panic = \"unwind\"`");

mod arguments;
mod exit;
mod failure;
mod help;
mod output;

use std::ffi::OsString;

use ferrocup_diagnostics::{Diagnostic, Subject, to_text};

use arguments::Request;
use exit::FrameExit;

pub use exit::Exit;
pub use failure::{Failures, Panic, guard};
pub use output::Output;

/// What `ferr --version` prints.
const VERSION: &str = concat!("ferr ", env!("CARGO_PKG_VERSION"), "\n");

/// Runs `ferr` with `arguments`, which leave out the program's own name. A failure of Ferrocup's own
/// that is no panic goes into `failures`.
pub fn run(
    arguments: impl IntoIterator<Item = OsString>,
    output: &mut Output<'_>,
    failures: &Failures,
) -> Exit {
    let result = match arguments::read(arguments) {
        Ok(Request::Help) => help::FERR,
        Ok(Request::Version) => VERSION,
        Err(mistake) => {
            report(&mistake, output, failures);
            return FrameExit::ArgumentsRefused.into();
        }
    };
    match output
        .result(result.as_bytes())
        .and_then(|()| output.flush())
    {
        Ok(()) => Exit::SUCCESS,
        Err(error) => {
            report(&output::not_written(&error), output, failures);
            FrameExit::OutputNotWritten.into()
        }
    }
}

/// Writes a diagnostic that is about no file to standard error.
fn report(diagnostic: &Diagnostic, output: &mut Output<'_>, failures: &Failures) {
    match to_text(Subject::Nothing, std::slice::from_ref(diagnostic), 0) {
        Ok(shown) => output.diagnostics(&shown),
        Err(error) => failures.hand_over(error.to_string()),
    }
}
