//! `ferr lsp`: the language server, on standard input and standard output.
//!
//! The server is in `ferrocup_lsp`, and this command hands it the streams. The design document is
//! `docs/design/language-server.md`.

use std::io::Read;

use ferrocup_diagnostics::{Diagnostic, Subject, to_text};
use ferrocup_lsp::{PanicReport, Stopped, serve};

use crate::arguments::{Argument, Arguments};
use crate::exit::LspExit;
use crate::output::not_written;
use crate::{Exit, Failures, Output, help, print, report};

/// The option that language clients commonly pass. It asks for the only streams that there are.
const STDIO: &str = "--stdio";

/// What the command is asked for.
enum Request {
    /// Its help.
    Help,
    /// To run the server.
    Serve,
}

/// Runs the command.
pub(crate) fn run(
    mut arguments: Arguments,
    input: impl Read + Send + 'static,
    output: &mut Output<'_>,
    failures: &Failures,
) -> Exit {
    match read(&mut arguments) {
        Ok(Request::Help) => return print(help::LSP, LspExit::StreamBroken, output, failures),
        Ok(Request::Serve) => {}
        Err(mistake) => {
            report(Subject::Nothing, &[mistake], output, failures);
            return LspExit::ArgumentsRefused.into();
        }
    }
    let (stdout, errors) = match output.lend() {
        Ok(streams) => streams,
        Err(error) => {
            report(Subject::Nothing, &[not_written(&error)], output, failures);
            return LspExit::StreamBroken.into();
        }
    };
    let log =
        |subject: Subject<'_>, diagnostic: Diagnostic| match to_text(subject, &[diagnostic], 0) {
            Ok(shown) => errors.diagnostics(&shown),
            Err(error) => failures.hand_over(error.to_string()),
        };
    let caught = failures.clone();
    let take_panic = move || {
        let panic = caught.take_caught()?;
        Some(PanicReport {
            place: panic.place,
            message: panic.message,
        })
    };
    match serve(input, stdout, log, take_panic) {
        Stopped::AfterShutdown => Exit::SUCCESS,
        Stopped::WithoutShutdown => LspExit::WithoutShutdown.into(),
        Stopped::StreamBroken => LspExit::StreamBroken.into(),
    }
}

/// Reads the arguments of the command. The error is the diagnostic for the first mistake.
fn read(arguments: &mut Arguments) -> Result<Request, Diagnostic> {
    let Some(first) = arguments.next()? else {
        return Ok(Request::Serve);
    };
    let request = match &first {
        argument if argument.is_help() => Request::Help,
        Argument::Option(option) if option == STDIO => Request::Serve,
        Argument::Option(option) => return Err(arguments.unknown_option(option)),
        Argument::Value(_) => return Err(arguments.unexpected(&first)),
    };
    match arguments.next()? {
        None => Ok(request),
        Some(Argument::Option(option)) if option == STDIO && matches!(request, Request::Serve) => {
            Err(arguments.repeated(&option))
        }
        Some(extra) => Err(match (&request, &extra) {
            (Request::Serve, Argument::Option(option)) if !extra.is_help() => {
                arguments.unknown_option(option)
            }
            _ => arguments.unexpected(&extra),
        }),
    }
}
