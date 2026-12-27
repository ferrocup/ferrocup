//! What becomes of a file's text.

use std::fmt;
use std::sync::Arc;

use ferrocup_config::Settings;
use ferrocup_java_format::{FormatError, format_ranges};
use ferrocup_java_parser::{Parsed, ParserBug, parse};
use ferrocup_text::{SourceText, TextEdit, TextError, TextRange};

use crate::admit::Skipped;
use crate::reported::Reported;

/// What is done with a file. The caller does it: it writes the edits, shows them or counts them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileResult {
    /// The path is left out, as [`admit`](crate::admit()) said. Nothing is said about it.
    Skipped(Skipped),
    /// The text was formatted.
    Formatted {
        /// What makes the text into the formatted one, in order. There is none when the part was
        /// formatted already.
        edits: Vec<TextEdit>,
    },
    /// The file is left as it is, and these diagnostics say why.
    Reported(Reported),
    /// Ferrocup itself failed on this text, which says nothing about the file. It is left as it is.
    Failed(Failure),
}

/// A mistake in Ferrocup that one of its parts found. A caller reports it as a bug, and never as a
/// problem of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The parser described a wrong tree.
    Parser(ParserBug),
    /// The formatter found a mistake in its own work, or in the tree that it was given.
    Formatter(FormatError),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parser(bug) => bug.fmt(f),
            // The parser gave no error for a tree that has one.
            Self::Formatter(FormatError::SyntaxError) => f.write_str(
                "the tree of a file shows a syntax error that the parser did not report",
            ),
            Self::Formatter(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Failure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parser(bug) => Some(bug),
            Self::Formatter(error) => Some(error),
        }
    }
}

/// What of a text is formatted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// All of it.
    WholeFile,
    /// Each statement, member or other unit that a range of it touches, as
    /// [`format_ranges`] says.
    Range(TextRange),
}

/// Formats the text of a file that [`admit`](crate::admit()) said is read, with the settings that it
/// gave. `text` is the refusal when the file's bytes were refused as text. The result is never
/// [`FileResult::Skipped`]. A syntax error is one wherever it is, also when a part is formatted.
///
/// For a whole file, the edits are empty only when the text is what the formatter writes, byte for
/// byte. A text with other line endings than the settings name is not.
///
/// Call it on a thread that was started with `STACK_SIZE` bytes of stack, the constant of
/// `ferrocup_java_syntax`. On a smaller one, deeply nested code may overflow the stack, which ends the
/// process.
pub fn format(
    text: Result<&Arc<SourceText>, &TextError>,
    settings: &Settings,
    part: Part,
) -> FileResult {
    let text = match text {
        Ok(text) => text,
        Err(error) => return FileResult::Reported(Reported::refused(error)),
    };
    after_parser(
        parse(text, *settings.java_version().value()),
        settings,
        part,
    )
}

/// The result for a text that the parser made this of.
fn after_parser(parsed: Result<Parsed, ParserBug>, settings: &Settings, part: Part) -> FileResult {
    let parsed = match parsed {
        Ok(parsed) => parsed,
        Err(bug) => return FileResult::Failed(Failure::Parser(bug)),
    };
    // The list decides, and not the marks of the tree: a construct that is newer than the Java version
    // leaves none, and the formatter would lay it out.
    if !parsed.errors.is_empty() {
        return FileResult::Reported(Reported::syntax_errors(parsed.errors));
    }
    let (tree, settings) = (&parsed.tree, settings.formatter());
    after_formatter(match part {
        Part::WholeFile => ferrocup_java_format::format(tree, settings),
        Part::Range(range) => format_ranges(tree, settings, &[range]),
    })
}

/// The result for a text without a syntax error that the formatter made this of.
fn after_formatter(formatted: Result<Vec<TextEdit>, FormatError>) -> FileResult {
    match formatted {
        Ok(edits) => FileResult::Formatted { edits },
        Err(FormatError::TooLarge) => FileResult::Reported(Reported::too_large()),
        Err(error @ (FormatError::SyntaxError | FormatError::Internal(_))) => {
            FileResult::Failed(Failure::Formatter(error))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use ferrocup_config::{FERROCUP_VERSION, read};
    use ferrocup_java_format::InternalError;
    use ferrocup_java_syntax::BuildError;

    use super::*;
    use crate::Reason;

    // No text gives any of these errors: a result that is too large needs a file of gigabytes, and each
    // other one is a mistake in Ferrocup.

    #[test]
    fn a_result_that_is_too_large_is_about_the_file() {
        let FileResult::Reported(reported) = after_formatter(Err(FormatError::TooLarge)) else {
            panic!("the file is reported");
        };
        assert_eq!(reported.reason(), Reason::TooLarge);
        assert_eq!(
            reported.diagnostics()[0].message(),
            "once formatted, this file would have more than 4294967295 bytes, which is the most that Ferrocup reads"
        );
    }

    #[test]
    fn a_mistake_of_the_parser_or_the_formatter_is_a_failure() {
        let toml = format!("java-version = 17\nferrocup-version = \"{FERROCUP_VERSION}\"\n");
        let file = read(&SourceText::from_string(toml).unwrap());
        let settings = file.settings().unwrap();
        let bug = ParserBug(BuildError::NoTokenLeft);
        for (result, failure, words) in [
            (
                after_parser(Err(bug), settings, Part::WholeFile),
                Failure::Parser(bug),
                "the parser described a wrong tree: a token was taken after the end of the file",
            ),
            (
                after_formatter(Err(InternalError::TokenMissing { token: 7 }.into())),
                Failure::Formatter(InternalError::TokenMissing { token: 7 }.into()),
                "the formatter made a mistake: token 7 is missing",
            ),
            (
                after_formatter(Err(FormatError::SyntaxError)),
                Failure::Formatter(FormatError::SyntaxError),
                "the tree of a file shows a syntax error that the parser did not report",
            ),
        ] {
            assert_eq!(result, FileResult::Failed(failure));
            assert_eq!(failure.to_string(), words);
            assert!(failure.source().is_some());
        }
    }
}
