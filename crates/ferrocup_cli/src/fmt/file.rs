//! The work for one file, which runs beside that for others. It prints nothing.

use std::sync::Arc;

use ferrocup_config::ReadFailure;
use ferrocup_engine::{Admission, FileResult, Reported, admit};
use ferrocup_text::{SourceText, apply_edits};
use ferrocup_workspace::{
    FilePath, Found, ReadError, WalkError, WalkErrorKind, Workspace, WriteError, Written,
};

use super::Mode;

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
    found: Result<Found<'_>, WalkError>,
) -> Done {
    match found {
        Err(WalkError { path, kind }) => Done {
            path,
            end: End::NotFound(kind),
        },
        Ok(found) => Done {
            end: end(workspace, mode, &found),
            path: found.path,
        },
    }
}

fn end(workspace: &Workspace, mode: Mode, found: &Found<'_>) -> End {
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
    let edits = match ferrocup_engine::format(text.as_ref(), settings) {
        FileResult::Skipped(_) => return End::Skipped,
        FileResult::Reported(reported) => return End::Reported(reported, text.ok()),
        FileResult::Failed(failure) => return End::Failed(failure.to_string()),
        FileResult::Formatted { edits } => edits,
    };
    let Ok(before) = text else {
        return End::Failed("a text that was refused has edits".to_owned());
    };
    if edits.is_empty() {
        return End::Formatted;
    }
    let after = match apply_edits(before.as_str(), &edits) {
        Ok(after) => after,
        Err(error) => return End::Failed(error.to_string()),
    };
    let written = match mode {
        Mode::Write => workspace.write(&found.path, &before, &after),
        // The formatter gives no edit that changes nothing.
        Mode::Check => Ok(Written::Changed),
    };
    after_write(written, before.as_str(), &after)
}

/// What became of a file that `after` was to be written into in the place of `before`. A check
/// passes on that it would have been.
fn after_write(written: Result<Written, WriteError>, before: &str, after: &str) -> End {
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
