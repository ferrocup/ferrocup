//! The frame of `ferr`: how its arguments are read, its help and its version, its exit codes, and
//! the one layer that all output goes through.
//!
//! The binary's `main` opens the streams and calls [`run`], so everything here can be tested with
//! arguments and streams that a test makes.
//!
//! The design document is `docs/design/cli.md`.

mod arguments;
mod exit;
mod help;
mod output;

use std::ffi::OsString;

use ferrocup_diagnostics::{Diagnostic, Subject, to_text};

use arguments::Request;
use exit::FrameExit;

pub use exit::Exit;
pub use output::Output;

/// What `ferr --version` prints.
const VERSION: &str = concat!("ferr ", env!("CARGO_PKG_VERSION"), "\n");

/// Runs `ferr` with `arguments`, which leave out the program's own name.
pub fn run(arguments: impl IntoIterator<Item = OsString>, output: &mut Output<'_>) -> Exit {
    let result = match arguments::read(arguments) {
        Ok(Request::Help) => help::FERR,
        Ok(Request::Version) => VERSION,
        Err(mistake) => {
            report(&mistake, output);
            return FrameExit::ArgumentsRefused.into();
        }
    };
    match output
        .result(result.as_bytes())
        .and_then(|()| output.flush())
    {
        Ok(()) => Exit::SUCCESS,
        Err(error) => {
            report(&output::not_written(&error), output);
            FrameExit::OutputNotWritten.into()
        }
    }
}

/// Writes a diagnostic that is about no file to standard error.
fn report(diagnostic: &Diagnostic, output: &mut Output<'_>) {
    // Only a diagnostic with a range can't be shown, and one about no file has none.
    if let Ok(shown) = to_text(Subject::Nothing, std::slice::from_ref(diagnostic)) {
        output.diagnostics(&shown);
    }
}
