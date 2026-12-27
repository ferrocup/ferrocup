//! The work for one file, which runs beside that for others. It prints nothing.

use std::sync::Arc;

use ferrocup_config::{ReadFailure, Settings};
use ferrocup_engine::{Admission, FileResult, Part, Reported, admit};
use ferrocup_text::{SourceText, TextError, apply_edits};
use ferrocup_workspace::{
    FilePath, Found, ReadError, WalkError, WalkErrorKind, Workspace, WriteError, Written,
};

use super::Mode;
use super::lines::{Lines, PastTheEnd};

/// What became of one path that a walk gave.
pub(super) struct Done {
    pub(super) path: FilePath,
    pub(super) end: End,
}

pub(super) enum End {
    /// The walk gave no file there.
    NotFound(WalkErrorKind),
    /// The file could not be read.
    NotRead(ReadFailure),
    /// The path is left out.
    Skipped,
    /// The file was left as it is, for a reason that the report has. The text is there when the
    /// report is about the file's text.
    Reported(Reported, Option<Arc<SourceText>>),
    /// The file holds the formatted text already.
    Formatted,
    /// The file has none of the lines that were asked for, and was left as it is.
    PastTheEnd(PastTheEnd),
    /// The file was written, or a check found that it would be.
    Changed {
        /// Whether nothing but its line endings changed.
        only_line_endings: bool,
    },
    /// The file could not be written.
    NotWritten(WriteError),
    /// Ferrocup itself failed on the file, which was left as it is.
    Failed(String),
}

/// Formats or checks one file, or says why there is none.
pub(super) fn format(
    workspace: &Workspace,
    mode: Mode,
    lines: Option<&Lines>,
    found: Result<Found<'_>, WalkError>,
) -> Done {
    match found {
        Err(WalkError { path, kind }) => Done {
            path,
            end: End::NotFound(kind),
        },
        Ok(found) => Done {
            end: end(workspace, mode, lines, &found),
            path: found.path,
        },
    }
}

fn end(workspace: &Workspace, mode: Mode, lines: Option<&Lines>, found: &Found<'_>) -> End {
    let settings = match admit(&found.facts) {
        Admission::Skip(_) => return End::Skipped,
        Admission::Report(reported) => return End::Reported(reported, None),
        Admission::Read(settings) => settings,
    };
    let text = match workspace.read(&found.path) {
        Ok(text) => Ok(Arc::new(text)),
        Err(ReadError::Refused(error)) => Err(error),
        Err(ReadError::Failed(failure)) => return End::NotRead(failure),
    };
    let (before, after) = match new_text(text, settings, lines) {
        Ok((before, New::Text(after))) => (before, after),
        Ok((_, New::Same)) => return End::Formatted,
        Ok((_, New::PastTheEnd(lines))) => return End::PastTheEnd(lines),
        Err(end) => return end,
    };
    let written = match mode {
        Mode::Write => workspace.write(&found.path, &before, &after),
        // The formatter gives no edit that changes nothing.
        Mode::Check => Ok(Written::Changed),
    };
    after_write(written, before.as_str(), &after)
}

/// What a text is once it is formatted, or the lines of it that were asked for.
pub(super) enum New {
    Text(String),
    /// It is formatted already.
    Same,
    /// It has none of the lines, so it stays as it is.
    PastTheEnd(PastTheEnd),
}

/// A text, and what it is once formatted. The error is what becomes of a file that can't be formatted.
pub(super) fn new_text(
    text: Result<Arc<SourceText>, TextError>,
    settings: &Settings,
    lines: Option<&Lines>,
) -> Result<(Arc<SourceText>, New), End> {
    // A text that was refused has no lines, and is reported by the engine.
    let part = match (&text, lines) {
        (Ok(text), Some(lines)) => lines.part_of(text),
        _ => Ok(Part::WholeFile),
    };
    let formatted = part
        .as_ref()
        .map_or_else(|_| PastTheEnd::part(), |part| *part);
    let edits = match ferrocup_engine::format(text.as_ref(), settings, formatted) {
        FileResult::Skipped(_) => return Err(End::Skipped),
        FileResult::Reported(reported) => return Err(End::Reported(reported, text.ok())),
        FileResult::Failed(failure) => return Err(End::Failed(failure.to_string())),
        FileResult::Formatted { edits } => edits,
    };
    let Ok(before) = text else {
        return Err(End::Failed("a text that was refused has edits".to_owned()));
    };
    if let Err(lines) = part {
        return Ok((before, New::PastTheEnd(lines)));
    }
    if edits.is_empty() {
        return Ok((before, New::Same));
    }
    match apply_edits(before.as_str(), &edits) {
        Ok(after) => Ok((before, New::Text(after))),
        Err(error) => Err(End::Failed(error.to_string())),
    }
}

/// What became of a file that `after` was to be written into in the place of `before`. A check
/// passes on that it would have been.
pub(super) fn after_write(written: Result<Written, WriteError>, before: &str, after: &str) -> End {
    match written {
        Ok(Written::Changed) => End::Changed {
            only_line_endings: differ_only_in_line_endings(before, after),
        },
        // Another path that leads to the same file had its text written first.
        Ok(Written::Unchanged) => End::Formatted,
        Err(error) => End::NotWritten(error),
    }
}

/// Whether two texts that differ have the same lines, each with a line ending wherever the other has
/// one.
fn differ_only_in_line_endings(before: &str, after: &str) -> bool {
    with_line_feeds(before).eq(with_line_feeds(after))
}

/// The bytes of a text, with a line feed in the place of each line ending.
fn with_line_feeds(text: &str) -> impl Iterator<Item = u8> {
    let mut bytes = text.bytes().peekable();
    std::iter::from_fn(move || {
        let byte = bytes.next()?;
        if byte != b'\r' {
            return Some(byte);
        }
        bytes.next_if_eq(&b'\n');
        Some(b'\n')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_held_its_new_text_already_is_not_counted_as_written() {
        let end = |written| after_write(written, "a\r\n", "a\n");
        assert!(matches!(end(Ok(Written::Unchanged)), End::Formatted));
        assert!(matches!(
            end(Ok(Written::Changed)),
            End::Changed {
                only_line_endings: true
            }
        ));
        assert!(matches!(
            end(Err(WriteError::ChangedSinceRead)),
            End::NotWritten(WriteError::ChangedSinceRead)
        ));
    }

    #[test]
    fn only_line_endings_differ_when_every_line_is_the_same() {
        for (before, after) in [
            ("a\r\nb\rc\n", "a\nb\nc\n"),
            ("a\n\rb", "a\r\n\r\nb"),
            ("\r", "\r\n"),
        ] {
            assert!(differ_only_in_line_endings(before, after), "{before:?}");
        }
        for (before, after) in [
            ("a", "a\n"),
            ("a\r\n", "a\n\n"),
            ("a \r\n", "a\n"),
            ("a\rb\r", "a\nc\n"),
        ] {
            assert!(!differ_only_in_line_endings(before, after), "{before:?}");
        }
    }
}
