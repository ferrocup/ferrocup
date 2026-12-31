//! What a comment holds once its frame is taken off, and where each part is written.
//!
//! The characters are those after the Unicode escapes are translated (JLS 3.3), and a line ends as it
//! does in the rest of a file (JLS 3.4).

use ferrocup_java_lexer::{Unit, UnitValue, units};
use ferrocup_text::{Offset, SourceText, TextRange};

use crate::PieceKind;
use crate::readings::{Reading, Readings};

/// One character of the content.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Item {
    /// The character. A line terminator of any form, with the margin of the line after it, is one
    /// `\n`. A surrogate without a partner is the replacement character, which starts nothing.
    pub(crate) value: char,
    /// Where it starts.
    pub(crate) start: Offset,
    /// Where a line terminator itself ends, and the margin starts.
    pub(crate) margin: Offset,
    /// Where it ends.
    pub(crate) end: Offset,
}

/// A comment, cut into its frame and its content.
#[derive(Debug)]
pub(crate) struct Content {
    /// The pieces before the content.
    pub(crate) open: Vec<(PieceKind, TextRange)>,
    /// The content.
    pub(crate) items: Vec<Item>,
    /// The `///` of each line of a Markdown comment, in order. In a traditional one there is none.
    pub(crate) line_markers: Vec<TextRange>,
    /// The mark that closes a traditional comment.
    pub(crate) close: Option<TextRange>,
}

/// Whether a character is white space inside a line.
pub(crate) fn is_blank(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\u{C}')
}

/// Whether a character is white space or the end of a line.
pub(crate) fn is_space(character: char) -> bool {
    character == '\n' || is_blank(character)
}

impl Content {
    /// Cuts the traditional comment at `range`, or gives `None` when no whole `/** */` comment is there.
    ///
    /// What is margin follows the version of `readings`.
    pub(crate) fn traditional(
        text: &SourceText,
        range: TextRange,
        readings: Readings,
    ) -> Option<Self> {
        // A unit takes a byte or more, so this much room is enough, and it is taken at once.
        // The range is checked first, so that none is taken for one that is not in the text.
        let read = units(text, range)?;
        let mut all = Vec::with_capacity(range.to_usize().len());
        all.extend(read);
        let is = |at: usize, character| all.get(at).is_some_and(|unit| unit.is(character));
        let starts = is(0, '/') && is(1, '*') && is(2, '*');
        let last = all.len().checked_sub(2)?;
        if !starts || last < 3 || !is(last, '*') || !is(last + 1, '/') {
            return None;
        }

        let mut open = 3;
        while open < last && is(open, '*') {
            open += 1;
        }
        let mut close = last;
        while close > open && is(close - 1, '*') {
            close -= 1;
        }
        // The first and the last unit of each part exist, as the parts are not empty.
        let start_of = |at: usize| all.get(at).map(|unit| unit.range.start());
        let end = all.last()?.range.end();
        let mut content = margin_end(&all, open, close);
        let is_margin =
            |unit: &Unit| matches!(unit.value, UnitValue::Character(c) if c == '*' || is_blank(c));
        let ends_in_margin = readings.has(Reading::LastMargin);
        if ends_in_margin && content > open && all.get(content..close)?.iter().all(is_margin) {
            content = close;
        }
        let mut frame = vec![(
            PieceKind::Open,
            TextRange::new(range.start(), start_of(open)?)?,
        )];
        // White space and asterisks between that mark and the content, if there are asterisks.
        if content > open {
            let margin = TextRange::new(start_of(open)?, start_of(content)?)?;
            frame.push((PieceKind::Margin, margin));
        }
        let mut items = items(&all, content, close);
        if ends_in_margin {
            strip_last_line(&mut items);
            strip_blank_lines(&mut items);
        }
        if readings.has(Reading::SharedIndentation) {
            strip_indentation(&mut items, content > open);
        }
        Some(Self {
            open: frame,
            items,
            line_markers: Vec::new(),
            close: Some(TextRange::new(start_of(close)?, end)?),
        })
    }

