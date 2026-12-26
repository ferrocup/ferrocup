//! The engine's edits as the protocol writes them.

use ferrocup_text::{ColumnUnit, Offset, TextRange, apply_edits};
use gen_lsp_types::{Range, TextEdit};

use crate::documents::Text;

/// The edits of `text` with their ranges as positions in `unit`, in order.
///
/// None starts or ends between the carriage return and the line feed of one line ending, in `text` or
/// in what the edits make of it. That place has no position, and an editor may write the line endings
/// of a new text in another way, which would go wrong for a half of one.
///
/// It is `None` when an edit does not fit the text, or overlaps another, which is a mistake in Ferrocup.
pub(crate) fn to_protocol(
    text: &Text,
    edits: &[ferrocup_text::TextEdit],
    unit: ColumnUnit,
) -> Option<Vec<TextEdit>> {
    let new_text = apply_edits(text.as_str(), edits).ok()?;
    let edits = with_whole_line_endings(text.as_str(), edits)?;
    // The text may be saved nowhere else, so nothing rests on the widening being right.
    if apply_edits(text.as_str(), &edits).ok()? != new_text {
        return None;
    }
    edits
        .iter()
        .map(|edit| {
            let start = text.position(edit.range().start(), unit).ok()?;
            let end = text.position(edit.range().end(), unit).ok()?;
            let range = Range::new(start, end);
            Some(TextEdit::new(range, edit.replacement().to_owned()))
        })
        .collect()
}

/// An edit while it is widened: the bytes from `start` to `end` become `new`.
struct Wide {
    start: usize,
    end: usize,
    new: String,
}

/// Edits that do the same as `edits`, which fit `text` and do not overlap. Each that would split a line
/// ending takes the character on the other side into its range and into its new text. Edits that touch
/// are joined.
fn with_whole_line_endings(
    text: &str,
    edits: &[ferrocup_text::TextEdit],
) -> Option<Vec<ferrocup_text::TextEdit>> {
    let mut edits: Vec<_> = edits.iter().collect();
    // At one place, what is inserted there comes first.
    edits.sort_by_key(|edit| edit.range());
    let edits = edits.into_iter().map(|edit| Wide {
        start: edit.range().start().to_usize(),
        end: edit.range().end().to_usize(),
        new: edit.replacement().to_owned(),
    });
    // They are joined before too, so that what is beside an edit is text that stays.
    let mut wide = join(edits);
    for edit in &mut wide {
        edit.widen(text.as_bytes());
    }
    join(wide)
        .into_iter()
        .map(|edit| {
            let start = Offset::from_usize(edit.start)?;
            let end = Offset::from_usize(edit.end)?;
            let range = TextRange::new(start, end)?;
            Some(ferrocup_text::TextEdit::new(range, edit.new))
        })
        .collect()
}

/// Makes one edit of those that touch.
fn join(edits: impl IntoIterator<Item = Wide>) -> Vec<Wide> {
    let mut joined: Vec<Wide> = Vec::new();
    for edit in edits {
        match joined.last_mut() {
            Some(last) if last.end == edit.start => {
                last.end = edit.end;
                last.new += &edit.new;
            }
            _ => joined.push(edit),
        }
    }
    joined
}

impl Wide {
    /// Takes in the character before the edit, and the one after it, where the edit is between the two
    /// characters of a line ending. No other edit touches this one.
    fn widen(&mut self, text: &[u8]) {
        let at = |index: Option<usize>| index.and_then(|index| text.get(index)).copied();
        let before = at(self.start.checked_sub(1));
        let after = at(Some(self.end));
        let first_new = self.new.bytes().next().or(after);
        if before == Some(b'\r') && [at(Some(self.start)), first_new].contains(&Some(b'\n')) {
            self.start -= 1;
            self.new.insert(0, '\r');
        }
        let last_new = self.new.bytes().last().or(before);
        let last_old = at(self.end.checked_sub(1));
        if after == Some(b'\n') && [last_old, last_new].contains(&Some(b'\r')) {
            self.end += 1;
            self.new.push('\n');
        }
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

    /// The edits as a line each, with their new text escaped.
    #[track_caller]
    fn check(text: &str, edits: &[ferrocup_text::TextEdit], expected: &[&str]) {
        for (unit, _) in UNITS {
            let edits = converted(text, edits, unit).unwrap();
            let edits: Vec<_> = edits
                .iter()
                .map(|TextEdit { range, new_text }| {
                    let (start, end) = (range.start, range.end);
                    format!(
                        "{}:{}-{}:{} {new_text:?}",
                        start.line, start.character, end.line, end.character
                    )
                })
                .collect();
            assert_eq!(edits, expected);
        }
    }

    #[test]
    fn an_edit_that_would_split_a_line_ending_takes_the_whole_of_it() {
        // One is made of a line feed, and one is made into it.
        check("a\nb", &[edit(1, 1, "\r")], &[r#"0:1-1:0 "\r\n""#]);
        check("a\r\nb", &[edit(1, 2, "")], &[r#"0:1-1:0 "\n""#]);
        check("a\r\nb", &[edit(2, 3, "")], &[r#"0:1-1:0 "\r""#]);
        check("a\rb", &[edit(2, 2, "\n")], &[r#"0:1-1:0 "\r\n""#]);
        // The line ending is taken apart.
        check("a\r\nb", &[edit(2, 2, "x")], &[r#"0:1-1:0 "\rx\n""#]);
        // What is taken out was between the two, so they are a line ending now.
        check("\rx\n", &[edit(1, 2, "")], &[r#"0:0-2:0 "\r\n""#]);
    }

    #[test]
    fn edits_that_only_meet_a_whole_line_ending_stay_as_they_are() {
        check(
            "a\r\nb",
            &[edit(0, 1, ""), edit(3, 4, "")],
            &[r#"0:0-0:1 """#, r#"1:0-1:1 """#],
        );
    }

    #[test]
    fn edits_that_touch_once_they_are_widened_are_joined() {
        check(
            "\r\n\r\n",
            &[edit(0, 1, ""), edit(2, 3, "")],
            &[r#"0:0-2:0 "\n\n""#],
        );
        check(
            "a\n\nb",
            &[edit(1, 1, "\r"), edit(2, 2, "\r")],
            &[r#"0:1-2:0 "\r\n\r\n""#],
        );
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

    /// Whether an edit starts or ends between a carriage return and a line feed in the text that the
    /// edits give.
    fn splits_a_line_ending(text: &str, edits: &[TextEdit], unit: Unit) -> bool {
        // The ends of each edit are marked with a character that the texts here do not have.
        let marked: Vec<_> = edits
            .iter()
            .map(|edit| TextEdit::new(edit.range, format!("|{}|", edit.new_text)))
            .collect();
        let after = made(text, &marked, unit).unwrap();
        after.contains("\r|\n") || after.contains("\r||\n")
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

        /// An editor that makes the edits has the text that Ferrocup worked out, and has whole line
        /// endings on both sides of each edit, before and after.
        #[test]
        fn an_editor_gets_the_text_of_the_edits((text, edits) in text_and_edits()) {
            let after = apply_edits(&text, &edits).unwrap();
            for (unit, model_unit) in UNITS {
                let edits = converted(&text, &edits, unit).unwrap();
                prop_assert_eq!(made(&text, &edits, model_unit), Some(after.clone()));
                prop_assert!(!splits_a_line_ending(&text, &edits, model_unit));
            }
        }
    }
}
