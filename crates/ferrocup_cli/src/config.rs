//! `ferr config`: the settings for a path, and what leaves the path out.
//!
//! The design document is `docs/design/ferr-config.md`.

use std::ffi::{OsStr, OsString};
use std::fmt::Write;
use std::path::{Path, is_separator};

use ferrocup_config::{
    ConfigurationHit, FactsError, GitignoreHit, Kind, NoSettings, PathFacts, ReadFailure, Settings,
    TextPath, toml_string,
};
use ferrocup_diagnostics::{Diagnostic, Subject};
use ferrocup_workspace::{
    FERROCUP_TOML, FilePath, GITIGNORE, NotReached, PassedOver, PathError, Workspace,
    current_folder,
};

use crate::arguments::{Argument, Arguments, mistake};
use crate::exit::ConfigExit;
use crate::{Exit, Failures, Output, help, print, report};

/// What the command is asked for.
enum Request {
    /// Its help.
    Help,
    /// What is known about this path, or about the current folder.
    Path(Option<OsString>),
}

/// Runs the command.
pub(crate) fn run(mut arguments: Arguments, output: &mut Output<'_>, failures: &Failures) -> Exit {
    let given = match read(&mut arguments) {
        Ok(Request::Help) => {
            return print(help::CONFIG, ConfigExit::OutputNotWritten, output, failures);
        }
        Ok(Request::Path(given)) => given.unwrap_or_else(|| ".".into()),
        Err(mistake) => {
            report(Subject::Nothing, &[mistake], output, failures);
            return ConfigExit::ArgumentsRefused.into();
        }
    };
    let current = current_folder();
    let workspace = Workspace::new(current.clone().ok());
    let path = match workspace.path(Path::new(&given)) {
        Ok(path) => path,
        Err(error) => {
            let (diagnostic, exit) = refused(error, &given, current.err());
            report(Subject::Nothing, &[diagnostic], output, failures);
            return exit.into();
        }
    };

    let answer = answer(&workspace, &path, &given);
    for warning in workspace.take_warnings() {
        let diagnostic = warning.to_diagnostic();
        report(warning.subject(), &[diagnostic], output, failures);
    }
    if answer.is_ok()
        && let Some(not_reached) = workspace.not_reached(&path)
    {
        let diagnostic = search_misses(&workspace, &not_reached);
        let shown = workspace.shown(&path);
        report(
            Subject::File { path: &shown },
            &[diagnostic],
            output,
            failures,
        );
    }
    match answer {
        Ok(text) => print(&text, ConfigExit::OutputNotWritten, output, failures),
        Err(no_answer) => {
            no_answer.report(&workspace.shown(&path), output, failures);
            ConfigExit::NoAnswer.into()
        }
    }
}

/// Reads the arguments of the command. The error is the diagnostic for the first mistake.
fn read(arguments: &mut Arguments) -> Result<Request, Diagnostic> {
    let mut path = None;
    while let Some(argument) = arguments.next()? {
        if argument.is_help() {
            // It is used alone, as the one of `ferr` is.
            let extra = if path.is_some() {
                Some(argument)
            } else {
                arguments.next()?
            };
            return match extra {
                None => Ok(Request::Help),
                Some(extra) => Err(arguments.unexpected(&extra)),
            };
        }
        match argument {
            Argument::Option(option) => return Err(arguments.unknown_option(&option)),
            // It often means standard input, which this command does not read.
            Argument::Value(value) if value == "-" => {
                return Err(mistake(
                    "`-` is not a path",
                    "write `./-` for a file of that name",
                ));
            }
            Argument::Value(value) if path.is_none() => path = Some(value),
            extra @ Argument::Value(_) => return Err(arguments.unexpected(&extra)),
        }
    }
    Ok(Request::Path(path))
}

