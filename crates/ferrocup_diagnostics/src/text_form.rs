//! The text form of diagnostics: what the command line prints for them.

use std::fmt;
use std::ops::Range;

use ferrocup_text::{ColumnUnit, PositionError, PrintedKind, SourceText, TextRange, printed_form};

use crate::cut::{LEFT_OUT, LEFT_OUT_CELLS, Line};
use crate::{Diagnostic, Note, NoteKind, Severity};

/// What a group of diagnostics is about.
#[derive(Clone, Copy, Debug)]
pub enum Subject<'a> {
    /// No file, such as a mistake in the arguments of a command.
    Nothing,
    /// A file whose text is not at hand, such as one that could not be read as text.
    File {
        /// The path, as a person is to see it. A character that can't be shown as it is may still
        /// be in it.
        path: &'a str,
    },
    /// A file and its text.
    Text {
        /// The path, as in [`Subject::File`].
        path: &'a str,
        /// The text that the ranges of the diagnostics are in.
        text: &'a SourceText,
    },
}

/// The text form of some diagnostics, and where its colored parts are.
///
/// The text holds no color. Whoever writes it to a terminal can add the color around the parts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// The plain text. Each line ends with a line feed. It is empty when there is nothing to show.
    pub text: String,
    /// The bytes of `text` that each colored part takes. They are in order, and none overlap.
    pub parts: Vec<(Range<usize>, Part)>,
}

/// A part of the text form that is colored on a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// The word for the severity.
    Severity(Severity),
    /// The marks under a line of source, of a diagnostic of this severity.
    Marks(Severity),
}

/// Why diagnostics can't be shown: one was paired with a text it is not about. That is a mistake in
/// Ferrocup, and never in the file.
///
/// Its `Display` form is for a log or a failed test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowError {
    /// A diagnostic has a range, and its subject has no text.
    NoText {
        /// The range of the diagnostic.
        range: TextRange,
    },
    /// The range of a diagnostic does not start or end at a place in the subject's text.
    NotAPlace {
        /// The range of the diagnostic.
        range: TextRange,
        /// Why its start or its end is not a place.
        error: PositionError,
    },
}

impl fmt::Display for ShowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoText { range } => {
                write!(
                    f,
                    "a diagnostic is about {range}, and its subject has no text"
                )
            }
            Self::NotAPlace { range, error } => {
                write!(f, "a diagnostic is about {range}, but {error}")
            }
        }
    }
}

impl std::error::Error for ShowError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NoText { .. } => None,
            Self::NotAPlace { error, .. } => Some(error),
        }
    }
}

/// The text form of the diagnostics of one subject, in the order that [`sort`](crate::sort) gives,
/// whatever order they are in.
///
/// `left_out` is how many more syntax errors the file has than `diagnostics` holds. When it is not
/// 0, a last header says so, as in `src/Main.java: error: 50 more syntax errors are not shown`. The
/// caller chooses which errors are left out.
///
/// # Errors
///
/// Gives no text when a diagnostic has a range and the subject has no text, or when the range does
/// not start and end at a place in the subject's text.
pub fn to_text(
    subject: Subject<'_>,
    diagnostics: &[Diagnostic],
    left_out: u32,
) -> Result<Shown, ShowError> {
    let mut sorted: Vec<&Diagnostic> = diagnostics.iter().collect();
    // Equal ones give the same text, so it does not matter that this may swap them.
    sorted.sort_unstable();
    let mut writer = Writer::default();
    for diagnostic in sorted {
        let excerpt = match diagnostic.range() {
            Some(range) => Some(Excerpt::new(subject, range)?),
            None => None,
        };
        writer.diagnostic(subject, diagnostic, excerpt.as_ref());
    }
    if left_out > 0 {
        let more = if left_out == 1 {
            "1 more syntax error is not shown".to_owned()
        } else {
            format!("{left_out} more syntax errors are not shown")
        };
        writer.diagnostic(subject, &Diagnostic::error(more), None);
    }
    Ok(writer.shown)
}

/// The line that a range starts on, and the marked part of it.
struct Excerpt<'a> {
    /// The number of the line, from 1.
    line: u64,
    /// The column of the start of the range, in UTF-16 code units from 1.
    column: u64,
    /// As much of the line as is shown. The marked part ends where the line does if the range goes
    /// on.
    shown: Line<'a>,
}

impl<'a> Excerpt<'a> {
    fn new(subject: Subject<'a>, range: TextRange) -> Result<Self, ShowError> {
        let Subject::Text { text, .. } = subject else {
            return Err(ShowError::NoText { range });
        };
        let not_a_place = |error| ShowError::NotAPlace { range, error };
        let at = text
            .line_column(range.start(), ColumnUnit::Utf16)
            .map_err(not_a_place)?;
        text.line_column(range.end(), ColumnUnit::Utf16)
            .map_err(not_a_place)?;
        let line = text.line_range(at.line).map_err(not_a_place)?.to_usize();
        let marked = range.start().to_usize()..range.end().to_usize().min(line.end);
        // Both ends of the range are places, so each part is there.
        let part = |range: Range<usize>| text.as_str().get(range).unwrap_or_default();
        Ok(Self {
            line: u64::from(at.line) + 1,
            column: u64::from(at.column) + 1,
            shown: Line::new(
                part(line.start..marked.start),
                part(marked.clone()),
                part(marked.end..line.end),
            ),
        })
    }
}

