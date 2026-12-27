//! What a worker does: a piece of work that reads the disk or parses, from the values it is handed.

use std::sync::Arc;

use ferrocup_config::{ConfigurationHit, Kind, PathFacts, TextPath};
use ferrocup_diagnostics::{Diagnostic, Subject, to_text};
use ferrocup_engine::{Admission, FileResult, Part, Reported, admit, format};
use ferrocup_text::{ColumnUnit, PrintedKind, SourceText, printed_form};
use ferrocup_workspace::{FERROCUP_TOML, FilePath, GITIGNORE, Workspace};
use gen_lsp_types::{Diagnostic as ProtocolDiagnostic, MessageType, TextEdit};

use crate::documents::Text;
use crate::edits::to_protocol;
use crate::problems::problems;

/// A piece of work.
#[derive(Debug)]
pub(crate) enum Task {
    /// Formats the text of a document, or a part of it.
    Format {
        /// The path of the document, whose settings are looked for on the disk. Nothing needs to be
        /// there, and its text is not read.
        path: FilePath,
        text: Arc<Text>,
        part: Part,
        /// What the positions of the edits count.
        unit: ColumnUnit,
    },
    /// Looks for the problems of a document that is a `ferrocup.toml`.
    FindProblems {
        text: Arc<Text>,
        /// What the positions of the problems count.
        unit: ColumnUnit,
    },
}

/// What a piece of work gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// What came of a text that was to be formatted.
    Formatted {
        /// The edits that format it. There is none when it stays as it is, whatever the reason.
        edits: Vec<TextEdit>,
        /// What a person can read in the log about it, in order.
        log: Vec<LogEntry>,
    },
    /// The problems of a `ferrocup.toml`. There may be none.
    Problems(Vec<ProtocolDiagnostic>),
    /// Ferrocup itself failed on the text, and this is what happened.
    Failed(String),
}

/// Something for the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LogEntry {
    pub(crate) kind: MessageType,
    pub(crate) text: String,
}

/// A mistake in Ferrocup that shows in a value. It says what happened.
#[derive(Debug)]
struct Impossible(String);

/// Does a piece of work. It runs on a thread with the stack that the parser and the formatter need.
pub(crate) fn run(task: Task) -> Outcome {
    match task {
        Task::Format {
            path,
            text,
            part,
            unit,
        } => {
            let mut log = Vec::new();
            match format_text(&path, &text, part, unit, &mut log) {
                Ok(edits) => Outcome::Formatted { edits, log },
                Err(Impossible(what)) => Outcome::Failed(what),
            }
        }
        Task::FindProblems { text, unit } => Outcome::Problems(problems(&text, unit)),
    }
}

fn format_text(
    path: &FilePath,
    text: &Text,
    part: Part,
    unit: ColumnUnit,
    log: &mut Vec<LogEntry>,
) -> Result<Vec<TextEdit>, Impossible> {
    let as_it_is = Ok(Vec::new());
    // It reads the settings now, and knows them for this one piece of work.
    let workspace = Workspace::new(None);
    let shown = workspace.shown(path);
    let facts = workspace.facts(path, Kind::File);
    for warning in workspace.take_warnings() {
        let mut entry = entry(warning.subject(), &[warning.to_diagnostic()], 0)?;
        entry.kind = MessageType::Warning;
        log.push(entry);
    }
    let facts = match facts {
        Ok(facts) => facts,
        Err(error) => {
            log.push(entry(error.subject(), &[error.to_diagnostic()], 0)?);
            return as_it_is;
        }
    };
    let settings = match admit(&facts) {
        Admission::Skip(_) => {
            let why = what_leaves_it_out(&workspace, path, &facts)?;
            log.push(LogEntry {
                kind: MessageType::Info,
                text: printed(&format!("{shown}: this file is left out: {why}")),
            });
            return as_it_is;
        }
        Admission::Report(reported) => {
            log.push(report(&reported, &shown, None)?);
            return as_it_is;
        }
        Admission::Read(settings) => settings,
    };
    let source = SourceText::from_string(text.as_str().to_owned()).map(Arc::new);
    match format(source.as_ref(), settings, part) {
        // Only a path is left out, and that was asked above.
        FileResult::Skipped(_) => as_it_is,
        FileResult::Reported(reported) => {
            log.push(report(&reported, &shown, source.as_deref().ok())?);
            as_it_is
        }
        FileResult::Formatted { edits } => to_protocol(text, &edits, unit)
            .ok_or_else(|| Impossible("an edit does not fit the text".to_owned())),
        FileResult::Failed(failure) => Err(Impossible(failure.to_string())),
    }
}

/// What leaves a path out, by the name of the file that says so.
fn what_leaves_it_out(
    workspace: &Workspace,
    path: &FilePath,
    facts: &PathFacts<'_>,
) -> Result<String, Impossible> {
    // The facts name the folder of a file, in the form that patterns are matched against.
    let shown = |folder: &TextPath, name| {
        let folder = path.at_or_above(folder).ok_or_else(unexplained)?;
        Ok(workspace.shown(&folder.join(name)))
    };
    if let Some(hit) = &facts.left_out.by_gitignore {
        let file = shown(&hit.folder, GITIGNORE)?;
        return Ok(format!(
            "line {} of `{file}` ignores it: `{}`",
            hit.line, hit.pattern
        ));
    }
    let hit = facts
        .left_out
        .by_configuration
        .as_ref()
        .ok_or_else(unexplained)?;
    let settings = facts
        .settings_from
        .map(|folder| shown(folder, FERROCUP_TOML))
        .transpose()?;
    Ok(match (hit, settings) {
        (ConfigurationHit::Exclude(entry), Some(file)) => {
            format!("`exclude` in `{file}` matches it: `{}`", entry.text())
        }
        (ConfigurationHit::Include, Some(file)) if facts.settings.is_err() => {
            format!("no entry of the default `include` matches it, and `{file}` gives no settings")
        }
        (ConfigurationHit::Include, Some(file)) => {
            format!("no entry of `include` matches it, with the settings of `{file}`")
        }
        (ConfigurationHit::Include, None) => {
            "no entry of the default `include` matches it".to_owned()
        }
        (ConfigurationHit::Exclude(_), None) => return Err(unexplained()),
    })
}

/// The facts of a path say that it is left out, and do not name what does it.
fn unexplained() -> Impossible {
    Impossible("nothing says what leaves a file out".to_owned())
}

/// The entry for a file that is left as it is, in the words of the command line.
fn report(
    reported: &Reported,
    path: &str,
    text: Option<&SourceText>,
) -> Result<LogEntry, Impossible> {
    entry(
        reported.subject(path, text),
        reported.diagnostics(),
        reported.left_out(),
    )
}

/// The entry for some diagnostics, of which at least one is an error, and for `left_out` more syntax
/// errors that are not among them.
fn entry(
    subject: Subject<'_>,
    diagnostics: &[Diagnostic],
    left_out: u32,
) -> Result<LogEntry, Impossible> {
    let shown =
        to_text(subject, diagnostics, left_out).map_err(|error| Impossible(error.to_string()))?;
    Ok(LogEntry {
        kind: MessageType::Error,
        text: shown.text.trim_end().to_owned(),
    })
}

/// `text` as `ferr` prints it: a path or a pattern may hold a character that hides what is around it.
pub(crate) fn printed(text: &str) -> String {
    printed_form(text, PrintedKind::OtherText)
        .map(|character| character.text)
        .collect()
}
