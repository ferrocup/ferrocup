//! The index of lines, and lines and columns.

use std::fmt;

use crate::{Offset, TextRange};

/// What a column counts, from the start of its line. A tab counts as the one character it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColumnUnit {
    /// Bytes of UTF-8.
    Utf8,
    /// UTF-16 code units. With 1 added to each number, a line and column in this unit is one that a
    /// terminal or an editor can open.
    Utf16,
}

impl ColumnUnit {
    /// How many of this unit `character` takes.
    const fn size(self, character: char) -> usize {
        match self {
            Self::Utf8 => character.len_utf8(),
            Self::Utf16 => character.len_utf16(),
        }
    }
}

/// A line and a column, both counted from 0. Whoever writes one out for a person adds 1 to each
/// number as it is written, as a `u64`, because the last line of the largest text is `u32::MAX`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LineColumn {
    /// The line, from 0.
    pub line: u32,
    /// The column, from 0, in the unit that the giver of this value names.
    pub column: u32,
}

/// Why an offset, a line, or a line and column names no place in a text.
///
/// It is never answered with a nearby place. The caller decides what to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositionError {
    /// The offset is past the end of the text.
    PastTheEnd {
        /// The offset asked about.
        offset: Offset,
        /// The number of bytes in the text.
        len: usize,
    },
    /// The offset is inside a character that takes more than one byte.
    InsideACharacter {
        /// The offset asked about.
        offset: Offset,
    },
    /// The offset is between the carriage return and the line feed of one line ending, which no
    /// line and column names.
    InsideALineEnding {
        /// The offset asked about.
        offset: Offset,
    },
    /// The line is past the last line.
    PastTheLastLine {
        /// The line asked about, from 0.
        line: u32,
        /// The last line, from 0.
        last_line: u32,
    },
    /// The column is past the end of its line.
    PastTheEndOfTheLine {
        /// The line and column asked about.
        at: LineColumn,
        /// The end of that line, before its line ending.
        end: Offset,
    },
    /// The column is inside a character: between two of its bytes, or in UTF-16 between the two
    /// halves of a surrogate pair.
    ColumnInsideACharacter {
        /// The line and column asked about.
        at: LineColumn,
        /// Where that character starts.
        character: Offset,
    },
}

impl fmt::Display for PositionError {
    /// Lines and columns are written as they are held, from 0: this is for a log or a failed test.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PastTheEnd { offset, len } => {
                write!(
                    f,
                    "offset {offset} is past the end of a text of length {len}"
                )
            }
            Self::InsideACharacter { offset } => {
                write!(f, "offset {offset} is inside a character")
            }
            Self::InsideALineEnding { offset } => {
                write!(f, "offset {offset} is inside a line ending")
            }
            Self::PastTheLastLine { line, last_line } => {
                write!(
                    f,
                    "line {line} is past the last line, {last_line}, counted from 0"
                )
            }
            Self::PastTheEndOfTheLine { at, .. } => write!(
                f,
                "column {} is past the end of line {}, both counted from 0",
                at.column, at.line
            ),
            Self::ColumnInsideACharacter { at, .. } => write!(
                f,
                "column {} of line {}, both counted from 0, is inside a character",
                at.column, at.line
            ),
        }
    }
}

impl std::error::Error for PositionError {}

/// The highest bit of each byte of `word` that is `byte`, and no other bit.
const fn equal_bytes(word: u64, byte: u8) -> u64 {
    const LOW: u64 = u64::from_le_bytes([0x7F; 8]);
    let differs = word ^ u64::from_le_bytes([byte; 8]);
    // Adding to the low seven bits of a byte carries into its highest bit, and never past it.
    !(((differs & LOW) + LOW) | differs | LOW)
}

/// Where each line of a text starts.
///
/// A line feed, a carriage return, and a carriage return followed by a line feed each end a line,
/// and nothing else does. These are the line terminators of JLS §3.4, counted in the text as it is
/// and not after Unicode escapes are translated (JLS §3.3). A text may mix all three. It always has
/// at least one line, and one that ends with a line ending has an empty last line.
///
/// The index does not hold the text, so each function that looks at a line takes the text again. It
/// must be the one the index was made from. For any other the answer means nothing, though there is
/// still no panic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineIndex {
    /// The offset each line starts at. The first is always 0.
    starts: Vec<Offset>,
}

