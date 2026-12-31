//! The lines of text that is copied.

use ferrocup_java_lexer::{Unit, units};
use ferrocup_text::{Offset, SourceText, TextRange};

/// The lines of `range`, without what ends them. There is always one, and it may be empty.
///
/// A line ends at a line terminator that is written out, which holds a carriage return or a line
/// feed as a byte of the file, even when its other half is a Unicode escape. One that is written
/// only as escapes is text of its line.
pub(crate) fn lines(text: &SourceText, range: TextRange) -> Vec<TextRange> {
    if let Some(lines) = plain_lines(text, range) {
        return lines;
    }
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

/// [`lines`] for a range in which no backslash is before a `u`, and so with no escape (JLS 3.3).
/// Its ends of lines are all written out. Most are such, and their bytes say all of it.
fn plain_lines(text: &SourceText, range: TextRange) -> Option<Vec<TextRange>> {
    let written = text.as_str().get(range.to_usize())?;
    if written.contains("\\u") {
        return None;
    }
    let mut lines = Vec::new();
    let mut start = range.start();
    let mut bytes = written.bytes().enumerate().peekable();
    while let Some((at, byte)) = bytes.next() {
        if byte != b'\n' && byte != b'\r' {
            continue;
        }
        let is_pair = byte == b'\r' && bytes.next_if(|&(_, next)| next == b'\n').is_some();
        let at = range.start().to_usize() + at;
        lines.extend(TextRange::new(start, Offset::from_usize(at)?));
        start = Offset::from_usize(at + 1 + usize::from(is_pair))?;
    }
    lines.extend(TextRange::new(start, range.end()));
    Some(lines)
}

/// The character that a text ends in, when that is written as a Unicode escape.
///
/// The lexer says whether it is one, because that depends on what is before its backslash. Most
/// texts do not look as if they ended in one, and are not read for it.
pub(crate) fn escape_at_end(text: &str) -> Option<Unit> {
    let (rest, digits) = text.split_at_checked(text.len().checked_sub(4)?)?;
    let looks_like_one = digits.bytes().all(|digit| digit.is_ascii_hexdigit())
        && rest.ends_with('u')
        && rest.trim_end_matches('u').ends_with('\\');
    if !looks_like_one {
        return None;
    }
    // The start of a file is where a byte order mark is no text. Here it is none that matters.
    let text = text.trim_start_matches('\u{FEFF}');
    let text = SourceText::from_string(text.to_owned()).ok()?;
    let end = Offset::from_usize(text.as_str().len())?;
    let range = TextRange::new(Offset::new(0), end)?;
    units(&text, range)?.last().filter(|unit| unit.is_escape)
}

#[cfg(test)]
mod tests {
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
    fn a_backslash_that_starts_no_escape_is_text() {
        // Without a backslash before a `u`, and with one that another keeps from starting an escape.
        assert_eq!(split("a\\n\r\n\\\nb"), ["a\\n", "\\", "b"]);
        assert_eq!(split("a\\\\\rb"), ["a\\\\", "b"]);
    }

    #[test]
    fn an_escape_ends_a_text_whatever_starts_it() {
        for (text, is_escape) in [
            ("§000d", true),
            ("\u{FEFF}§000d", true),
            ("\u{FEFF}\u{FEFF}a§000d", true),
            ("\u{FEFF}\\§000d", false),
            ("a", false),
        ] {
            let end = escape_at_end(&text.replace('§', "\\u"));
            assert_eq!(end.is_some_and(|unit| unit.is('\r')), is_escape, "{text}");
        }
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