/// The diagnostic for an argument that is no path, and the exit code. `current` says why there is no
/// current folder, when there is none.
fn refused(
    error: PathError,
    given: &OsStr,
    current: Option<ReadFailure>,
) -> (Diagnostic, ConfigExit) {
    match error {
        PathError::Empty => (
            mistake("the path is empty", "write `.` for the current folder"),
            ConfigExit::ArgumentsRefused,
        ),
        PathError::DriveWithoutRoot => (
            mistake(
                format!(
                    "the path `{}` names a drive and no root",
                    given.to_string_lossy()
                ),
                "write the path in full, with a `/` after the drive",
            ),
            ConfigExit::ArgumentsRefused,
        ),
        PathError::Relative => {
            let why = current.unwrap_or(ReadFailure::Other).words("folder");
            (
                mistake(
                    format!("cannot use the current folder: {why}"),
                    "write the path in full, or run `ferr` in another folder",
                ),
                ConfigExit::NoAnswer,
            )
        }
    }
}

/// Why there is no answer for a path.
enum NoAnswer {
    /// The path can't be used.
    Path(ReadFailure),
    /// The facts of the path can't be given.
    Facts(FactsError),
    /// The path has no settings. A `.gitignore` file may ignore it, and the note says so.
    Settings {
        reason: NoSettings,
        ignored: Option<String>,
    },
    /// The facts name a folder that is not above the path. That should not be possible.
    Impossible,
}

/// The settings for `path` as TOML, after a header with what else is known about it. `given` is the
/// path as it was typed.
fn answer(workspace: &Workspace, path: &FilePath, given: &OsStr) -> Result<String, NoAnswer> {
    let kind = match workspace.kind(path).map_err(NoAnswer::Path)? {
        Some(kind) => kind,
        // A `FilePath` no longer has the end that says so.
        None if is_written_as_folder(given) => Kind::Folder,
        None => Kind::File,
    };
    let facts = workspace.facts(path, kind).map_err(NoAnswer::Facts)?;
    // The facts name the folder of a file, in the form that patterns are matched against.
    let shown = |folder: &TextPath, name| {
        let folder = path.at_or_above(folder).ok_or(NoAnswer::Impossible)?;
        Ok(workspace.shown(&folder.join(name)))
    };
    let gitignore = match &facts.left_out.by_gitignore {
        Some(hit) => Some((hit, shown(&hit.folder, GITIGNORE)?)),
        None => None,
    };
    match (facts.settings, facts.settings_from) {
        (Ok(settings), Some(folder)) => Ok(document(
            &workspace.shown(path),
            &shown(folder, FERROCUP_TOML)?,
            settings,
            &facts,
            gitignore,
        )),
        (Ok(_), None) => Err(NoAnswer::Impossible),
        (Err(reason), _) => Err(NoAnswer::Settings {
            reason: reason.clone(),
            ignored: gitignore.map(|(hit, file)| {
                let GitignoreHit { line, pattern, .. } = hit;
                let (file, pattern) = (on_one_line(&file), on_one_line(pattern));
                format!("line {line} of `{file}` ignores this path: `{pattern}`")
            }),
        }),
    }
}

/// The warning for a file that is not left out, and that a search of a folder does not reach.
fn search_misses(workspace: &Workspace, not_reached: &NotReached<'_>) -> Diagnostic {
    let NotReached { start, at, why } = not_reached;
    let warning = Diagnostic::warning(format!(
        "Ferrocup does not reach this path when it searches the folder `{}`",
        workspace.shown(start)
    ));
    let entry = on_one_line(&workspace.shown(at));
    let facts = match why {
        PassedOver::Link => {
            return warning.with_note(format!(
                "a search passes over symbolic links, and `{entry}` is one"
            ));
        }
        PassedOver::Git => {
            return warning.with_note(format!(
                "a search does not enter a `.git` folder, and `{entry}` is one"
            ));
        }
        PassedOver::LeftOut(facts) => facts,
    };
    // The folder is always above the entry. If it were not, the name alone would still be right.
    let shown = |folder: Option<&TextPath>, name: &str| {
        let folder = folder.and_then(|folder| at.at_or_above(folder));
        folder.map_or_else(
            || name.to_owned(),
            |folder| workspace.shown(&folder.join(name)),
        )
    };
    let by_gitignore = facts.left_out.by_gitignore.as_ref().map(|hit| {
        let file = on_one_line(&shown(Some(&hit.folder), GITIGNORE));
        let GitignoreHit { line, pattern, .. } = hit;
        let pattern = on_one_line(pattern);
        format!("line {line} of `{file}` ignores it: `{pattern}`")
    });
    let by_configuration = facts.left_out.by_configuration.as_ref().map(|hit| {
        let file = on_one_line(&shown(facts.settings_from, FERROCUP_TOML));
        match hit {
            // An entry holds no line break: a file with one that does has an error, and no answer.
            ConfigurationHit::Exclude(entry) => {
                format!("`exclude` in `{file}` matches it: `{}`", entry.text())
            }
            ConfigurationHit::Include => format!("`include` in `{file}` does not take it"),
        }
    });
    by_gitignore
        .into_iter()
        .chain(by_configuration)
        .fold(warning, |warning, reason| {
            warning.with_note(format!(
                "a search does not enter `{entry}`, because {reason}"
            ))
        })
}

