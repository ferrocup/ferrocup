//! The lines of text that is copied.

use ferrocup_java_lexer::units;
use ferrocup_text::{SourceText, TextRange};

/// The lines of `range`, without what ends them. There is always one, and it may be empty.
///
/// A line ends at a line terminator that is written out, which holds a carriage return or a line
/// feed as a byte of the file, even when its other half is a Unicode escape. One that is written
/// only as escapes is text of its line.
pub(crate) fn lines(text: &SourceText, range: TextRange) -> Vec<TextRange> {
    let mut lines = Vec::new();
    let mut start = range.start();
    let mut units = units(text, range).into_iter().flatten().peekable();
    while let Some(unit) = units.next() {
        if !unit.is('\n') && !unit.is('\r') {
            continue;
        }
        let mut end = unit.range.end();
        let mut is_written_out = !unit.is_escape;
        if unit.is('\r')
            && let Some(second) = units.next_if(|second| second.is('\n'))
        {
            end = second.range.end();
            is_written_out |= !second.is_escape;
        }
        if is_written_out {
            lines.extend(TextRange::new(start, unit.range.start()));
            start = end;
        }
    }
    lines.extend(TextRange::new(start, range.end()));
    lines
}

#[cfg(test)]
mod tests {
    use ferrocup_text::Offset;

    use super::*;

    fn split(text: &str) -> Vec<String> {
        let text = SourceText::from_string(text.replace('§', "\\u")).unwrap();
        let end = Offset::from_usize(text.as_str().len()).unwrap();
        let range = TextRange::new(Offset::new(0), end).unwrap();
        lines(&text, range)
            .iter()
            .map(|line| {
                let line = text.as_str().get(line.to_usize()).unwrap();
                line.replace("\\u", "§")
            })
            .collect()
    }

    #[test]
    fn each_line_ending_ends_a_line() {
        assert_eq!(split("a\nb\rc\r\nd"), ["a", "b", "c", "d"]);
        assert_eq!(split("\n\r"), ["", "", ""]);
        assert_eq!(split(""), [""]);
    }

    #[test]
    fn an_escaped_line_ending_is_text_and_one_that_is_half_a_byte_is_not() {
        assert_eq!(
            split("a§000ab§000dc§000d§000ad"),
            ["a§000ab§000dc§000d§000ad"]
        );
        assert_eq!(split("a§000d\nb\r§000ac"), ["a", "b", "c"]);
        assert_eq!(split("a§000a\nb"), ["a§000a", "b"]);
        // An odd backslash before it, so that it is no escape.
        assert_eq!(split("a\\§000d\nb"), ["a\\§000d", "b"]);
    }
}
