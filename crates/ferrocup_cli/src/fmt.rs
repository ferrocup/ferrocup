//! `ferr fmt`: formats the Java files of a project.
//!
//! The engine decides what becomes of each file, and this command does it. The design document is
//! `docs/design/engine.md`.

mod file;
mod reports;
mod stdin;

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::num::NonZeroUsize;
use std::path::Path;

use ferrocup_diagnostics::{Diagnostic, Subject};
use ferrocup_java_syntax::STACK_SIZE;
use ferrocup_workspace::{
    Found, PathError, SpawnError, WalkError, Workspace, available_threads, current_folder,
    run as run_in_parallel,
};

use crate::arguments::{Argument, Arguments, mistake};
use crate::exit::FmtExit;
use crate::{Exit, Failures, Output, help, path, print, report};
use reports::Reports;

const CHECK: &str = "--check";
const NO_GITIGNORE: &str = "--no-gitignore";
const STDIN_FILEPATH: &str = "--stdin-filepath";
const THREADS: &str = "--threads";

/// What the command is asked for.
enum Request {
    /// Its help.
    Help,
    /// To format.
    Format(Options),
}

#[derive(Default)]
struct Options {
    mode: Mode,
    no_gitignore: bool,
    /// How many threads are used. Without a number, the system says how many.
    threads: Option<Threads>,
    /// The files and folders, as they were typed.
    paths: Vec<OsString>,
    /// The path that the text of standard input belongs to, as it was typed. There are no other paths
    /// then.
    stdin_filepath: Option<OsString>,
}

/// What is done with a file whose text would change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    /// The new text is written into it, or to standard output when the text is that of standard input.
    #[default]
    Write,
    /// It is listed, and no file is written.
    Check,
}

/// A value of `--threads`. It is `None` for `0`.
type Threads = Option<NonZeroUsize>;

/// Runs the command.
pub(crate) fn run(
    mut arguments: Arguments,
    input: &mut dyn Read,
    output: &mut Output<'_>,
    failures: &Failures,
) -> Exit {
    let mut options = match read(&mut arguments) {
        Ok(Request::Help) => {
            return print(help::FMT, FmtExit::OutputNotWritten, output, failures);
        }
        Ok(Request::Format(options)) => options,
        Err(mistake) => {
            report(Subject::Nothing, &[mistake], output, failures);
            return FmtExit::ArgumentsRefused.into();
        }
    };
    if options.paths.is_empty() && options.stdin_filepath.is_none() {
        options.paths.push(".".into());
    }

    let current = current_folder();
    let mut workspace = Workspace::new(current.clone().ok());
    if options.no_gitignore {
        workspace = workspace.without_gitignore();
    }
    // Each argument is looked at before the first file is, so that a mistake in one changes nothing.
    let mut paths = Vec::new();
    for given in options.stdin_filepath.iter().chain(&options.paths) {
        match workspace.path(Path::new(given)) {
            Ok(path) => paths.push(path),
            Err(error) => {
                let diagnostic = path::refused(error, given, current.err());
                report(Subject::Nothing, &[diagnostic], output, failures);
                return match error {
                    PathError::Empty | PathError::DriveWithoutRoot => FmtExit::ArgumentsRefused,
                    PathError::Relative => FmtExit::Reported,
                }
                .into();
            }
        }
    }
    if options.stdin_filepath.is_some()
        && let Some(path) = paths.pop()
    {
        return stdin::format(&workspace, path, options.mode, input, output, failures);
    }
    let threads = options.threads.flatten().unwrap_or_else(available_threads);
    format_files(
        &workspace,
        workspace.walk(&paths),
        options.mode,
        threads,
        output,
        failures,
    )
}

