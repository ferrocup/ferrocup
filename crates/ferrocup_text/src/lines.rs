//! The index of lines.

use crate::Offset;

/// A line and a column, both counted from 0. Whoever writes one out for a person adds 1 to each
/// number as it is written, as a `u64`, because the last line of the largest text is `u32::MAX`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LineColumn {
    /// The line, from 0.
    pub line: u32,
    /// The column, from 0, in the unit that the giver of this value names.
    pub column: u32,
}

/// Where each line of a text starts.
///
/// A line feed, a carriage return, and a carriage return followed by a line feed each end a line,
/// and nothing else does. These are the line terminators of JLS §3.4, counted in the text as it is
/// and not after Unicode escapes are translated (JLS §3.3). A text may mix all three. It always has
/// at least one line, and one that ends with a line ending has an empty last line.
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
        let mut bytes = text.bytes().enumerate().peekable();
        while let Some((index, byte)) = bytes.next() {
            let ends_a_line = match byte {
                b'\n' => true,
                // Before a line feed, the pair ends the line, and the line feed is still to come.
                b'\r' => bytes.peek().is_none_or(|&(_, next)| next != b'\n'),
                _ => false,
            };
            if ends_a_line {
                starts.push(Offset::from_usize(index + 1)?);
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

    /// The offset the last line starts at.
    pub(crate) fn last_line_start(&self) -> Offset {
        self.starts.last().copied().unwrap_or_default()
    }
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
}
