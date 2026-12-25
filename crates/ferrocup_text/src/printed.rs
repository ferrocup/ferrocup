//! The printed form of a text: what a person is shown, and how many display cells it takes.
//!
//! `docs/design/diagnostics.md` decides what the form is.

use std::borrow::Cow;
use std::iter;

use unicode_width::UnicodeWidthChar;

/// What a tab is printed as in a line of source.
const TAB: &str = "    ";

/// What the text to print is, which decides how a tab is printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrintedKind {
    /// A line of source. A tab is printed as four spaces.
    SourceLine,
    /// Any other text, such as a path or a message. A tab is replaced like any other control
    /// character.
    OtherText,
}

/// One character of a text, as it is printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintedCharacter<'a> {
    /// The number of bytes the character takes in the text.
    pub source_len: usize,
    /// What is printed in its place: the character itself, four spaces, or its code point as in
    /// `<U+202E>`.
    pub text: Cow<'a, str>,
    /// The number of display cells that `text` takes. A character may take none, or more than one.
    pub cells: usize,
}

/// The printed form of `text`, one character of `text` at a time, in order.
///
/// A character that a terminal would obey, or that would hide from a reader or reorder the line, is
/// printed as its code point. The line endings are among them, so a caller that means a line feed
/// to start a new line splits the text first.
pub fn printed_form(text: &str, kind: PrintedKind) -> impl Iterator<Item = PrintedCharacter<'_>> {
    let mut rest = text;
    iter::from_fn(move || {
        let character = rest.chars().next()?;
        let source_len = character.len_utf8();
        let (source, after) = rest.split_at_checked(source_len)?;
        rest = after;
        let text = if character == '\t' && kind == PrintedKind::SourceLine {
            Cow::Borrowed(TAB)
        } else if is_replaced(character) {
            Cow::Owned(format!("<U+{:04X}>", u32::from(character)))
        } else {
            Cow::Borrowed(source)
        };
        let cells = match text {
            // Four spaces or a replacement, which are ASCII: one cell for each byte.
            _ if text != source => text.len(),
            // Only a control character has no width, and each of them is replaced. The test over
            // every character fails if that changes.
            _ => character.width().unwrap_or_default(),
        };
        Some(PrintedCharacter {
            source_len,
            text,
            cells,
        })
    })
}

/// Whether `character` is printed as its code point. In a line of source a tab is the exception.
const fn is_replaced(character: char) -> bool {
    matches!(
        character,
        // Every control character. A terminal obeys them.
        '\0'..='\u{1F}' | '\u{7F}'..='\u{9F}'
        // The line and paragraph separators. A terminal may start a new line at them.
        | '\u{2028}' | '\u{2029}'
        // The directional formatting characters of Unicode Standard Annex 9, section 2. They can
        // make code read as something it is not.
        | '\u{61C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        // The zero-width space and the zero-width no-break space. They show nothing.
        | '\u{200B}' | '\u{FEFF}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The printed text of `text`, and the cells of each of its characters.
    fn printed(text: &str, kind: PrintedKind) -> (String, Vec<usize>) {
        printed_form(text, kind)
            .map(|character| (character.text.into_owned(), character.cells))
            .unzip()
    }

    #[test]
    fn a_plain_line_is_printed_as_it_is() {
        let line = "int x = 1;";
        let (text, cells) = printed(line, PrintedKind::SourceLine);
        assert_eq!(text, line);
        assert_eq!(cells, [1; 10]);
        assert_eq!(
            printed("", PrintedKind::SourceLine),
            (String::new(), vec![])
        );
    }

    #[test]
    fn a_tab_is_four_spaces_in_a_line_of_source_only() {
        let line = printed("a\tb", PrintedKind::SourceLine);
        assert_eq!(line, ("a    b".to_owned(), vec![1, 4, 1]));
        let path = printed("a\tb", PrintedKind::OtherText);
        assert_eq!(path, ("a<U+0009>b".to_owned(), vec![1, 8, 1]));
    }

    #[test]
    fn a_wide_character_takes_two_cells_and_a_combining_mark_none() {
        let line = "\"日本\"e\u{301}";
        let (text, cells) = printed(line, PrintedKind::SourceLine);
        assert_eq!(text, line);
        assert_eq!(cells, [1, 2, 2, 1, 1, 0]);
    }

    #[test]
    fn each_character_gives_its_bytes_in_the_source() {
        let sizes: Vec<_> = printed_form("a\té\u{202E}😀", PrintedKind::SourceLine)
            .map(|character| character.source_len)
            .collect();
        assert_eq!(sizes, [1, 1, 2, 3, 4]);
    }

    #[test]
    fn exactly_the_characters_of_the_table_are_replaced() {
        // The table of docs/design/diagnostics.md, "Which characters are replaced", and the tab.
        let table: Vec<u32> = [
            0x0..=0x8,
            0x9..=0x9,
            0xA..=0x1F,
            0x7F..=0x9F,
            0x2028..=0x2029,
            0x61C..=0x61C,
            0x200E..=0x200F,
            0x202A..=0x202E,
            0x2066..=0x2069,
            0x200B..=0x200B,
            0xFEFF..=0xFEFF,
        ]
        .into_iter()
        .flatten()
        .collect();
        for character in '\0'..=char::MAX {
            let source = character.to_string();
            let code_point = u32::from(character);
            let expected = if table.contains(&code_point) {
                format!("<U+{code_point:04X}>")
            } else {
                source.clone()
            };
            let (text, _) = printed(&source, PrintedKind::OtherText);
            assert_eq!(text, expected, "U+{code_point:04X}");
        }
    }

    #[test]
    fn every_character_that_is_not_replaced_has_a_width() {
        for character in '\0'..=char::MAX {
            let width = character.width();
            if !is_replaced(character) {
                assert!(
                    width.is_some_and(|width| width <= 3),
                    "U+{:04X} has the width {width:?}",
                    u32::from(character)
                );
            }
            // The design document's record of the version that is pinned.
            assert_eq!(width.is_none(), character.is_control());
        }
        assert_eq!('…'.width(), Some(1));
    }
}
