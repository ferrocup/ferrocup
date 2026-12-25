//! Edits to a text.

use std::fmt;
use std::ops::Range;

use crate::{Offset, TextRange};

/// One change to a text: the text of one range is replaced. An empty range inserts, and an empty
/// replacement deletes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TextEdit {
    range: TextRange,
    replacement: String,
}

impl TextEdit {
    /// The edit that puts `replacement` in the place of the text in `range`.
    pub fn new(range: TextRange, replacement: impl Into<String>) -> Self {
        Self {
            range,
            replacement: replacement.into(),
        }
    }

    /// The edit that inserts `text` at `at`.
    pub fn insert(at: Offset, text: impl Into<String>) -> Self {
        Self::new(TextRange::empty(at), text)
    }

    /// The edit that deletes the text in `range`.
    pub fn delete(range: TextRange) -> Self {
        Self::new(range, String::new())
    }

    /// The range that is replaced, in the text as it is before the edit.
    pub const fn range(&self) -> TextRange {
        self.range
    }

    /// The text that goes in its place.
    pub fn replacement(&self) -> &str {
        &self.replacement
    }
}

/// Why a list of edits is refused. Each edit is named by its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// Two edits change the same bytes, one inserts inside the range that the other replaces, or
    /// both insert at the same place.
    Overlap {
        /// The range of the edit that starts first.
        first: TextRange,
        /// The range of the other one.
        second: TextRange,
    },
    /// An edit's range ends past the end of the text.
    PastTheEnd {
        /// The edit's range.
        range: TextRange,
        /// The number of bytes in the text.
        len: usize,
    },
    /// An edit's range starts or ends inside a character.
    InsideACharacter {
        /// The edit's range.
        range: TextRange,
    },
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overlap { first, second } => {
                write!(f, "the edits of bytes {first} and {second} overlap")
            }
            Self::PastTheEnd { range, len } => write!(
                f,
                "the edit of bytes {range} ends past the end of a text of length {len}"
            ),
            Self::InsideACharacter { range } => write!(
                f,
                "the edit of bytes {range} starts or ends inside a character"
            ),
        }
    }
}

impl std::error::Error for EditError {}

