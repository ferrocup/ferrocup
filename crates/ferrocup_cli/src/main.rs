//! The `ferr` binary. It opens the streams, takes the arguments and finds out what decides whether
//! there is color. It hands them to the library, inside the guard that reports a failure of
//! Ferrocup's own. Everything else is in the library.

use std::io::IsTerminal;
use std::process::ExitCode;
use std::{env, io};

use ferrocup_cli::Output;

#[expect(
    clippy::disallowed_methods,
    reason = "the one place that opens the standard streams, which are then written to through `Output` and by the guard"
)]
fn main() -> ExitCode {
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr();
    let on_a_terminal = stderr.is_terminal();
    let no_color = env::var_os("NO_COLOR");
    let mut output =
        Output::new(&mut stdout, &mut stderr).with_color(on_a_terminal, no_color.as_deref());
    // The first argument is the name `ferr` was started by, which no message shows.
    let arguments = env::args_os().skip(1);
    ferrocup_cli::guard(&mut output, io::stderr(), |output, failures| {
        ferrocup_cli::run(arguments, output, failures)
    })
    .into()
}
