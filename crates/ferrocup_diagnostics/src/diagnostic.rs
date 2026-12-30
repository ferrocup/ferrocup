//! The data of a diagnostic, and the one order that diagnostics are shown in.

use ferrocup_text::TextRange;

/// How serious a diagnostic is. An error sorts before a warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// It is shown as `error`.
    Error,
    /// It is shown as `warning`.
    Warning,
}

/// What a note is for. A help sorts before a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteKind {
    /// What the person can do.
    Help,
    /// More about what is wrong.
    Note,
}

/// A line that follows a diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Note {
    kind: NoteKind,
    text: String,
}

impl Note {
    /// What the note is for.
    pub fn kind(&self) -> NoteKind {
        self.kind
    }

    /// The text of the note, which may have more than one line.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The code of a problem. Of two with one name, the finding's sorts last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Code {
    name: &'static str,
    is_finding: bool,
}

/// One error or finding, about one text or about none.
///
/// A message starts in lower case, has no full stop at the end, and puts text from a file or from
/// the command line in backticks. It is in Ferrocup's own words on every platform, and never the
/// operating system's. What the person can do goes in a help note.
///
/// Diagnostics compare in the order that [`sort`] gives.
//
// The derived order compares the fields from the first to the last, so the order of the fields is
// the order that `docs/design/diagnostics.md` lists. A range compares by its start and then its
// end, and `None` is before everything else.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Diagnostic {
    is_last: bool,
    range: Option<TextRange>,
    severity: Severity,
    code: Option<Code>,
    message: String,
    notes: Vec<Note>,
}

impl Diagnostic {
    /// An error about its subject as a whole.
    pub fn error(message: impl Into<String>) -> Self {
        Self::new(Severity::Error, message.into())
    }

    /// A warning about its subject as a whole.
    pub fn warning(message: impl Into<String>) -> Self {
        Self::new(Severity::Warning, message.into())
    }

    fn new(severity: Severity, message: String) -> Self {
        Self {
            is_last: false,
            range: None,
            severity,
            code: None,
            message,
            notes: Vec::new(),
        }
    }

    /// The same diagnostic, about `range` of the text the problem was found in.
    #[must_use]
    pub fn at(mut self, range: TextRange) -> Self {
        self.range = Some(range);
        self
    }

    /// The same diagnostic, shown after every other one of its subject. It is for one that says how
    /// many more there are.
    #[must_use]
    pub fn shown_last(mut self) -> Self {
        self.is_last = true;
        self
    }

    /// The same diagnostic with one more note, which says what the person can do. A line ending in
    /// `text` starts a new line of the note.
    #[must_use]
    pub fn with_help(self, text: impl Into<String>) -> Self {
        self.with(NoteKind::Help, text.into())
    }

    /// The same diagnostic with one more note, which says more about what is wrong. A line ending
    /// in `text` starts a new line of the note.
    #[must_use]
    pub fn with_note(self, text: impl Into<String>) -> Self {
        self.with(NoteKind::Note, text.into())
    }

    fn with(mut self, kind: NoteKind, text: String) -> Self {
        self.notes.push(Note { kind, text });
        self
    }

    /// The same diagnostic with the code of a problem that is no finding of the linter: a short
    /// fixed name for the kind of problem. A diagnostic has one code, so the last one given counts.
    #[must_use]
    pub fn with_code(mut self, code: &'static str) -> Self {
        self.code = Some(Code {
            name: code,
            is_finding: false,
        });
        self
    }

    /// The same diagnostic as a finding of the linter, whose code is the name of the rule.
    #[must_use]
    pub fn as_finding(mut self, rule: &'static str) -> Self {
        self.code = Some(Code {
            name: rule,
            is_finding: true,
        });
        self
    }

    /// How serious the problem is.
    pub fn severity(&self) -> Severity {
        self.severity
    }

    /// What is wrong.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Where in the text the problem is, or `None` when it is about its subject as a whole.
    pub fn range(&self) -> Option<TextRange> {
        self.range
    }

