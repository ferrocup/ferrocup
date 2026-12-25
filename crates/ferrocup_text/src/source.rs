//! Source text, and the checks that refuse a text.

use std::fmt;

use crate::{
    ColumnUnit, LineColumn, LineIndex, Offset, PositionError, PrintedKind, TextRange, printed_form,
};

/// The character that a byte-order mark is once its bytes are decoded.
const BYTE_ORDER_MARK: char = '\u{FEFF}';

/// The bytes of a byte-order mark in UTF-8.
const BYTE_ORDER_MARK_BYTES: &[u8] = b"\xEF\xBB\xBF";

/// Why a text is refused.
///
/// This crate does not word the message a person sees. Its `Display` form is for a log or a failed
/// test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextError {
    /// The text has more than `u32::MAX` bytes.
    TooLarge {
        /// The number of bytes it has.
        len: usize,
    },
    /// The text starts with a byte-order mark.
    ByteOrderMark,
    /// The bytes are not valid UTF-8.
    InvalidUtf8 {
        /// The first byte that is not.
        offset: Offset,
        /// The line of that byte, and its column in bytes.
        at: LineColumn,
    },
}

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { len } => {
                write!(f, "a text of {len} bytes is larger than {}", u32::MAX)
            }
            Self::ByteOrderMark => f.write_str("the text starts with a byte-order mark"),
            Self::InvalidUtf8 { offset, .. } => {
                write!(f, "the byte at offset {offset} is not valid UTF-8")
            }
        }
    }
}

impl std::error::Error for TextError {}

/// A text that Ferrocup may read, with the index of its lines.
///
/// Making one is the only way that a file's bytes become text, so a text that is refused is refused
/// everywhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceText {
    text: String,
    lines: LineIndex,
}

impl SourceText {
    /// The text of a file's bytes, or of any other bytes.
    ///
    /// # Errors
    ///
    /// Refuses, in this order, more than `u32::MAX` bytes, a byte-order mark at the start, and
    /// bytes that are not valid UTF-8.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, TextError> {
        check_size(bytes.len())?;
        if bytes.starts_with(BYTE_ORDER_MARK_BYTES) {
            return Err(TextError::ByteOrderMark);
        }
        match String::from_utf8(bytes) {
            Ok(text) => Self::from_string(text),
            Err(error) => Err(invalid_utf8(error.as_bytes())),
        }
    }

    /// The text of a string, such as a document that an editor hands over.
    ///
    /// # Errors
    ///
    /// Refuses what [`from_bytes`](Self::from_bytes) refuses and a string can still hold: more than
    /// `u32::MAX` bytes, and U+FEFF as the first character.
    pub fn from_string(text: String) -> Result<Self, TextError> {
        check_size(text.len())?;
        if text.starts_with(BYTE_ORDER_MARK) {
            return Err(TextError::ByteOrderMark);
        }
        let lines = LineIndex::new(&text).ok_or(TextError::TooLarge { len: text.len() })?;
        Ok(Self { text, lines })
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The index of the text's lines.
    pub fn lines(&self) -> &LineIndex {
        &self.lines
    }

    /// The range of `line`, counted from 0, without its line ending.
    ///
    /// # Errors
    ///
    /// Refuses what [`LineIndex::line_range`] refuses.
    pub fn line_range(&self, line: u32) -> Result<TextRange, PositionError> {
        self.lines.line_range(&self.text, line)
    }

    /// The line and column of an offset, with the column counted in `unit`.
    ///
    /// # Errors
    ///
    /// Refuses what [`LineIndex::line_column`] refuses.
    pub fn line_column(&self, at: Offset, unit: ColumnUnit) -> Result<LineColumn, PositionError> {
        self.lines.line_column(&self.text, at, unit)
    }

    /// The offset of a line and column, with the column counted in `unit`.
    ///
    /// # Errors
    ///
    /// Refuses what [`LineIndex::offset`] refuses.
    pub fn offset(&self, at: LineColumn, unit: ColumnUnit) -> Result<Offset, PositionError> {
        self.lines.offset(&self.text, at, unit)
    }

    /// The column of an offset in display cells, from 0: how many cells the characters before it on
    /// its line take in the [printed form](printed_form) of that line.
    ///
    /// # Errors
    ///
    /// Refuses what [`line_column`](Self::line_column) refuses.
    pub fn cell_column(&self, at: Offset) -> Result<u64, PositionError> {
        let place = self.line_column(at, ColumnUnit::Utf8)?;
        let line = self.line_range(place.line)?;
        let before = self.text.get(line.start().to_usize()..at.to_usize());
        Ok(
            printed_form(before.unwrap_or_default(), PrintedKind::SourceLine)
                // The replacements of a very long line can take more cells than a `u32` counts.
                .map(|character| character.cells as u64)
                .sum(),
        )
    }
}

/// Refuses a text of `len` bytes when a `u32` cannot count them.
fn check_size(len: usize) -> Result<(), TextError> {
    match Offset::from_usize(len) {
        Some(_) => Ok(()),
        None => Err(TextError::TooLarge { len }),
    }
}