impl LineIndex {
    /// The index of the lines of `text`, or `None` when the text has more than `u32::MAX` bytes.
    ///
    /// Any other string will do. It need not be one that [`SourceText`](crate::SourceText) accepts.
    pub fn new(text: &str) -> Option<Self> {
        // With the length checked, every offset below fits.
        Offset::from_usize(text.len())?;
        let mut starts = vec![Offset::new(0)];
        let bytes = text.as_bytes();
        // Most bytes end no line, and eight at a time are passed over faster than one.
        let (words, rest) = bytes.as_chunks::<8>();
        let mut ends = |index: usize| {
            // Before a line feed, the pair ends the line, and the line feed is still to come.
            if bytes.get(index) == Some(&b'\n') || bytes.get(index + 1) != Some(&b'\n') {
                starts.push(Offset::from_usize(index + 1)?);
            }
            Some(())
        };
        for (number, word) in words.iter().enumerate() {
            let word = u64::from_le_bytes(*word);
            let mut found = equal_bytes(word, b'\n') | equal_bytes(word, b'\r');
            while found != 0 {
                ends(number * 8 + found.trailing_zeros() as usize / 8)?;
                found &= found - 1;
            }
        }
        for (index, byte) in rest.iter().enumerate() {
            if matches!(byte, b'\n' | b'\r') {
                ends(words.len() * 8 + index)?;
            }
        }
        Some(Self { starts })
    }

    /// The number of the last line, counted from 0.
    ///
    /// It is not a count of lines: a text of `u32::MAX` line feeds has one more line than a `u32`
    /// can count.
    pub fn last_line(&self) -> u32 {
        line_number(self.starts.len().saturating_sub(1))
    }

    /// The range of `line`, counted from 0, without its line ending.
    ///
    /// # Errors
    ///
    /// Refuses a line past the last one.
    pub fn line_range(&self, text: &str, line: u32) -> Result<TextRange, PositionError> {
        let (start, content) = self.line(text, line)?;
        let end = offset_of(start.to_usize() + content.len());
        TextRange::new(start, end).ok_or(PositionError::PastTheEnd {
            offset: start,
            len: text.len(),
        })
    }

    /// The line and column of an offset, with the column counted in `unit`.
    ///
    /// # Errors
    ///
    /// Refuses an offset that is past the end of the text, inside a character, or between the
    /// carriage return and the line feed of one line ending.
    pub fn line_column(
        &self,
        text: &str,
        at: Offset,
        unit: ColumnUnit,
    ) -> Result<LineColumn, PositionError> {
        if at.to_usize() > text.len() {
            return Err(PositionError::PastTheEnd {
                offset: at,
                len: text.len(),
            });
        }
        let inside_a_character = PositionError::InsideACharacter { offset: at };
        let (before, after) = text
            .split_at_checked(at.to_usize())
            .ok_or(inside_a_character)?;
        if before.ends_with('\r') && after.starts_with('\n') {
            return Err(PositionError::InsideALineEnding { offset: at });
        }
        // The first line starts at 0, so at least one line starts at or before any offset.
        let line = self
            .starts
            .partition_point(|&start| start <= at)
            .saturating_sub(1);
        let start = self.starts.get(line).copied().unwrap_or_default();
        let before = before.get(start.to_usize()..).ok_or(inside_a_character)?;
        let column: usize = before.chars().map(|character| unit.size(character)).sum();
        Ok(LineColumn {
            line: line_number(line),
            // A column is never more than the bytes before it, so it fits.
            column: u32::try_from(column).unwrap_or(u32::MAX),
        })
    }

    /// The offset of a line and column, with the column counted in `unit`. The end of a line, just
    /// before its line ending, is a place.
    ///
    /// # Errors
    ///
    /// Refuses a line past the last one, and a column that is past the end of its line or inside a
    /// character.
    pub fn offset(
        &self,
        text: &str,
        at: LineColumn,
        unit: ColumnUnit,
    ) -> Result<Offset, PositionError> {
        let (start, content) = self.line(text, at.line)?;
        let wanted = at.column as usize;
        let mut column = 0;
        for (index, character) in content.char_indices() {
            if column == wanted {
                return Ok(offset_of(start.to_usize() + index));
            }
            column += unit.size(character);
            if column > wanted {
                let character = offset_of(start.to_usize() + index);
                return Err(PositionError::ColumnInsideACharacter { at, character });
            }
        }
        let end = offset_of(start.to_usize() + content.len());
        if column == wanted {
            Ok(end)
        } else {
            Err(PositionError::PastTheEndOfTheLine { at, end })
        }
    }