    /// The notes, in the order they were added.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// The code, which for a finding is the name of the rule.
    pub fn code(&self) -> Option<&'static str> {
        self.code.map(|code| code.name)
    }

    /// Whether this is a finding of the linter.
    pub fn is_finding(&self) -> bool {
        self.code.is_some_and(|code| code.is_finding)
    }
}

/// Puts the diagnostics of one subject into the one order they are shown in.
///
/// One that is [shown last](Diagnostic::shown_last) comes after all others. Of the others, those with
/// no range come first, and then they go by where the range starts, by where it ends, by
/// severity with errors first, by the code with none first, by the message and by the notes. The
/// order depends on nothing but what each diagnostic says, and two that sort as equal are equal.
pub fn sort(diagnostics: &mut [Diagnostic]) {
    // Equal ones can't be told apart, so it does not matter that this may swap them.
    diagnostics.sort_unstable();
}

#[cfg(test)]
mod tests {
    use ferrocup_text::Offset;

    use super::*;

    fn range(start: u32, end: u32) -> TextRange {
        TextRange::new(Offset::new(start), Offset::new(end)).unwrap()
    }

    #[test]
    fn a_diagnostic_gives_back_what_it_was_built_from() {
        let plain = Diagnostic::error("a message");
        assert_eq!(plain.severity(), Severity::Error);
        assert_eq!(plain.message(), "a message");
        assert_eq!(plain.range(), None);
        assert_eq!(plain.notes(), []);
        assert_eq!(plain.code(), None);
        assert!(!plain.is_finding());

        let full = Diagnostic::warning("another")
            .at(range(2, 5))
            .with_note("more")
            .with_help("do this")
            .with_code("a-code");
        assert_eq!(full.severity(), Severity::Warning);
        assert_eq!(full.range(), Some(range(2, 5)));
        assert_eq!(full.code(), Some("a-code"));
        assert!(!full.is_finding());
        let notes: Vec<_> = full.notes().iter().map(|n| (n.kind(), n.text())).collect();
        assert_eq!(
            notes,
            [(NoteKind::Note, "more"), (NoteKind::Help, "do this")]
        );
    }

    #[test]
    fn the_last_code_given_counts() {
        let finding = Diagnostic::error("m").with_code("a").as_finding("a-rule");
        assert_eq!(finding.code(), Some("a-rule"));
        assert!(finding.is_finding());
        let problem = finding.with_code("a");
        assert_eq!(problem.code(), Some("a"));
        assert!(!problem.is_finding());
    }

    /// Each diagnostic differs from the one before it in one thing, and what comes after that thing
    /// in the order would put the two the other way around.
    #[test]
    fn the_order_is_the_design_documents() {
        let expected = [
            Diagnostic::warning("z").as_finding("z"),
            Diagnostic::warning("z").at(range(1, 9)).with_code("z"),
            Diagnostic::warning("z").at(range(2, 3)).with_code("z"),
            Diagnostic::error("z").at(range(2, 4)).with_code("z"),
            Diagnostic::warning("z").at(range(2, 4)),
            Diagnostic::warning("z").at(range(2, 4)).with_code("a"),
            Diagnostic::warning("y").at(range(2, 4)).as_finding("a"),
            Diagnostic::warning("b").at(range(2, 4)).with_code("b"),
            Diagnostic::warning("c").at(range(2, 4)).with_code("b"),
            Diagnostic::warning("c")
                .at(range(2, 4))
                .with_code("b")
                .with_help("b"),
            Diagnostic::warning("c")
                .at(range(2, 4))
                .with_code("b")
                .with_note("a"),
            Diagnostic::warning("c")
                .at(range(2, 4))
                .with_code("b")
                .with_note("a")
                .with_help("a"),
            Diagnostic::error("a").shown_last(),
        ];
        let mut sorted = expected.to_vec();
        sorted.reverse();
        sort(&mut sorted);
        assert_eq!(sorted, expected);
        // The order is strict: no two of them sort as equal.
        assert!(expected.is_sorted_by(|one, other| one < other));
    }
}