    /// Cuts the Markdown comment whose lines are at `lines`, each from its `///` to its end, or gives
    /// `None` when they are not the lines of one comment.
    pub(crate) fn markdown(text: &SourceText, lines: &[TextRange]) -> Option<Self> {
        let mut line_markers = Vec::with_capacity(lines.len());
        let mut contents = Vec::with_capacity(lines.len());
        let mut last_end = None;
        for &line in lines {
            if let Some(end) = last_end {
                let between = units(text, TextRange::new(end, line.start())?)?;
                if !is_line_end_and_blanks(between) {
                    return None;
                }
            }
            last_end = Some(line.end());
            let mut units: Vec<Unit> = units(text, line)?.collect();
            let is_marker = |unit: &Unit| unit.is('/');
            let marker = units
                .get(..3)
                .filter(|marker| marker.iter().all(is_marker))?;
            line_markers.push(TextRange::new(line.start(), marker.last()?.range.end())?);
            units.drain(..3);
            if units.iter().any(|unit| unit.is('\n') || unit.is('\r')) {
                return None;
            }
            contents.push(units);
        }

        let indentation =
            |line: &Vec<Unit>| line.iter().position(|unit| !is_indentation(value(unit)));
        let shared = contents.iter().filter_map(indentation).min().unwrap_or(0);
        let mut open = vec![(PieceKind::LineMarker, *line_markers.first()?)];
        let mut items = Vec::new();
        for (index, line) in contents.iter().enumerate() {
            let marker = *line_markers.get(index)?;
            let margin = line.iter().take_while(|unit| is_indentation(value(unit)));
            let margin = margin.take(shared).count();
            let margin_end = match margin.checked_sub(1).and_then(|last| line.get(last)) {
                Some(last) => last.range.end(),
                None => marker.end(),
            };
            if let Some(before) = index.checked_sub(1).and_then(|before| lines.get(before)) {
                let gap = TextRange::new(before.end(), marker.start())?;
                let line_end = units(text, gap)?.take_while(|unit| !is_blank(value(unit)));
                items.push(Item {
                    value: '\n',
                    start: gap.start(),
                    margin: line_end.last()?.range.end(),
                    end: margin_end,
                });
            } else if margin > 0 {
                open.push((PieceKind::Margin, TextRange::new(marker.end(), margin_end)?));
            }
            items.extend(line.iter().skip(margin).map(|unit| Item {
                value: value(unit),
                start: unit.range.start(),
                margin: unit.range.end(),
                end: unit.range.end(),
            }));
        }
        Some(Self {
            open,
            items,
            line_markers,
            close: None,
        })
    }
}

/// The character that a unit is. A surrogate without a partner is the replacement character.
fn value(unit: &Unit) -> char {
    match unit.value {
        UnitValue::Character(value) => value,
        UnitValue::Surrogate(_) => char::REPLACEMENT_CHARACTER,
    }
}

/// Whether there is one line terminator and then only blanks.
fn is_line_end_and_blanks(units: impl Iterator<Item = Unit>) -> bool {
    let mut units = units.peekable();
    let is_line_end = match units.next() {
        Some(first) if first.is('\r') => {
            units.next_if(|next| next.is('\n'));
            true
        }
        first => first.is_some_and(|first| first.is('\n')),
    };
    is_line_end && units.all(|unit| is_blank(value(&unit)))
}

/// The content of the units from `at` to `close`.
fn items(all: &[Unit], mut at: usize, close: usize) -> Vec<Item> {
    let mut items = Vec::with_capacity(close - at);
    while at < close
        && let Some(unit) = all.get(at)
    {
        at += 1;
        let start = unit.range.start();
        let mut margin = unit.range.end();
        let mut end = margin;
        let value = match unit.value {
            UnitValue::Character(value @ ('\n' | '\r')) => {
                let next = all.get(at).filter(|_| at < close);
                if value == '\r'
                    && let Some(next) = next.filter(|next| next.is('\n'))
                {
                    margin = next.range.end();
                    at += 1;
                }
                end = margin;
                let after = margin_end(all, at, close);
                if after > at
                    && let Some(last) = all.get(after - 1)
                {
                    end = last.range.end();
                    at = after;
                }
                '\n'
            }
            _ => value(unit),
        };
        items.push(Item {
            value,
            start,
            margin,
            end,
        });
    }
    items
}

/// Puts what is on the line of the `*/` into its margin, when it is asterisks and white space.
fn strip_last_line(items: &mut Vec<Item>) {
    let Some(line_end) = items.iter().rposition(|item| item.value == '\n') else {
        return;
    };
    let last = items.get(line_end + 1..).unwrap_or_default();
    let is_margin = last.iter().any(|item| item.value == '*')
        && last
            .iter()
            .all(|item| item.value == '*' || is_blank(item.value));
    if is_margin && let Some(end) = last.last().map(|item| item.end) {
        items.truncate(line_end + 1);
        if let Some(line_end) = items.last_mut() {
            line_end.end = end;
        }
    }
}

/// Puts white space into the margin when it is all that a line has, with no asterisk before it. On
/// the line of the `*/` it stays content.
fn strip_blank_lines(items: &mut Vec<Item>) {
    let mut kept: Vec<Item> = Vec::with_capacity(items.len());
    let mut rest = items.as_slice();
    while let Some((item, after)) = rest.split_first() {
        let mut item = *item;
        rest = after;
        if item.value == '\n' && item.margin == item.end {
            let blank = rest.iter().take_while(|next| is_blank(next.value)).count();
            let (line, after) = rest.split_at(blank);
            if let Some(last) = line.last()
                && after.first().is_some_and(|next| next.value == '\n')
            {
                item.end = last.end;
                rest = after;
            }
        }
        kept.push(item);
    }
    *items = kept;
}