/// The refusal of `bytes`, which are not valid UTF-8 and are few enough for a `u32` to count.
fn invalid_utf8(bytes: &[u8]) -> TextError {
    // The valid part of the first chunk is all the text before the first byte that is not valid.
    let before = bytes.utf8_chunks().next().map_or("", |chunk| chunk.valid());
    let too_large = TextError::TooLarge { len: bytes.len() };
    let Some(offset) = Offset::from_usize(before.len()) else {
        return too_large;
    };
    let Some(lines) = LineIndex::new(before) else {
        return too_large;
    };
    let at = LineColumn {
        line: lines.last_line(),
        column: offset.get().saturating_sub(lines.last_line_start().get()),
    };
    TextError::InvalidUtf8 { offset, at }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The refusal of bytes whose first invalid byte is at `offset`, on `line`, at `column`.
    fn invalid(offset: u32, line: u32, column: u32) -> TextError {
        TextError::InvalidUtf8 {
            offset: Offset::new(offset),
            at: LineColumn { line, column },
        }
    }

    #[test]
    fn valid_utf8_becomes_text_with_its_lines() {
        let text = "class A {\r\n  String s = \"é中😀\";\r\n}\n";
        let source = SourceText::from_bytes(text.as_bytes().to_vec()).unwrap();
        assert_eq!(source.as_str(), text);
        assert_eq!(source.lines().last_line(), 3);
        assert_eq!(SourceText::from_string(text.to_owned()), Ok(source));
    }

    #[test]
    fn an_empty_text_is_read() {
        let source = SourceText::from_bytes(Vec::new()).unwrap();
        assert_eq!(source.as_str(), "");
        assert_eq!(source.lines().last_line(), 0);
    }

    #[test]
    fn the_largest_text_has_as_many_bytes_as_a_u32_counts() {
        assert_eq!(check_size(usize::try_from(u32::MAX).unwrap()), Ok(()));
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn a_text_of_more_bytes_than_a_u32_counts_is_refused_with_its_size() {
        let len = usize::try_from(u32::MAX).unwrap() + 1;
        let error = check_size(len).unwrap_err();
        assert_eq!(error, TextError::TooLarge { len });
        assert_eq!(
            error.to_string(),
            "a text of 4294967296 bytes is larger than 4294967295"
        );
    }

    #[test]
    fn a_byte_order_mark_at_the_start_is_refused() {
        let bytes = SourceText::from_bytes(b"\xEF\xBB\xBFclass A {}".to_vec());
        assert_eq!(bytes, Err(TextError::ByteOrderMark));
        let string = SourceText::from_string("\u{FEFF}class A {}".to_owned());
        assert_eq!(string, Err(TextError::ByteOrderMark));
    }

    #[test]
    fn a_byte_order_mark_is_refused_before_invalid_utf8() {
        let source = SourceText::from_bytes(b"\xEF\xBB\xBF\xFF".to_vec());
        assert_eq!(source, Err(TextError::ByteOrderMark));
    }

    #[test]
    fn a_byte_order_mark_that_is_not_at_the_start_is_a_character() {
        let source = SourceText::from_bytes(b"a\xEF\xBB\xBF".to_vec()).unwrap();
        assert_eq!(source.as_str(), "a\u{FEFF}");
    }

    #[test]
    fn invalid_utf8_is_refused_at_its_first_byte() {
        let refusal = |bytes: &[u8]| SourceText::from_bytes(bytes.to_vec()).unwrap_err();
        assert_eq!(refusal(b"\xFF"), invalid(0, 0, 0));
        // The column counts the two bytes of the character before it.
        assert_eq!(refusal(b"ok\r\n\xC3\xA9\xFFrest\xFF"), invalid(6, 1, 2));
        // A carriage return just before the byte ends a line.
        assert_eq!(refusal(b"a\r\xFF\n"), invalid(2, 1, 0));
        // Half of a surrogate pair is not UTF-8.
        assert_eq!(refusal(b"a\n\xED\xA0\x80"), invalid(2, 1, 0));
    }

    #[test]
    fn a_character_cut_short_by_the_end_is_refused_at_its_first_byte() {
        let error = SourceText::from_bytes(b"ab\xF0\x9F".to_vec()).unwrap_err();
        assert_eq!(error, invalid(2, 0, 2));
        assert_eq!(error.to_string(), "the byte at offset 2 is not valid UTF-8");
    }

    #[test]
    fn a_cell_column_counts_the_line_as_it_is_printed() {
        let text = "x\n\t\"日\u{202E}e\u{301}\";\r\n";
        let source = SourceText::from_string(text.to_owned()).unwrap();
        let cells = |at| source.cell_column(Offset::new(at));
        // The tab, the quotation mark, the wide character, the replacement, `e` and its accent.
        let places = [
            (0, 0),
            (1, 1),
            (2, 0),
            (3, 4),
            (4, 5),
            (7, 7),
            (10, 15),
            (11, 16),
            (13, 16),
            (14, 17),
            (15, 18),
            (17, 0),
        ];
        for (at, expected) in places {
            assert_eq!(cells(at), Ok(expected), "offset {at}");
        }
        let offset = Offset::new(16);
        assert_eq!(cells(16), Err(PositionError::InsideALineEnding { offset }));
    }
}
