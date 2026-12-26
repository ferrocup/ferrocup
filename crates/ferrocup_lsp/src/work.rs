//! What a worker does: a piece of work that reads the disk or parses, from the values it is handed.

use std::sync::Arc;

use ferrocup_config::Kind;
use ferrocup_engine::{Admission, FileResult, Part, admit, format};
use ferrocup_text::{ColumnUnit, SourceText};
use ferrocup_workspace::{FilePath, Workspace};
use gen_lsp_types::TextEdit;

use crate::documents::Text;
use crate::edits::to_protocol;

/// A piece of work.
#[derive(Debug)]
pub(crate) enum Task {
    /// Formats the text of a document.
    Format {
        /// The path of the document, whose settings are looked for on the disk. Nothing needs to be
        /// there, and its text is not read.
        path: FilePath,
        text: Arc<Text>,
        /// What the positions of the edits count.
        unit: ColumnUnit,
    },
}

/// What a piece of work gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The edits that format the text. There is none when it stays as it is, whatever the reason.
    Edits(Vec<TextEdit>),
    /// Ferrocup itself failed on the text.
    Failed,
}

/// Does a piece of work. It runs on a thread with the stack that the parser and the formatter need.
pub(crate) fn run(task: Task) -> Outcome {
    match task {
        Task::Format { path, text, unit } => format_text(&path, &text, unit),
    }
}

fn format_text(path: &FilePath, text: &Text, unit: ColumnUnit) -> Outcome {
    let as_it_is = || Outcome::Edits(Vec::new());
    // It reads the settings now, and knows them for this one piece of work.
    let workspace = Workspace::new(None);
    let Ok(facts) = workspace.facts(path, Kind::File) else {
        return as_it_is();
    };
    let settings = match admit(&facts) {
        Admission::Skip(_) | Admission::Report(_) => return as_it_is(),
        Admission::Read(settings) => settings,
    };
    let source = SourceText::from_string(text.as_str().to_owned()).map(Arc::new);
    match format(source.as_ref(), settings, Part::WholeFile) {
        FileResult::Skipped(_) | FileResult::Reported(_) => as_it_is(),
        FileResult::Formatted { edits } => {
            to_protocol(text, &edits, unit).map_or(Outcome::Failed, Outcome::Edits)
        }
        FileResult::Failed(_) => Outcome::Failed,
    }
}
