//! The engine's edits as the protocol writes them.

use ferrocup_text::{ColumnUnit, Offset, PositionError, apply_edits};
use gen_lsp_types::{Range, TextEdit};

use crate::documents::Text;

/// The edits of `text` with their ranges as positions in `unit`, in the order they are in.
///
/// Between the carriage return and the line feed of one line ending there is no position. When an edit
/// starts or ends there, one edit puts the whole new text in the place of the old one.
///
/// It is `None` when an edit does not fit the text, or overlaps another, which is a mistake in Ferrocup.
pub(crate) fn to_protocol(
    text: &Text,
    edits: &[ferrocup_text::TextEdit],
    unit: ColumnUnit,
) -> Option<Vec<TextEdit>> {
    let new_text = apply_edits(text.as_str(), edits).ok()?;
    let positions = edits
        .iter()
        .map(|edit| {
            let start = text.position(edit.range().start(), unit)?;
            let end = text.position(edit.range().end(), unit)?;
            Ok(TextEdit::new(
                Range::new(start, end),
                edit.replacement().to_owned(),
            ))
        })
        .collect();
    match positions {
        Ok(edits) => Some(edits),
        Err(PositionError::InsideALineEnding { .. }) => {
            let end = Offset::from_usize(text.as_str().len())?;
            let start = text.position(Offset::default(), unit).ok()?;
            let end = text.position(end, unit).ok()?;
            Some(vec![TextEdit::new(Range::new(start, end), new_text)])
        }
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use ferrocup_text::{ColumnUnit, Offset, TextRange, apply_edits};
    use gen_lsp_types::{Position, TextEdit};
    use proptest::prelude::*;

    use super::to_protocol;
    use crate::documents::Text;
    use crate::editor_model::{EditorModel, Unit};

    const UNITS: [(ColumnUnit, Unit); 2] = [
        (ColumnUnit::Utf8, Unit::Bytes),
        (ColumnUnit::Utf16, Unit::Utf16),
    ];

    fn edit(start: usize, end: usize, new: &str) -> ferrocup_text::TextEdit {
        let at = |index| Offset::from_usize(index).unwrap();
        ferrocup_text::TextEdit::new(TextRange::new(at(start), at(end)).unwrap(), new)
    }

    fn converted(
        text: &str,
        edits: &[ferrocup_text::TextEdit],
        unit: ColumnUnit,
    ) -> Option<Vec<TextEdit>> {
        to_protocol(&Text::new(text.to_owned()).unwrap(), edits, unit)
    }

    /// What an editor that holds `text` has once it made the edits, or `None` when it can't make them.
    fn made(text: &str, edits: &[TextEdit], unit: Unit) -> Option<String> {
        let at = |position: Position| (position.line, position.character);
        let edits: Vec<_> = edits
            .iter()
            .map(|edit| {
                (
                    at(edit.range.start),
                    at(edit.range.end),
                    edit.new_text.clone(),
                )
            })
            .collect();
        let mut model = EditorModel::new(text, unit);
        model.apply(&edits).then(|| model.text())
    }

    #[test]
    fn a_column_counts_in_the_unit_agreed() {
        let columns = |unit| {
            let edits = converted("x\né中😀y", &[edit(4, 11, "")], unit).unwrap();
            assert_eq!(edits[0].range.start.line, 1);
            [edits[0].range.start, edits[0].range.end].map(|at| at.character)
        };
        assert_eq!(columns(ColumnUnit::Utf8), [2, 9]);
        assert_eq!(columns(ColumnUnit::Utf16), [1, 4]);
    }

    #[test]
    fn an_edit_that_does_not_fit_the_text_is_refused() {
        for (unit, _) in UNITS {
            assert_eq!(converted("é", &[edit(1, 2, "")], unit), None);
            assert_eq!(converted("é", &[edit(0, 3, "")], unit), None);
            assert_eq!(
                converted("abc", &[edit(0, 2, ""), edit(1, 3, "")], unit),
                None
            );
            assert_eq!(converted("é", &[], unit), Some(vec![]));
        }
    }

    /// A text in which line endings and wide characters are common, and edits that fit it.
    fn text_and_edits() -> impl Strategy<Value = (String, Vec<ferrocup_text::TextEdit>)> {
        let characters = || prop::sample::select(vec!['\r', '\n', 'a', ' ', 'é', '中', '😀']);
        let text =
            |longest| prop::collection::vec(characters(), 0..longest).prop_map(String::from_iter);
        let ends = prop::collection::vec((any::<prop::sample::Index>(), text(4)), 0..8);
        (text(24), ends).prop_map(|(text, ends)| {
            let mut places: Vec<_> = text.char_indices().map(|(index, _)| index).collect();
            places.push(text.len());
            let (mut starts, news): (Vec<_>, Vec<_>) = ends
                .into_iter()
                .map(|(end, new)| (*end.get(&places), new))
                .unzip();
            starts.sort_unstable();
            let mut edits: Vec<ferrocup_text::TextEdit> = Vec::new();
            for (&[start, end], new) in starts.as_chunks::<2>().0.iter().zip(news) {
                let next = edit(start, end, &new);
                // Two insertions at one place would be refused.
                if edits.last().is_none_or(|last| last.range() != next.range()) {
                    edits.push(next);
                }
            }
            (text, edits)
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            failure_persistence: None,
            cases: 4096,
            ..ProptestConfig::default()
        })]

        /// An editor that makes the edits has the text that Ferrocup worked out.
        #[test]
        fn an_editor_gets_the_text_of_the_edits((text, edits) in text_and_edits()) {
            let after = apply_edits(&text, &edits).unwrap();
            for (unit, model_unit) in UNITS {
                let edits = converted(&text, &edits, unit).unwrap();
                prop_assert_eq!(made(&text, &edits, model_unit), Some(after.clone()));
            }
        }
    }
}