    /// Where `line` starts, and its text without its line ending.
    fn line<'a>(&self, text: &'a str, line: u32) -> Result<(Offset, &'a str), PositionError> {
        let index = line as usize;
        let start = *self
            .starts
            .get(index)
            .ok_or(PositionError::PastTheLastLine {
                line,
                last_line: self.last_line(),
            })?;
        let whole = match self.starts.get(index.saturating_add(1)) {
            Some(next) => text.get(start.to_usize()..next.to_usize()),
            None => text.get(start.to_usize()..),
        };
        // Only a text that the index was not made from has no such stretch.
        let whole = whole.ok_or(PositionError::PastTheEnd {
            offset: start,
            len: text.len(),
        })?;
        let content = whole
            .strip_suffix("\r\n")
            .or_else(|| whole.strip_suffix(['\r', '\n']))
            .unwrap_or(whole);
        Ok((start, content))
    }

    /// The offset the last line starts at.
    pub(crate) fn last_line_start(&self) -> Offset {
        self.starts.last().copied().unwrap_or_default()
    }
}

/// The offset of `index`, an index into a text that an index of lines was made from. It always fits,
/// because such a text has at most `u32::MAX` bytes.
fn offset_of(index: usize) -> Offset {
    Offset::from_usize(index).unwrap_or(Offset::new(u32::MAX))
}

