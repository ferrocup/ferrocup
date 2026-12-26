//! The problems of a `ferrocup.toml` as the protocol's diagnostics.

use ferrocup_config::{NoSettings, Problem, read};
use ferrocup_diagnostics::{Diagnostic, NoteKind, Severity};
use ferrocup_text::{ColumnUnit, Offset, PositionError, SourceText, TextRange};
use gen_lsp_types::{Code, DiagnosticSeverity, Position, Range};

use crate::documents::Text;
use crate::work::printed;

/// What is wrong with `text` as a `ferrocup.toml`. The disk is not asked, and nothing here gives
/// settings to another file.
pub(crate) fn problems(text: &Text, unit: ColumnUnit) -> Vec<gen_lsp_types::Diagnostic> {
    let diagnostics = match SourceText::from_string(text.as_str().to_owned()) {
        Ok(source) => {
            let file = read(&source);
            file.problems().iter().map(Problem::to_diagnostic).collect()
        }
        // The path is not used in the words.
        Err(error) => NoSettings::Refused {
            path: String::new(),
            error,
        }
        .to_diagnostics(),
    };
    diagnostics
        .iter()
        .map(|diagnostic| to_protocol(text, diagnostic, unit))
        .collect()
}

fn to_protocol(
    text: &Text,
    diagnostic: &Diagnostic,
    unit: ColumnUnit,
) -> gen_lsp_types::Diagnostic {
    // One with no place in the text is put at its start.
    let range = diagnostic
        .range()
        .and_then(|range| to_range(text, range, unit))
        .unwrap_or_default();
    let mut message = printed(diagnostic.message());
    for note in diagnostic.notes() {
        message += match note.kind() {
            NoteKind::Help => "\nhelp: ",
            NoteKind::Note => "\nnote: ",
        };
        message += &printed(note.text());
    }
    gen_lsp_types::Diagnostic {
        range,
        severity: Some(match diagnostic.severity() {
            Severity::Error => DiagnosticSeverity::Error,
            Severity::Warning => DiagnosticSeverity::Warning,
        }),
        code: diagnostic.code().map(|code| Code::String(code.to_owned())),
        code_description: None,
        source: Some("ferrocup".to_owned()),
        message: message.into(),
        tags: None,
        related_information: None,
        data: None,
    }
}

fn to_range(text: &Text, range: TextRange, unit: ColumnUnit) -> Option<Range> {
    let position = |at: Offset| -> Option<Position> {
        let mut position = text.position(at, unit);
        if let Err(PositionError::InsideALineEnding { .. }) = position {
            // The place before the whole line ending is the nearest that has a position.
            let before = Offset::from_usize(at.to_usize().checked_sub(1)?)?;
            position = text.position(before, unit);
        }
        position.ok()
    };
    Some(Range::new(position(range.start())?, position(range.end())?))
}

#[cfg(test)]
mod tests {
    use ferrocup_diagnostics::Diagnostic;
    use ferrocup_text::{ColumnUnit, Offset, TextRange};
    use gen_lsp_types::{Position, Range};

    use super::to_protocol;
    use crate::documents::Text;

    #[test]
    fn a_place_that_the_protocol_cannot_name_is_the_nearest_before_it() {
        let text = Text::new("é\r\n".to_owned()).unwrap();
        let at = |index| Offset::from_usize(index).unwrap();
        let range = |start, end| {
            let range = TextRange::new(at(start), at(end)).unwrap();
            let diagnostic = Diagnostic::error("x").at(range);
            to_protocol(&text, &diagnostic, ColumnUnit::Utf8).range
        };
        let position = Position::new;
        assert_eq!(range(0, 3), Range::new(position(0, 0), position(0, 2)));
        assert_eq!(range(3, 4), Range::new(position(0, 2), position(1, 0)));
        // One that does not fit the text is put at its start.
        assert_eq!(range(1, 4), Range::default());
    }
}
