//! The `ferr` binary. It opens the streams, takes the arguments, and hands them to the library,
//! where everything else is.

use std::process::ExitCode;
use std::{env, io};

use ferrocup_cli::Output;

#[expect(
    clippy::disallowed_methods,
    reason = "the one place that opens the standard streams, which all output is then written to through `Output`"
)]
fn main() -> ExitCode {
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr();
    let mut output = Output::new(&mut stdout, &mut stderr);
    // The first argument is the name `ferr` was started by, which no message shows.
    ferrocup_cli::run(env::args_os().skip(1), &mut output).into()
}
