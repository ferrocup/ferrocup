//! Text blocks, whose content is moved to the indentation of the code around it.
//!
//! `docs/design/format-style.md` says which ones and why that is safe, under "Further rewrites the tool
//! makes".

use ferrocup_java_lexer::{Unit, UnitValue, units};
use ferrocup_text::{SourceText, TextRange};

/// How many quotes a delimiter has.
const DELIMITER: usize = 3;

/// A text block that is moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TextBlock {
    /// The lines of its content, without the whitespace that all of them start with and that which ends
    /// each. The closing delimiter is on a line of its own after them.
    lines: Vec<String>,
    is_at_margin: bool,
}

impl TextBlock {
    /// The text block with this range, or `None` when it stays as written: when its lines start with
    /// different whitespace, or when whitespace that would go, a line terminator or a delimiter is
    /// written as a Unicode escape. A block with a backslash right after half of a surrogate pair that is
    /// written as such an escape stays too: javac 16 to 27 read that in another way, as
    /// `docs/design/lexer.md` says, and could then take another whitespace off.
    pub(crate) fn new(text: &SourceText, range: TextRange) -> Option<Self> {
        let units: Vec<_> = units(text, range)?.collect();
        let is_half = |unit: &Unit| matches!(unit.value, UnitValue::Surrogate(_));
        let mut pairs = units.iter().zip(units.iter().skip(1));
        if pairs.any(|(half, next)| is_half(half) && next.is('\\')) {
            return None;
        }
        let (opening, rest) = units.split_first_chunk::<DELIMITER>()?;
        let (inside, closing) = rest.split_last_chunk::<DELIMITER>()?;
        let mut lines = lines(inside)?.into_iter().map(Line::new);
        // Nothing but whitespace is after the opening delimiter.
        let first = lines.next()?;
        let lines: Vec<_> = lines.collect();
        // The line of the closing delimiter counts, also when nothing is before that.
        let (last, others) = lines.split_last()?;
        let gone = lines.iter().flat_map(|line| [line.start, line.end]);
        let mut gone = gone.chain([opening.as_slice(), closing, first.start]);
        if gone.any(|units| units.iter().any(|unit| unit.is_escape)) {
            return None;
        }
        let with_content = others.iter().filter(|line| !line.content.is_empty());
        let counted = with_content.chain([last]).map(|line| line.start);
        let shared = counted.clone().min_by_key(|start| start.len())?;
        let is_same = |start: &[Unit]| start.iter().zip(shared).all(|(a, b)| a.value == b.value);
        if !counted.clone().all(is_same) {
            return None;
        }
        let written = |line: &Line<'_>| {
            let Some(end) = line.content.last() else {
                return Some(String::new());
            };
            let first = line.start.get(shared.len()).or(line.content.first())?;
            let range = first.range.to_usize().start..end.range.to_usize().end;
            text.as_str().get(range).map(str::to_owned)
        };
        let mut written: Vec<_> = lines.iter().map(written).collect::<Option<_>>()?;
        // So that the string does not end in a line terminator (JLS 3.10.7).
        match last.content.last() {
            Some(half) if is_half(half) => return None,
            Some(_) => written.last_mut()?.push('\\'),
            None => drop(written.pop()),
        }
        Some(Self {
            lines: written,
            is_at_margin: shared.is_empty(),
        })
    }

    pub(crate) fn lines(&self) -> &[String] {
        &self.lines
    }

    /// Whether its content starts at the left margin, where it stays.
    pub(crate) fn is_at_margin(&self) -> bool {
        self.is_at_margin
    }
}

/// The units of a line, without its line terminator.
struct Line<'u> {
    /// The whitespace that it starts with, which is all of a line without content.
    start: &'u [Unit],
    content: &'u [Unit],
    /// The whitespace that ends it.
    end: &'u [Unit],
}

impl<'u> Line<'u> {
    fn new(units: &'u [Unit]) -> Self {
        let start = units.iter().take_while(|unit| is_space(unit)).count();
        let (start, rest) = units.split_at(start);
        let end = rest.iter().rev().take_while(|unit| is_space(unit)).count();
        let (content, end) = rest.split_at(rest.len() - end);
        Self {
            start,
            content,
            end,
        }
    }
}