/// The number of the line at `index` in the list of starts. It always fits: a text of at most
/// `u32::MAX` bytes has at most one more line than that, and the first is number 0.
fn line_number(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The offsets that the lines of `text` start at.
    fn starts(text: &str) -> Vec<u32> {
        let index = LineIndex::new(text).unwrap();
        assert_eq!(
            usize::try_from(index.last_line()).unwrap(),
            index.starts.len() - 1
        );
        index.starts.into_iter().map(Offset::get).collect()
    }

    #[test]
    fn an_empty_text_has_one_line() {
        assert_eq!(starts(""), [0]);
    }

    #[test]
    fn a_text_with_no_line_ending_has_one_line() {
        assert_eq!(starts("class A {}"), [0]);
    }

    #[test]
    fn each_line_ending_ends_a_line() {
        assert_eq!(starts("a\nb"), [0, 2]);
        assert_eq!(starts("a\rb"), [0, 2]);
        assert_eq!(starts("a\r\nb"), [0, 3]);
    }

    #[test]
    fn a_text_may_mix_the_line_endings() {
        assert_eq!(starts("a\nb\r\nc\rd"), [0, 2, 5, 7]);
        assert_eq!(starts("\n\r"), [0, 1, 2]);
        assert_eq!(starts("\r\r\n\n"), [0, 1, 3, 4]);
    }

    /// The same as `starts`, one byte at a time.
    fn plain_starts(text: &str) -> Vec<u32> {
        let mut starts = vec![0];
        let mut bytes = (1..).zip(text.bytes()).peekable();
        while let Some((next, byte)) = bytes.next() {
            let is_pair = byte == b'\r' && bytes.peek().is_some_and(|&(_, next)| next == b'\n');
            if matches!(byte, b'\n' | b'\r') && !is_pair {
                starts.push(next);
            }
        }
        starts
    }

    /// Eight bytes are read at once, so a line ending is tried at each place among them and across two
    /// such reads, with every other line ending around it.
    #[test]
    fn a_line_ending_is_found_wherever_it_is_among_the_bytes() {
        let characters = ['a', '\n', '\r'];
        for number in 0..3_usize.pow(10) {
            let digits = std::iter::successors(Some(number), |number| Some(number / 3));
            let text: String = digits.take(10).map(|digit| characters[digit % 3]).collect();
            // With six more bytes, the ten are on both sides of the end of the first read.
            for text in [format!("aaaaaa{text}"), text] {
                assert_eq!(starts(&text), plain_starts(&text), "{text:?}");
            }
        }
    }

    /// Each has a byte that differs from a line ending in one bit, or is next to one.
    #[test]
    fn a_byte_that_is_much_like_a_line_ending_ends_no_line() {
        for like in [
            "\t", "\u{B}", "\u{C}", "\u{E}", "\u{8}", "\u{F}", "*", "\u{40A}", "\u{40D}",
        ] {
            for before in 0..8 {
                let text = format!("{}{like}\n{like}\r{like}aaaaaaa", "a".repeat(before));
                assert_eq!(starts(&text), plain_starts(&text), "{text:?}");
                assert_eq!(starts(&text).len(), 3, "{text:?}");
            }
        }
    }

    #[test]
    fn a_text_that_ends_with_a_line_ending_has_an_empty_last_line() {
        assert_eq!(starts("a\n"), [0, 2]);
        assert_eq!(starts("a\r"), [0, 2]);
        assert_eq!(starts("a\r\n"), [0, 3]);
    }

    #[test]
    fn nothing_else_ends_a_line() {
        // A vertical tab, a form feed, U+0085, U+2028 and U+2029.
        assert_eq!(starts("a\u{B}b\u{C}c\u{85}d\u{2028}e\u{2029}f"), [0]);
    }

    #[test]
    fn a_line_terminator_written_as_a_unicode_escape_ends_no_line() {
        // The backslash is made here, so that no tool can turn the escape into the character.
        for digits in ["000a", "000d"] {
            let text = format!("// a{}u{digits}int b;\nint c;", char::from(92));
            assert_eq!(text.len(), 23);
            assert_eq!(starts(&text), [0, 17]);
        }
    }

    /// The answers of an index about the text it was made from.
    struct Indexed(&'static str, LineIndex);

    fn indexed(text: &'static str) -> Indexed {
        Indexed(text, LineIndex::new(text).unwrap())
    }

    impl Indexed {
        fn line_column(&self, at: u32, unit: ColumnUnit) -> Result<(u32, u32), PositionError> {
            let found = self.1.line_column(self.0, Offset::new(at), unit)?;
            Ok((found.line, found.column))
        }

        fn offset(&self, line: u32, column: u32, unit: ColumnUnit) -> Result<u32, PositionError> {
            let at = LineColumn { line, column };
            self.1.offset(self.0, at, unit).map(Offset::get)
        }

        fn line_range(&self, line: u32) -> Result<(u32, u32), PositionError> {
            let range = self.1.line_range(self.0, line)?;
            Ok((range.start().get(), range.end().get()))
        }
    }

    #[test]
    fn a_line_range_leaves_the_line_ending_out() {
        let text = indexed("ab\ncd\r\n\ref");
        assert_eq!(text.line_range(0), Ok((0, 2)));
        assert_eq!(text.line_range(1), Ok((3, 5)));
        assert_eq!(text.line_range(2), Ok((7, 7)));
        assert_eq!(text.line_range(3), Ok((8, 10)));
        let past_the_last_line = PositionError::PastTheLastLine {
            line: 4,
            last_line: 3,
        };
        assert_eq!(text.line_range(4), Err(past_the_last_line));
    }

    #[test]
    fn an_empty_text_has_one_place() {
        let text = indexed("");
        assert_eq!(text.line_range(0), Ok((0, 0)));
        for unit in [ColumnUnit::Utf8, ColumnUnit::Utf16] {
            assert_eq!(text.line_column(0, unit), Ok((0, 0)));
            assert_eq!(text.offset(0, 0, unit), Ok(0));
        }
    }

    #[test]
    fn a_column_is_counted_in_the_unit_that_is_named() {
        // After the tab, the characters take 2, 3 and 4 bytes, and 1, 1 and 2 UTF-16 code units.
        let text = indexed("x\n\té中😀b");
        assert_eq!(text.line_column(12, ColumnUnit::Utf8), Ok((1, 10)));
        assert_eq!(text.line_column(12, ColumnUnit::Utf16), Ok((1, 5)));
        assert_eq!(text.offset(1, 10, ColumnUnit::Utf8), Ok(12));
        assert_eq!(text.offset(1, 5, ColumnUnit::Utf16), Ok(12));
    }

    #[test]
    fn an_offset_past_the_end_is_refused() {
        let text = indexed("ab");
        assert_eq!(text.line_column(2, ColumnUnit::Utf8), Ok((0, 2)));
        let past_the_end = PositionError::PastTheEnd {
            offset: Offset::new(3),
            len: 2,
        };
        assert_eq!(text.line_column(3, ColumnUnit::Utf8), Err(past_the_end));
    }

    #[test]
    fn an_offset_inside_a_character_is_refused() {
        let text = indexed("a😀");
        for at in 2..5 {
            let offset = Offset::new(at);
            assert_eq!(
                text.line_column(at, ColumnUnit::Utf16),
                Err(PositionError::InsideACharacter { offset })
            );
        }
    }

    #[test]
    fn an_offset_inside_a_line_ending_is_refused() {
        let text = indexed("a\r\nb");
        assert_eq!(text.line_column(1, ColumnUnit::Utf8), Ok((0, 1)));
        let offset = Offset::new(2);
        assert_eq!(
            text.line_column(2, ColumnUnit::Utf8),
            Err(PositionError::InsideALineEnding { offset })
        );
        assert_eq!(text.line_column(3, ColumnUnit::Utf8), Ok((1, 0)));
        // Two line endings, and not one.
        assert_eq!(indexed("\n\r").line_column(1, ColumnUnit::Utf8), Ok((1, 0)));
    }

    #[test]
    fn a_line_past_the_last_line_is_refused() {
        let past_the_last_line = PositionError::PastTheLastLine {
            line: 2,
            last_line: 1,
        };
        let text = indexed("a\n");
        assert_eq!(text.offset(1, 0, ColumnUnit::Utf8), Ok(2));
        assert_eq!(text.offset(2, 0, ColumnUnit::Utf8), Err(past_the_last_line));
    }

    #[test]
    fn a_column_past_the_end_of_its_line_is_refused_with_that_end() {
        let text = indexed("ab\r\ncd");
        assert_eq!(text.offset(0, 2, ColumnUnit::Utf16), Ok(2));
        let past_the_end_of_the_line = PositionError::PastTheEndOfTheLine {
            at: LineColumn { line: 0, column: 3 },
            end: Offset::new(2),
        };
        assert_eq!(
            text.offset(0, 3, ColumnUnit::Utf16),
            Err(past_the_end_of_the_line)
        );
    }

    #[test]
    fn a_column_inside_a_character_is_refused_with_its_start() {
        let text = indexed("a😀b");
        let inside = |column| {
            Err(PositionError::ColumnInsideACharacter {
                at: LineColumn { line: 0, column },
                character: Offset::new(1),
            })
        };
        assert_eq!(text.offset(0, 1, ColumnUnit::Utf16), Ok(1));
        assert_eq!(text.offset(0, 2, ColumnUnit::Utf16), inside(2));
        assert_eq!(text.offset(0, 3, ColumnUnit::Utf16), Ok(5));
        assert_eq!(text.offset(0, 2, ColumnUnit::Utf8), inside(2));
    }

    #[test]
    fn lines_are_found_in_a_text_that_source_text_refuses() {
        let text = indexed("\u{FEFF}a\nb");
        assert_eq!(text.line_column(4, ColumnUnit::Utf8), Ok((0, 4)));
        assert_eq!(text.line_column(4, ColumnUnit::Utf16), Ok((0, 2)));
        assert_eq!(text.offset(1, 1, ColumnUnit::Utf16), Ok(6));
    }

    #[test]
    fn a_text_the_index_was_not_made_from_does_not_panic() {
        let index = LineIndex::new("ab\r\ncd\nef").unwrap();
        for other in ["", "a", "\r\n", "é😀é😀", "aaaaaaaaaaaaaaaaaaaaaaaaa"] {
            for number in 0..12 {
                for unit in [ColumnUnit::Utf8, ColumnUnit::Utf16] {
                    let at = LineColumn {
                        line: number / 4,
                        column: number % 4,
                    };
                    let _ = index.line_column(other, Offset::new(number), unit);
                    let _ = index.offset(other, at, unit);
                }
                let _ = index.line_range(other, number);
            }
        }
    }
}