/// A path or a pattern as a note quotes it. A note starts a new line at each line ending, and a
/// name can hold one, so each is written as its code point, as a header writes it.
fn on_one_line(quoted: &str) -> String {
    quoted.replace('\n', "<U+000A>").replace('\r', "<U+000D>")
}

/// Whether the path was written as one of a folder: with a separator, a `.` or a `..` at its end.
fn is_written_as_folder(given: &OsStr) -> bool {
    let given = given.to_string_lossy();
    let last = given.rsplit(is_separator).next();
    matches!(last, Some("" | "." | ".."))
}

/// The whole of what the command prints. Without the `# ` at its start, each line of the header is a
/// line of TOML.
fn document(
    path: &str,
    settings_from: &str,
    settings: &Settings,
    facts: &PathFacts<'_>,
    gitignore: Option<(&GitignoreHit, String)>,
) -> String {
    let configuration = &facts.left_out.by_configuration;
    let left_out = gitignore.is_some() || configuration.is_some();
    let mut text = format!(
        "# path = {}\n# settings-from = {}\n# left-out = {left_out}\n",
        toml_string(path),
        toml_string(settings_from),
    );
    // Writing to a `String` never fails.
    if let Some((hit, file)) = gitignore {
        let _ = writeln!(
            text,
            "# left-out-by-gitignore = {{ file = {}, line = {}, pattern = {} }}",
            toml_string(&file),
            hit.line,
            toml_string(&hit.pattern),
        );
    }
    if let Some(hit) = configuration {
        let by = match hit {
            ConfigurationHit::Exclude(entry) => {
                format!("key = \"exclude\", pattern = {}", toml_string(entry.text()))
            }
            ConfigurationHit::Include => "key = \"include\"".to_owned(),
        };
        let _ = writeln!(text, "# left-out-by-configuration = {{ {by} }}");
    }
    text.push('\n');
    text += &settings.to_toml();
    text
}

impl NoAnswer {
    /// Reports it. `asked` is the path as it is shown.
    fn report(&self, asked: &str, output: &mut Output<'_>, failures: &Failures) {
        match self {
            Self::Path(failure) => {
                let why = failure.words("file or a folder");
                let diagnostic = Diagnostic::error(format!("cannot use this path: {why}"));
                report(
                    Subject::File { path: asked },
                    &[diagnostic],
                    output,
                    failures,
                );
            }
            Self::Facts(error) => {
                report(error.subject(), &[error.to_diagnostic()], output, failures);
            }
            Self::Settings { reason, ignored } => {
                let mut diagnostics = reason.to_diagnostics();
                if let (NoSettings::NoFile, Some(ignored)) = (reason, ignored) {
                    diagnostics = diagnostics
                        .into_iter()
                        .map(|diagnostic| diagnostic.with_note(ignored))
                        .collect();
                }
                report(reason.subject(asked), &diagnostics, output, failures);
            }
            Self::Impossible => {
                failures.hand_over("the facts of a path name a folder that is not above it");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_names_a_drive_and_no_root_is_a_mistake() {
        let (diagnostic, exit) = refused(PathError::DriveWithoutRoot, "C:src".as_ref(), None);
        assert_eq!(
            diagnostic.message(),
            "the path `C:src` names a drive and no root"
        );
        assert_eq!(exit, ConfigExit::ArgumentsRefused);
    }
}