/// The text that `text` becomes when `edits` are applied to it, all at once.
///
/// Every range is one of `text` as it is before any edit. The edits may be in any order, and the
/// result does not depend on it. Two edits may meet, one ending where the other starts. Where an
/// insertion meets a replacement, it goes after one that ends there and before one that starts
/// there.
///
/// The result is a string like any other: it may have become too large to be a
/// [`SourceText`](crate::SourceText).
///
/// # Errors
///
/// Refuses the whole list when two edits overlap, and when a range ends past the end of the text or
/// has an end inside a character. Two insertions at one place overlap, because their order would
/// decide the result.
pub fn apply_edits(text: &str, edits: &[TextEdit]) -> Result<String, EditError> {
    let mut sorted: Vec<&TextEdit> = edits.iter().collect();
    // An insertion comes before a replacement that starts at the same place.
    sorted.sort_by_key(|edit| edit.range);
    for edit in &sorted {
        let range = edit.range;
        let Range { start, end } = range.to_usize();
        if end > text.len() {
            return Err(EditError::PastTheEnd {
                range,
                len: text.len(),
            });
        }
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return Err(EditError::InsideACharacter { range });
        }
    }
    // In this order, when any two edits overlap, so do two that are next to each other.
    for (first, second) in sorted.iter().zip(sorted.iter().skip(1)) {
        let (first, second) = (first.range, second.range);
        if second.start() < first.end() || (first.is_empty() && first == second) {
            return Err(EditError::Overlap { first, second });
        }
    }

    let added: usize = sorted.iter().map(|edit| edit.replacement.len()).sum();
    let mut result = String::with_capacity(text.len().saturating_add(added));
    let mut copied = 0;
    for edit in sorted {
        let Range { start, end } = edit.range.to_usize();
        // The checks above leave no range that this cannot copy up to.
        let kept = text
            .get(copied..start)
            .ok_or(EditError::InsideACharacter { range: edit.range })?;
        result.push_str(kept);
        result.push_str(&edit.replacement);
        copied = end;
    }
    result.push_str(text.get(copied..).unwrap_or_default());
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(start: u32, end: u32) -> TextRange {
        TextRange::new(Offset::new(start), Offset::new(end)).unwrap()
    }

    #[test]
    fn an_edit_gives_back_what_it_was_made_from() {
        let edit = TextEdit::new(range(1, 2), "x");
        assert_eq!((edit.range(), edit.replacement()), (range(1, 2), "x"));
    }

    #[test]
    fn no_edits_leave_the_text_alone() {
        assert_eq!(apply_edits("abc", &[]).unwrap(), "abc");
    }

    #[test]
    fn edits_apply_to_the_original_text_in_any_order() {
        let edits = [
            TextEdit::new(range(4, 5), "E"),
            TextEdit::insert(Offset::new(0), ">"),
            TextEdit::delete(range(1, 3)),
        ];
        assert_eq!(apply_edits("abcde", &edits).unwrap(), ">adE");
    }

    #[test]
    fn edits_that_meet_do_not_overlap() {
        let edits = [
            TextEdit::new(range(0, 2), "x"),
            TextEdit::new(range(2, 4), "y"),
        ];
        assert_eq!(apply_edits("abcd", &edits).unwrap(), "xy");
    }

    #[test]
    fn an_insertion_where_a_replacement_starts_goes_before_it() {
        let edits = [
            TextEdit::new(range(1, 2), "B"),
            TextEdit::insert(Offset::new(1), "+"),
        ];
        assert_eq!(apply_edits("abc", &edits).unwrap(), "a+Bc");
    }

    #[test]
    fn an_insertion_where_a_replacement_ends_goes_after_it() {
        let edits = [
            TextEdit::insert(Offset::new(2), "+"),
            TextEdit::new(range(1, 2), "B"),
        ];
        assert_eq!(apply_edits("abc", &edits).unwrap(), "aB+c");
    }

    #[test]
    fn edits_that_change_the_same_bytes_overlap() {
        let edits = [
            TextEdit::new(range(2, 4), "y"),
            TextEdit::new(range(0, 3), "x"),
        ];
        assert_eq!(
            apply_edits("abcd", &edits),
            Err(EditError::Overlap {
                first: range(0, 3),
                second: range(2, 4)
            })
        );
    }

    #[test]
    fn an_insertion_inside_a_replacement_overlaps_it() {
        let edits = [
            TextEdit::new(range(0, 3), "x"),
            TextEdit::insert(Offset::new(1), "y"),
        ];
        assert!(matches!(
            apply_edits("abcd", &edits),
            Err(EditError::Overlap { .. })
        ));
    }

    #[test]
    fn two_insertions_at_one_place_overlap() {
        let edits = [
            TextEdit::insert(Offset::new(1), "x"),
            TextEdit::insert(Offset::new(1), "y"),
        ];
        let error = apply_edits("ab", &edits).unwrap_err();
        assert_eq!(
            error,
            EditError::Overlap {
                first: range(1, 1),
                second: range(1, 1)
            }
        );
        assert_eq!(
            error.to_string(),
            "the edits of bytes 1..1 and 1..1 overlap"
        );
    }

    #[test]
    fn an_edit_past_the_end_is_refused() {
        let edits = [TextEdit::delete(range(1, 4))];
        assert_eq!(
            apply_edits("abc", &edits),
            Err(EditError::PastTheEnd {
                range: range(1, 4),
                len: 3
            })
        );
    }

    #[test]
    fn an_edit_inside_a_character_is_refused() {
        let edits = [TextEdit::insert(Offset::new(2), "x")];
        assert_eq!(
            apply_edits("aé", &edits),
            Err(EditError::InsideACharacter { range: range(2, 2) })
        );
    }

    #[test]
    fn an_insertion_goes_between_two_replacements_that_meet() {
        let edits = [
            TextEdit::new(range(1, 2), "B"),
            TextEdit::insert(Offset::new(1), "+"),
            TextEdit::new(range(0, 1), "A"),
        ];
        assert_eq!(apply_edits("abc", &edits).unwrap(), "A+Bc");
    }

    #[test]
    fn an_edit_may_end_inside_a_line_ending() {
        let edits = [TextEdit::delete(range(1, 2))];
        assert_eq!(apply_edits("a\r\nb", &edits).unwrap(), "a\nb");
    }

    #[test]
    fn an_edit_at_the_end_of_the_text_is_applied() {
        let edits = [TextEdit::insert(Offset::new(1), "\n")];
        assert_eq!(apply_edits("}", &edits).unwrap(), "}\n");
        let edits = [TextEdit::insert(Offset::new(0), "}")];
        assert_eq!(apply_edits("", &edits).unwrap(), "}");
    }
}