/// The units of each line, without the line terminators, or `None` when one of those is written as
/// Unicode escapes alone.
fn lines(units: &[Unit]) -> Option<Vec<&[Unit]>> {
    let mut lines = Vec::new();
    let mut rest = units;
    while let Some(end) = rest.iter().position(|unit| unit.is('\r') || unit.is('\n')) {
        let (line, after) = rest.split_at(end);
        let is_pair = matches!(after, [first, second, ..] if first.is('\r') && second.is('\n'));
        let (terminator, after) = after.split_at(if is_pair { 2 } else { 1 });
        if terminator.iter().all(|unit| unit.is_escape) {
            return None;
        }
        lines.push(line);
        rest = after;
    }
    lines.push(rest);
    Some(lines)
}

/// Whether `String.stripIndent` takes a character for whitespace, which goes by
/// `Character.isWhitespace` (JLS 3.10.6). The spaces that no line may break at are none.
fn is_space(unit: &Unit) -> bool {
    match unit.value {
        UnitValue::Character('\u{1C}'..='\u{1F}') => true,
        UnitValue::Character(character) => {
            character.is_whitespace()
                && !matches!(character, '\u{85}' | '\u{A0}' | '\u{2007}' | '\u{202F}')
        }
        UnitValue::Surrogate(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text block with this text after its opening delimiter. A `§` stands for a backslash and a `u`.
    fn block(text: &str) -> Option<TextBlock> {
        let source = ["\"\"\"", text, "\"\"\""].concat().replace('§', "\\u");
        let source = SourceText::from_string(source).unwrap();
        TextBlock::new(&source, whole(&source))
    }

    fn whole(text: &SourceText) -> TextRange {
        let ends = [0, text.as_str().len()];
        let ends = ends.map(|end| ferrocup_text::Offset::from_usize(end).unwrap());
        TextRange::new(ends[0], ends[1]).unwrap()
    }

    #[test]
    fn the_whitespace_that_all_lines_start_with_goes() {
        for (text, lines) in [
            ("\n  a\n   b\n  ", &["a", " b"][..]),
            ("\r\n  a\r   b\n  ", &["a", " b"]),
            ("\n \ta\n \t\tb\n \t ", &["a", "\tb"]),
            (" \t\n  a \n\n   \n  b\t\n  ", &["a", "", "", "b"]),
            ("\n    a\n  ", &["  a"]),
            ("\n  a\n    b\\\\ ", &["a", "  b\\\\\\"]),
            ("\n  \u{A0}a\u{A0}\n  ", &["\u{A0}a\u{A0}"]),
            ("\n  a\r§000a\n  b\n  ", &["a", "", "b"]),
            ("\n  \u{85}a\u{85}\n  ", &["\u{85}a\u{85}"]),
            ("\n  \u{2007}a\u{202F}\n  ", &["\u{2007}a\u{202F}"]),
            ("\n  \u{2003}a\u{2003}\n  \u{2003}", &["a"]),
            ("\n  \u{1C}a\n  \u{1C}", &["a"]),
            ("\n  ", &[]),
            ("\n  §0061 §0020b\n  ", &["§0061 §0020b"]),
        ] {
            let block = block(text).unwrap();
            let lines: Vec<_> = lines.iter().map(|line| line.replace('§', "\\u")).collect();
            assert_eq!(block.lines(), lines, "{text:?}");
            assert!(!block.is_at_margin(), "{text:?}");
        }
        for text in ["\n", "\na\n  ", "\n  a\n", "\n  a\nb"] {
            assert!(block(text).unwrap().is_at_margin(), "{text:?}");
        }
    }

    #[test]
    fn a_block_stays_when_its_lines_differ_or_whitespace_that_would_go_is_escaped() {
        for text in [
            "\n\ta\n  b\n  ",
            "\n  a\n\t",
            "\n \ta\n\t b\n\t ",
            "\n§0020 a\n  ",
            "\n  a§0020\n  ",
            "\n  a§000a  b\n  ",
            "\n  a\n §0020",
            "§0020\n  a\n  ",
            "\n  a§d83d\\\\u000d  \n  ",
            "\n  a§d83d",
        ] {
            assert_eq!(block(text), None, "{text:?}");
        }
        // The delimiters.
        for text in ["§0022\"\"\n  a\n  \"\"\"", "\"\"\"\n  a\n  \"\"§0022"] {
            let source = SourceText::from_string(text.replace('§', "\\u")).unwrap();
            assert_eq!(TextBlock::new(&source, whole(&source)), None, "{text:?}");
        }
    }
}
