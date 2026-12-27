//! `ferr fmt`: formats the Java files of a project.
//!
//! The engine decides what becomes of each file, and this command does it. The design document is
//! `docs/design/engine.md`.

mod file;
mod lines;
mod reports;
mod stdin;

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::path::Path;

use ferrocup_config::Kind;
use ferrocup_diagnostics::{Diagnostic, Subject};
use ferrocup_java_syntax::STACK_SIZE;
use ferrocup_workspace::{
    Found, PathError, SpawnError, StopFlag, WalkError, Workspace, available_threads,
    current_folder, run as run_in_parallel,
};

use crate::arguments::{Argument, Arguments, mistake};
use crate::exit::FmtExit;
use crate::interrupt::{self, NotCaught};
use crate::{Exit, Failures, Output, help, path, print, report};
use lines::Lines;
use reports::Reports;

const CHECK: &str = "--check";
const LINES: &str = "--lines";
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
    /// The lines that are formatted, when it is not the whole file. There is one path then.
    lines: Option<Lines>,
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
    let stop = StopFlag::default();
    let mut workspace = Workspace::new(current.clone().ok()).stopped_by(stop.clone());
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
        let (mode, lines) = (options.mode, options.lines.as_ref());
        return stdin::format(&workspace, path, mode, lines, input, output, failures);
    }
    if options.lines.is_some()
        && let [path] = paths.as_slice()
        && workspace.kind(path) == Ok(Some(Kind::Folder))
    {
        report(Subject::Nothing, &[lines::not_one_file()], output, failures);
        return FmtExit::ArgumentsRefused.into();
    }
    // An interrupt ends a run that writes no file as it ends any other program.
    if options.mode == Mode::Write
        && let Err(NotCaught) = interrupt::catch(stop)
    {
        let diagnostic =
            Diagnostic::error("the system lets Ferrocup catch no interrupt, so nothing was done")
                .with_note("an interrupt could then leave a file part written");
        report(Subject::Nothing, &[diagnostic], output, failures);
        return FmtExit::Reported.into();
    }
    let threads = options.threads.flatten().unwrap_or_else(available_threads);
    format_files(
        &workspace,
        workspace.walk(&paths),
        options.mode,
        options.lines.as_ref(),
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
            Argument::Option(option) if option == LINES => {
                if options.lines.is_some() {
                    return Err(arguments.repeated(&option));
                }
                options.lines = Some(Lines::of(&arguments.value_of(&option)?)?);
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
    if options.lines.is_some() && options.stdin_filepath.is_none() && options.paths.len() != 1 {
        return Err(lines::not_one_file());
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
/// those of a walk of `workspace`. The run ends early when the stop flag of `workspace` is set.
fn format_files<'a>(
    workspace: &'a Workspace,
    files: impl Iterator<Item = Result<Found<'a>, WalkError>> + Send,
    mode: Mode,
    lines: Option<&Lines>,
    threads: NonZeroUsize,
    output: &mut Output<'_>,
    failures: &Failures,
) -> Exit {
    let mut reports = Reports::new(workspace, mode, output, failures);
    let result = run_in_parallel(
        files,
        threads,
        STACK_SIZE,
        |found| file::format(workspace, mode, lines, found),
        || failures.caught(),
        |outcome| {
            let next = reports.add(outcome);
            if workspace.is_stopped() {
                ControlFlow::Break(())
            } else {
                next
            }
        },
    );
    match result {
        Ok(()) if workspace.is_stopped() => reports.finish_interrupted(),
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
    use std::{fs, iter};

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

    /// Formats three files on one thread, with the stop flag set when file number `stop_at` is asked
    /// for, counted from 0. Gives the exit code, the reports and what each file holds.
    #[expect(
        clippy::disallowed_methods,
        reason = "the test makes the files that are formatted"
    )]
    fn format_and_stop(stop_at: usize) -> (u8, String, [String; 3]) {
        let folder = std::env::temp_dir().join(format!(
            "ferrocup-interrupt-{}-{stop_at}",
            std::process::id()
        ));
        fs::create_dir_all(folder.join(".git")).unwrap();
        let version = ferrocup_config::FERROCUP_VERSION;
        let toml = format!("java-version = 17\nferrocup-version = \"{version}\"\n");
        fs::write(folder.join("ferrocup.toml"), toml).unwrap();
        let files = ["A.java", "B.java", "C.java"].map(|name| folder.join(name));
        for file in &files {
            fs::write(file, "class A {}\r\n").unwrap();
        }

        let stop = StopFlag::default();
        let workspace = Workspace::new(None).stopped_by(stop.clone());
        // Named paths are taken in their order, and a walk of the folder would have none.
        let paths = files.each_ref().map(|file| workspace.path(file).unwrap());
        let mut asked_for = 0;
        let mut walk = workspace.walk(&paths);
        let found = iter::from_fn(|| {
            if asked_for == stop_at {
                stop.set();
            }
            asked_for += 1;
            walk.next()
        });
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let exit = format_files(
            &workspace,
            found,
            Mode::Write,
            None,
            NonZeroUsize::MIN,
            &mut Output::new(&mut stdout, &mut stderr),
            &Failures::default(),
        );
        let held = files.map(|file| fs::read_to_string(file).unwrap());
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(stdout, b"");
        (exit.number(), String::from_utf8(stderr).unwrap(), held)
    }

    #[test]
    fn no_file_is_written_once_the_flag_is_set() {
        let (old, new) = ("class A {}\r\n", "class A {}\n");
        for (stop_at, held, line) in [
            (0, [old, old, old], "0 files written"),
            (
                1,
                [new, old, old],
                "1 file written (1 only for line endings)",
            ),
            (
                2,
                [new, new, old],
                "2 files written (2 only for line endings)",
            ),
        ] {
            let (exit, stderr, files) = format_and_stop(stop_at);
            assert_eq!((exit, files), (5, held.map(str::to_owned)));
            assert_eq!(
                stderr,
                format!(
                    "error: the run was interrupted\n  \
                     = note: the interrupt cut no write short\n\n\
                     {line}, 0 already formatted, 0 reported\n"
                )
            );
        }
    }
}