/// Puts the white space that every line starts with into the margins. A line that is all white space
/// does not count, and loses as much of it as it has. The first line starts after its blanks, unless
/// asterisks are before them, and what it loses becomes blanks, which are no content at the start of
/// a comment.
fn strip_indentation(items: &mut Vec<Item>, is_after_asterisks: bool) {
    let is_line_end = |item: &Item| item.value == '\n';
    let blanks = items.iter().take_while(|item| is_blank(item.value));
    let blanks = if is_after_asterisks {
        0
    } else {
        blanks.count()
    };
    let lines = items.get(blanks..).unwrap_or_default().split(is_line_end);
    let indentations =
        lines.filter_map(|line| line.iter().position(|item| !is_indentation(item.value)));
    let shared = indentations.min().unwrap_or(0);

    let first_line = items.iter_mut().skip(blanks).take(shared);
    for item in first_line.take_while(|item| !is_line_end(item)) {
        item.value = ' ';
    }
    // How many more items of the line are margin.
    let mut left = 0;
    let mut kept: Vec<Item> = Vec::with_capacity(items.len());
    for item in items.drain(..) {
        if is_line_end(&item) {
            left = shared;
        } else if left > 0
            && let Some(line_end) = kept.last_mut()
        {
            left -= 1;
            line_end.end = item.end;
            continue;
        }
        kept.push(item);
    }
    *items = kept;
}

/// Whether the JDK takes a character for indentation: the white space of `Character.isWhitespace`.
fn is_indentation(character: char) -> bool {
    match character {
        '\u{1C}'..='\u{1F}' => true,
        '\u{85}' | '\u{A0}' | '\u{2007}' | '\u{202F}' => false,
        value => value.is_whitespace(),
    }
}

/// Where the margin ends that starts at `at`: after white space and at least one asterisk. White
/// space with no asterisk after it is content, as the JDK has it.
fn margin_end(all: &[Unit], at: usize, close: usize) -> usize {
    let skip = |from: usize, wanted: fn(char) -> bool| {
        let rest = all.get(from..close).unwrap_or_default();
        let count = rest.iter().take_while(
            |unit| matches!(unit.value, UnitValue::Character(character) if wanted(character)),
        );
        from + count.count()
    };
    let asterisks = skip(at, is_blank);
    let end = skip(asterisks, |character| character == '*');
    if end > asterisks { end } else { at }
}

#[cfg(test)]
mod tests {
    use ferrocup_java_version::JavaVersion;

    use super::*;

    /// What the JDK of version 25 gave for the text of each comment, and that of 27 too. Its text
    /// leaves out the white space at the ends of the comment.
    #[test]
    fn the_white_space_that_all_lines_start_with_is_margin() {
        for (comment, expected) in [
            ("/**\n *   a\n *     b\n *    c */", "\na\n  b\n c "),
            ("/** a\n *     b\n *   c*/", " a\n     b\n   c"),
            ("/** \n *\n *   a\n *     b */", " \n\na\n  b "),
            ("/**\n *   a\n *\n * \n *     b\n */", "\na\n\n\n  b\n"),
            ("/**\n *  a\n *      \n *    b*/", "\na\n    \n  b"),
            ("/**\n   a\n     b\n   c\n*/", "\na\n  b\nc\n"),
            ("/**\n *\ta\n *    b\n */", "\na\n   b\n"),
            ("/**\n *a\n *   b\n */", "\na\n   b\n "),
            ("/**\n *   a\n * @foo b\n */", "\n  a\n@foo b\n"),
            ("/** *\n *    a\n *     b*/", "\na\n b"),
            ("/**\r\n *   a  \r\n *     b\r\n */", "\na  \n  b\n"),
            ("/**\n *\\u0020\\u0020a\n *    b*/", "\na\n  b"),
            ("/**\n * \u{1F}a\n *    b*/", "\na\n  b"),
            ("/**\n * \u{2028}a\n *    b*/", "\na\n  b"),
            ("/** \u{2003}a\n *  \u{2003}b*/", "  a\n \u{2003}b"),
            ("/** \u{2003}\u{2003}a\n * b*/", "  \u{2003}a\nb"),
            ("/** \u{2003}a\n *b*/", " \u{2003}a\nb"),
            ("/** a\n    \n *    \n   b*/", " a\n\n    \n   b"),
            ("/** a\n * * */", " a\n"),
            ("/** * * */", ""),
            ("/** * a\n *   b\n * c*/", " a\n  b\nc"),
            ("/** *  a\n *  b\n *   c*/", "  a\nb\n c"),
            ("/** ** a\n *  b*/", " a\n b"),
            ("/** *a\n *  b*/", "a\n  b"),
            ("/***  a\n *  b*/", "  a\n  b"),
            ("/**\n * \u{A0}a\n *    b*/", "\n\u{A0}a\n   b"),
            ("/**\n * \u{2007}a\n *    b*/", "\n\u{2007}a\n   b"),
        ] {
            let text = SourceText::from_string(comment.to_owned()).expect("a test is a text");
            let end = Offset::from_usize(comment.len()).expect("a test is small");
            let range = TextRange::new(Offset::new(0), end).expect("it starts before it ends");
            let content = Content::traditional(&text, range, Readings::new(JavaVersion::JAVA_25))
                .expect("it is a comment");
            let values: String = content.items.iter().map(|item| item.value).collect();
            assert_eq!(values, expected, "{comment:?}");
        }
    }
}