/// Reads the arguments of the command. The error is the diagnostic for the first mistake.
fn read(arguments: &mut Arguments) -> Result<Request, Diagnostic> {
    let mut options = Options::default();
    let mut is_first = true;
    while let Some(argument) = arguments.next()? {
        if argument.is_help() {
            // It is used alone, as the one of `ferr` is.
            let extra = if is_first {
                arguments.next()?
            } else {
                Some(argument)
            };
            return match extra {
                None => Ok(Request::Help),
                Some(extra) => Err(arguments.unexpected(&extra)),
            };
        }
        is_first = false;
        match argument {
            Argument::Option(option) if option == CHECK => {
                if options.mode == Mode::Check {
                    return Err(arguments.repeated(&option));
                }
                options.mode = Mode::Check;
            }
            Argument::Option(option) if option == NO_GITIGNORE => {
                if options.no_gitignore {
                    return Err(arguments.repeated(&option));
                }
                options.no_gitignore = true;
            }
            Argument::Option(option) if option == THREADS => {
                if options.threads.is_some() {
                    return Err(arguments.repeated(&option));
                }
                options.threads = Some(threads(&arguments.value_of(&option)?)?);
            }
            Argument::Option(option) if option == STDIN_FILEPATH => {
                if options.stdin_filepath.is_some() {
                    return Err(arguments.repeated(&option));
                }
                options.stdin_filepath = Some(stdin_filepath(arguments.value_of(&option)?)?);
            }
            Argument::Option(option) => return Err(arguments.unknown_option(&option)),
            // `-` stands for standard input in other tools, which was asked for already.
            Argument::Value(value) if value == "-" && options.stdin_filepath.is_none() => {
                return Err(not_a_path());
            }
            Argument::Value(value) => options.paths.push(value),
        }
        // The path of standard input is the only one, wherever it is placed.
        if options.stdin_filepath.is_some()
            && let Some(path) = options.paths.first()
        {
            return Err(arguments.unexpected(&Argument::Value(path.clone())));
        }
    }
    Ok(Request::Format(options))
}

/// The path that a value of `--stdin-filepath` gives, as it was typed.
fn stdin_filepath(value: OsString) -> Result<OsString, Diagnostic> {
    if value.is_empty() {
        return Err(mistake(
            "the path is empty",
            "write the path of the file that the text belongs to",
        ));
    }
    if value == "-" {
        return Err(not_a_path());
    }
    Ok(value)
}

/// The mistake of a `-` where a path belongs.
fn not_a_path() -> Diagnostic {
    mistake(
        "`-` is not a path",
        format!(
            "use `{STDIN_FILEPATH} <PATH>` for standard input, or write `./-` for a file of that name"
        ),
    )
}

/// The number of threads that a value of `--threads` asks for.
fn threads(value: &OsStr) -> Result<Threads, Diagnostic> {
    let text = value.to_string_lossy();
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(mistake(
            format!("option `{THREADS}` takes a whole number, and this is `{text}`"),
            "write `0`, or leave the option out, for as many as the system can run at once",
        ));
    }
    // A number too large to be one here is more threads than any system starts.
    Ok(NonZeroUsize::new(text.parse().unwrap_or(usize::MAX)))
}

/// Formats or checks `files` on up to `threads` threads, and reports what became of them. They are
/// those of a walk of `workspace`.
fn format_files<'a>(
    workspace: &'a Workspace,
    files: impl Iterator<Item = Result<Found<'a>, WalkError>> + Send,
    mode: Mode,
    threads: NonZeroUsize,
    output: &mut Output<'_>,
    failures: &Failures,
) -> Exit {
    let mut reports = Reports::new(workspace, mode, output, failures);
    let result = run_in_parallel(
        files,
        threads,
        STACK_SIZE,
        |found| file::format(workspace, mode, found),
        || failures.caught(),
        |outcome| reports.add(outcome),
    );
    match result {
        Ok(()) => reports.finish(),
        Err(SpawnError) => no_thread(output, failures),
    }
}

fn no_thread(output: &mut Output<'_>, failures: &Failures) -> Exit {
    let diagnostic = Diagnostic::error("the system starts no thread, so nothing was done");
    report(Subject::Nothing, &[diagnostic], output, failures);
    FmtExit::Reported.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_of_threads_is_read_as_it_is_and_0_is_none() {
        for (value, number) in [
            ("0", None),
            ("000", None),
            ("1", Some(1)),
            ("012", Some(12)),
            ("99999999999999999999999999", Some(usize::MAX)),
        ] {
            let number = number.and_then(NonZeroUsize::new);
            assert_eq!(threads(value.as_ref()), Ok(number), "{value}");
        }
    }
}