/// Builds the text, one line at a time.
#[derive(Default)]
struct Writer {
    shown: Shown,
}

impl Writer {
    fn diagnostic(
        &mut self,
        subject: Subject<'_>,
        diagnostic: &Diagnostic,
        excerpt: Option<&Excerpt<'_>>,
    ) {
        if !self.shown.text.is_empty() {
            self.end_line();
        }
        self.header(subject, diagnostic, excerpt);
        if let Some(excerpt) = excerpt {
            self.excerpt(excerpt, diagnostic.severity());
        }
        // Without an excerpt, the notes are indented as if the line number had one digit.
        let gutter = excerpt.map_or(1, |excerpt| excerpt.line.to_string().len());
        for note in diagnostic.notes() {
            self.note(note, gutter);
        }
    }

    /// `path:line:column: severity[rule-name]: message`, without the parts there are none of.
    fn header(
        &mut self,
        subject: Subject<'_>,
        diagnostic: &Diagnostic,
        excerpt: Option<&Excerpt<'_>>,
    ) {
        if let Subject::File { path } | Subject::Text { path, .. } = subject {
            self.printed(path, PrintedKind::OtherText);
            if let Some(Excerpt { line, column, .. }) = excerpt {
                self.push(&format!(":{line}:{column}"));
            }
            self.push(": ");
        }
        let severity = diagnostic.severity();
        let word = match severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        self.part(word, Part::Severity(severity));
        if let Some(rule) = diagnostic.code().filter(|_| diagnostic.is_finding()) {
            self.push("[");
            self.printed(rule, PrintedKind::OtherText);
            self.push("]");
        }
        self.push(": ");
        self.printed(diagnostic.message(), PrintedKind::OtherText);
        self.end_line();
    }

    /// The line of source between an empty gutter and the marks.
    fn excerpt(&mut self, excerpt: &Excerpt<'_>, severity: Severity) {
        let number = excerpt.line.to_string();
        let gutter = " ".repeat(number.len());
        self.push(&gutter);
        self.push(" |");
        self.end_line();

        self.push(&number);
        self.push(" | ");
        let line = excerpt.shown;
        let mut cells_before = 0;
        if line.cut_before {
            self.push(LEFT_OUT);
            cells_before += LEFT_OUT_CELLS;
        }
        cells_before += self.printed(line.before, PrintedKind::SourceLine);
        let cells_marked = self.printed(line.marked, PrintedKind::SourceLine);
        self.printed(line.after, PrintedKind::SourceLine);
        if line.cut_after {
            self.push(LEFT_OUT);
        }
        self.end_line();

        self.push(&gutter);
        self.push(" | ");
        self.push(&" ".repeat(cells_before));
        self.part(&"^".repeat(cells_marked.max(1)), Part::Marks(severity));
        self.end_line();
    }

    /// `= help: text`, with each further line of the note under the start of its text.
    fn note(&mut self, note: &Note, gutter: usize) {
        let kind = match note.kind() {
            NoteKind::Help => "help",
            NoteKind::Note => "note",
        };
        let first = format!("{} = {kind}: ", " ".repeat(gutter));
        let further = " ".repeat(first.len());
        self.push(&first);
        // A line of nothing but spaces is left out as an empty one is, because it would be printed
        // as one.
        let lines = note.text().split(['\n', '\r']);
        for (index, line) in lines
            .filter(|line| !line.trim_matches(' ').is_empty())
            .enumerate()
        {
            if index > 0 {
                self.end_line();
                self.push(&further);
            }
            self.printed(line, PrintedKind::OtherText);
        }
        self.end_line();
    }

    /// Adds the printed form of `text`, and gives the number of display cells it takes.
    fn printed(&mut self, text: &str, kind: PrintedKind) -> usize {
        printed_form(text, kind)
            .map(|character| {
                self.push(&character.text);
                character.cells
            })
            .sum()
    }

    /// Adds a part that is colored on a terminal.
    fn part(&mut self, text: &str, part: Part) {
        let start = self.shown.text.len();
        self.push(text);
        self.shown.parts.push((start..self.shown.text.len(), part));
    }

    fn push(&mut self, text: &str) {
        self.shown.text.push_str(text);
    }

    /// Ends a line, without the spaces at its end. The printed form of a text holds no tab.
    fn end_line(&mut self) {
        let end = self.shown.text.trim_end_matches(' ').len();
        self.shown.text.truncate(end);
        self.push("\n");
    }
}
