//! Long strings: a literal, or neighbours joined by `+`, cut again so that each piece fits on its line.
//!
//! `docs/design/format-style.md` has the rules, under "Reflowing long strings".

use std::ops::Range;

use ferrocup_java_lexer::{Unit, UnitValue, units};
use ferrocup_text::{Offset, SourceText, TextRange, text_width};

/// The width of the ` + ` between two pieces on one line.
const BETWEEN: u64 = 3;

/// How often pieces are cut again at most. Each time but the last moves a word down.
const CUTS: usize = 8;

/// The width of a content that is too little for a piece of its own, but for the end of a line in it.
const LITTLE: u64 = 4;

/// Neighbouring string literals of a chain of `+`, or one that is in none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Strings {
    /// The token of the first literal, which names these.
    first: u32,
    /// The literals as they are written.
    pieces: Vec<String>,
    /// What is between the quotes of all the literals.
    content: String,
    /// The parts of the content that stay whole, in order.
    parts: Vec<Part>,
}

/// A part of the content.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    range: Range<usize>,
    width: u64,
    start: PartStart,
}

/// What the start of a part is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PartStart {
    /// The start of a piece, whatever fits.
    Piece,
    /// A place to cut at.
    Cut,
    /// Both the start of a literal and a place to cut at.
    LiteralCut,
    /// The start of a literal whose first word stays with the one before it, while the two fit on a line
    /// together.
    Literal,
}

/// A character of a literal, or one escape sequence (JLS 3.10.7).
struct Item {
    range: Range<usize>,
    kind: ItemKind,
    /// Whether a digit after it would be read as a part of it.
    takes_digit: bool,
    /// The half of a surrogate pair that it is, which is written as a Unicode escape.
    surrogate: Option<u16>,
    /// Whether it is the first half of such a pair, or an escaped backslash with nothing but such ones
    /// between that and it. No literal starts or ends between it and a backslash, unless one does in the
    /// file: [`can_join`] says why.
    is_after_half: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ItemKind {
    WhiteSpace,
    /// A line feed or a carriage return.
    LineEnd,
    Other,
}

impl Strings {
    /// The literals with these ranges in `text`, the first of which is the token `first`.
    pub(crate) fn new(text: &SourceText, first: u32, literals: &[TextRange]) -> Option<Self> {
        let mut strings = Self {
            first,
            pieces: Vec::new(),
            content: String::new(),
            parts: Vec::new(),
        };
        let mut before = None;
        let mut is_after_empty = false;
        // Whether the content ends in an odd number of backslashes that are written as such.
        let mut is_odd = false;
        for literal in literals {
            let source = text.as_str().get(literal.to_usize())?;
            strings.pieces.push(source.to_owned());
            let units: Vec<_> = units(text, *literal)?.collect();
            // Each quote can be written as a Unicode escape.
            let [_, inside @ .., _] = units.as_slice() else {
                return None;
            };
            let mut start = if can_join(before.as_ref(), is_odd, &strings.content, text, inside) {
                PartStart::Literal
            } else {
                PartStart::Piece
            };
            let items = items(inside);
            // A literal that has a place to cut at in it, or ends a line, gives its first word to the
            // one before it. One that starts with white space, or has no such place, starts anew.
            let has_place = items.iter().any(|item| item.kind != ItemKind::Other);
            let starts_anew = !has_place
                || is_after_empty
                || items
                    .first()
                    .is_some_and(|first| first.kind == ItemKind::WhiteSpace);
            if start == PartStart::Literal && starts_anew {
                start = PartStart::LiteralCut;
            }
            is_after_empty = items.is_empty();
            for (index, item) in items.into_iter().enumerate() {
                let source = text.as_str().get(item.range.clone())?;
                if index > 0 {
                    start = PartStart::Cut;
                }
                strings.add(source, &item, before.as_ref(), start);
                let backslashes = source.len() - source.trim_end_matches('\\').len();
                is_odd = (backslashes % 2 == 1) != (is_odd && backslashes == source.len());
                before = Some(item);
            }
        }
        Some(strings)
    }

    /// Adds an item to the content, whose start is `start` when nothing else says what it is.
    fn add(&mut self, source: &str, item: &Item, before: Option<&Item>, start: PartStart) {
        let from = self.content.len();
        self.content.push_str(source);
        let range = from..self.content.len();
        let width = text_width(source) as u64;
        // The ends of lines that are in a row stay together, but not those of two literals.
        let ends_line = before.is_some_and(|before| before.kind == ItemKind::LineEnd)
            && (item.kind != ItemKind::LineEnd || start != PartStart::Cut);
        let start = if ends_line { PartStart::Piece } else { start };
        match self.parts.last_mut() {
            Some(part) if start == PartStart::Cut && item.kind != ItemKind::WhiteSpace => {
                part.range.end = range.end;
                part.width += width;
            }
            _ => self.parts.push(Part {
                range,
                width,
                start,
            }),
        }
    }

    /// The token of the first literal.
    pub(crate) fn first(&self) -> u32 {
        self.first
    }

    /// The literals, as they are written.
    pub(crate) fn pieces(&self) -> &[String] {
        &self.pieces
    }

    /// Takes other pieces of the same content for the ones that the file has.
    pub(crate) fn set_pieces(&mut self, pieces: Vec<String>) {
        self.pieces = pieces;
    }

    /// Whether cutting these again can give anything else.
    pub(crate) fn can_change(&self) -> bool {
        self.pieces.len() > 1 || self.parts.len() > 1
    }

    /// The width of the content in one literal.
    pub(crate) fn joined_width(&self) -> u64 {
        2 + text_width(&self.content) as u64
    }

    /// The width of a piece up to the first place to cut at, or `None` when there is no such place. It is
    /// the same however the content is cut now.
    pub(crate) fn width_to_a_cut(&self) -> Option<u64> {
        let is_place = |part: &Part| part.start != PartStart::Literal;
        let place = self.parts.iter().skip(1).position(is_place)?;
        let widths = self.parts.iter().take(place + 1).map(|part| part.width);
        Some(2 + widths.sum::<u64>())
    }

    /// The width on one line.
    pub(crate) fn width(&self) -> u64 {
        width_of(&self.pieces)
    }

    /// The pieces that the content is cut into, or `None` when each literal fits on a line of its own as
    /// it is. The first starts at the column `first` and the others at `later`, and `after` is the width
    /// of the code that follows the last on its line.
    ///
    /// Each piece is as long as fits. One that does not fit has no place to cut at after its first few
    /// characters.
    ///
    /// A run that leaves a line too long is cut again the next time, and by then other literals meet.
    /// So the pieces are cut again here until they stay as they are.
    pub(crate) fn cut(
        &self,
        first: u64,
        later: u64,
        after: u64,
        line_width: u64,
    ) -> Option<Vec<String>> {
        let mut pieces = self.cut_once(first, later, after, line_width)?;
        for _ in 0..CUTS {
            let again = Strings::of_pieces(&pieces)
                .and_then(|strings| strings.cut_once(first, later, after, line_width));
            match again {
                Some(again) if again != pieces => pieces = again,
                _ => break,
            }
        }
        Some(pieces)
    }

    /// The literals that pieces are read as, once they are written.
    fn of_pieces(pieces: &[String]) -> Option<Self> {
        let mut source = String::new();
        let mut literals = Vec::new();
        for piece in pieces {
            let start = Offset::from_usize(source.len())?;
            source.push_str(piece);
            let end = Offset::from_usize(source.len())?;
            literals.push(TextRange::new(start, end)?);
            source.push('+');
        }
        Self::new(&SourceText::from_string(source).ok()?, 0, &literals)
    }

    /// The same for the literals as they are.
    fn cut_once(&self, first: u64, later: u64, after: u64, line_width: u64) -> Option<Vec<String>> {
        let last = self.pieces.len().saturating_sub(1);
        let fits = |(index, piece): (usize, &String)| {
            let start = if index == 0 { first } else { later };
            let after = if index == last { after } else { 0 };
            start + text_width(piece) as u64 + after <= line_width
        };
        if self.pieces.iter().enumerate().all(fits) {
            return None;
        }
        let mut pieces = Vec::new();
        let mut rest = self.parts.as_slice();
        let mut start = first;
        while !rest.is_empty() {
            // The two quotes.
            let room = line_width.saturating_sub(start + 2);
            let mut count = count_that_fits(rest, room);
            if count == rest.len() {
                count = count_that_fits(rest, room.saturating_sub(after));
            }
            let (piece, others) = rest.split_at(count);
            if let [first, ..] = piece
                && let [.., last] = piece
            {
                let content = self.content.get(first.range.start..last.range.end);
                pieces.push(format!("\"{}\"", content.unwrap_or_default()));
            }
            rest = others;
            start = later;
        }
        Some(pieces)
    }
}

/// The width of literals on one line.
pub(crate) fn width_of(pieces: &[String]) -> u64 {
    let widths: u64 = pieces.iter().map(|piece| text_width(piece) as u64).sum();
    widths + BETWEEN * (pieces.len() as u64).saturating_sub(1)
}

/// How many of the parts go into a piece whose content can be `room` wide. It is one or more. What is too
/// little for a piece takes the next part with it, as in google-java-format.
fn count_that_fits(parts: &[Part], room: u64) -> usize {
    let mut width = 0;
    // How many there are up to the last place to cut at that leaves more than a little.
    let mut count = 0;
    for (index, part) in parts.iter().enumerate() {
        let is_little = width <= LITTLE;
        width += part.width;
        match part.start {
            _ if index == 0 => {}
            PartStart::Piece => return index,
            PartStart::Cut | PartStart::LiteralCut => {
                if width > room && (!is_little || part.start == PartStart::LiteralCut) {
                    return index;
                }
                if !is_little {
                    count = index;
                }
            }
            PartStart::Literal if width > room => {
                // The word before goes to the next line with this one only when the two fit there.
                // Else a second run, which sees them as two literals, would bring it back.
                let both = parts.get(count..=index).unwrap_or_default();
                let fits = both.iter().map(|part| part.width).sum::<u64>() <= room;
                return if count == 0 || !fits { index } else { count };
            }
            PartStart::Literal => {}
        }
    }
    parts.len()
}

/// Whether a literal can be joined to the content before it, so that both are read as they are now. `last`
/// is the last item of that, and `is_odd` whether it ends in an odd number of backslashes.
///
/// An octal escape would take the digit after it (JLS 3.10.7). A backslash and a `u` could be a Unicode
/// escape, and one that is right after another backslash is none (JLS 3.3). Two halves of a character
/// stay as they are, so that no cut has to know of them. After the first half of one, and any
/// escaped backslashes that follow it, javac 17 to 27 were seen to read two backslashes and a `u` as a
/// Unicode escape, so no backslash is joined to that.
fn can_join(
    last: Option<&Item>,
    is_odd: bool,
    content: &str,
    text: &SourceText,
    literal: &[Unit],
) -> bool {
    let (Some(last), Some(first)) = (last, literal.first()) else {
        return true;
    };
    let source = text.as_str().get(first.range.to_usize());
    let source = source.unwrap_or_default();
    let ends_in_backslash = last_is_backslash(content);
    !(last.takes_digit && ('0'..='7').any(|digit| first.is(digit))
        || last.surrogate.is_some() && matches!(first.value, UnitValue::Surrogate(_))
        || last.is_after_half && source.starts_with('\\')
        || ends_in_backslash && source.starts_with('u')
        || is_odd && source.starts_with('\\'))
}

/// Whether the content ends in a backslash, which can be a Unicode escape.
fn last_is_backslash(content: &str) -> bool {
    content.ends_with('\\')
        || content
            .get(content.len().saturating_sub(4)..)
            .is_some_and(|digits| digits.eq_ignore_ascii_case("005c"))
}

/// The characters and the escape sequences of a literal. One with a part that is a Unicode escape is no
/// place to cut at, as in google-java-format.
fn items(units: &[Unit]) -> Vec<Item> {
    let mut items = Vec::new();
    let mut rest = units;
    let is_digit = |unit: &Unit, most: char| ('0'..=most).any(|digit| unit.is(digit));
    while let Some(first) = rest.first() {
        let is_after_half = items.last().is_some_and(|item: &Item| item.is_after_half);
        let mut len = 1;
        let mut takes_digit = false;
        let mut kind = match first.value {
            UnitValue::Character(first_of) if first_of.is_whitespace() && !first.is_escape => {
                ItemKind::WhiteSpace
            }
            _ => ItemKind::Other,
        };
        if first.is('\\')
            && let Some(second) = rest.get(1)
        {
            len = 2;
            if is_digit(second, '7') {
                let most = if is_digit(second, '3') { 3 } else { 2 };
                let digits = rest.iter().skip(1).take(most);
                let digits = digits.take_while(|unit| is_digit(unit, '7')).count();
                len = 1 + digits;
                takes_digit = digits < most;
            } else if !first.is_escape && !second.is_escape {
                if second.is('t') && !is_after_half {
                    kind = ItemKind::WhiteSpace;
                } else if second.is('n') || second.is('r') {
                    kind = ItemKind::LineEnd;
                }
            }
        }
        let (item, after) = rest.split_at(len);
        let is_first_half = matches!(first.value, UnitValue::Surrogate(0xD800..0xDC00));
        let is_backslash = len == 2 && item.iter().all(|unit| unit.is('\\'));
        let end = item.last().unwrap_or(first).range.to_usize().end;
        items.push(Item {
            range: first.range.to_usize().start..end,
            kind,
            takes_digit,
            is_after_half: is_first_half || (is_after_half && is_backslash),
            surrogate: match first.value {
                UnitValue::Surrogate(half) => Some(half),
                UnitValue::Character(_) => None,
            },
        });
        rest = after;
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pieces that literals are cut into, when each line has `room` columns for one and `after` are
    /// needed after the last. A `§` stands for a backslash and a `u`, so that no Unicode escape is
    /// written here.
    fn cut(literals: &[&str], room: u64, after: u64) -> Option<Vec<String>> {
        let literals = literals
            .iter()
            .map(|text| format!("\"{}\"", text.replace('§', "\\u")));
        let mut source = String::new();
        let mut ranges = Vec::new();
        for literal in literals {
            let start = source.len();
            source.push_str(&literal);
            let ends =
                [start, source.len()].map(|end| ferrocup_text::Offset::from_usize(end).unwrap());
            ranges.push(TextRange::new(ends[0], ends[1]).unwrap());
            source.push('+');
        }
        let source = SourceText::from_string(source).unwrap();
        let strings = Strings::new(&source, 0, &ranges).unwrap();
        let pieces = strings.cut(0, 0, after, room)?;
        let inside = |piece: &String| {
            let inside = piece.strip_prefix('"').unwrap().strip_suffix('"').unwrap();
            inside.replace("\\u", "§")
        };
        Some(pieces.iter().map(inside).collect())
    }

    #[test]
    fn a_string_is_cut_before_white_space_and_after_the_end_of_a_line() {
        for (literal, pieces) in [
            ("aaaaaa bbb ccc ddd", &["aaaaaa", " bbb ccc", " ddd"][..]),
            ("aaaaaa   bbbbbb", &["aaaaaa  ", " bbbbbb"]),
            ("aaaaaa\\tbbbbbb", &["aaaaaa", "\\tbbbbbb"]),
            ("aaaaaa\u{3000}bbbbbb", &["aaaaaa", "\u{3000}bbbbbb"]),
            ("a\\nb\\nccccccc", &["a\\n", "b\\n", "ccccccc"]),
            ("a\\r\\n\\nb\\r c", &["a\\r\\n\\n", "b\\r", " c"]),
            // An escape is not cut, and a backslash that is the end of one starts no other.
            ("aaaaaaaaaaa\\\\nb c", &["aaaaaaaaaaa\\\\nb", " c"]),
            ("aaaaaaaaaaaaa,bb", &["aaaaaaaaaaaaa,bb"]),
            // White space that is a Unicode escape, and an escape sequence with one in it, are no place.
            ("aaaaaaa§0020bbbbbbb", &["aaaaaaa§0020bbbbbbb"]),
            ("aaaaaaa§005cnbbbbbbb", &["aaaaaaa§005cnbbbbbbb"]),
            ("aaaaaaaaaaaaa\\12bb", &["aaaaaaaaaaaaa\\12bb"]),
            ("aaaaaaa§d83d\\tbbb", &["aaaaaaa§d83d\\tbbb"]),
        ] {
            assert_eq!(cut(&[literal], 10, 0).unwrap(), pieces, "{literal}");
        }
    }

    #[test]
    fn a_few_characters_are_no_piece_unless_a_line_ends_there() {
        assert_eq!(cut(&["abcd eeeeeeee"], 10, 0).unwrap(), ["abcd eeeeeeee"]);
        assert_eq!(
            cut(&["abcde ffffffff"], 10, 0).unwrap(),
            ["abcde", " ffffffff"]
        );
        assert_eq!(
            cut(&["a\\nbbbbbbbbb"], 10, 0).unwrap(),
            ["a\\n", "bbbbbbbbb"]
        );
    }

    #[test]
    fn the_last_piece_leaves_room_for_what_follows() {
        assert_eq!(cut(&["aaaa bbb"], 10, 0), None);
        assert_eq!(cut(&["aaaaa bb"], 10, 1).unwrap(), ["aaaaa", " bb"]);
        // The one before the last does not need any.
        assert_eq!(cut(&["aaaaa bb cc"], 10, 2).unwrap(), ["aaaaa bb", " cc"]);
    }

    #[test]
    fn literals_that_each_fit_stay_and_the_others_are_filled_again() {
        assert_eq!(cut(&["a b", "c d"], 10, 0), None);
        let pieces = cut(&["a b ", "c d ", "eeeeee ffffff"], 10, 0);
        assert_eq!(pieces.unwrap(), ["a b c d", " eeeeee", " ffffff"]);
        assert_eq!(cut(&["", "aaaaaaaaa", ""], 10, 0).unwrap(), ["aaaaaaaaa"]);
    }

    #[test]
    fn literals_that_are_too_long_together_and_have_no_place_to_cut_at_stay_apart() {
        for (literals, pieces) in [
            (
                &["aaaaaa", "bbbbbb", "ccccccccc dd"][..],
                &["aaaaaa", "bbbbbb", "ccccccccc", " dd"][..],
            ),
            (&["aaaa", "bbbb", "ccccccccc"], &["aaaabbbb", "ccccccccc"]),
            (&["aaaaa b", "ccccc ddd"], &["aaaaa", " bccccc", " ddd"]),
            (&["ab c", "ddddddddd"], &["ab c", "ddddddddd"]),
            (
                &["abc", " ddddddd", " eeeeeeeee"],
                &["abc", " ddddddd", " eeeeeeeee"],
            ),
        ] {
            assert_eq!(cut(literals, 10, 0).unwrap(), pieces, "{literals:?}");
        }
    }

    #[test]
    fn literals_that_would_be_read_as_something_else_together_are_not_joined() {
        for (first, second, is_joined) in [
            ("aaaaaaa\\1", "2", false),
            ("aaaaaaa\\37", "7", false),
            ("aaaaaaa\\1", "§0032", false),
            ("aaaaaaa\\47", "1", true),
            ("aaaaaaa\\377", "7", true),
            ("aaaaaaa\\1", "8", true),
            ("aaaaaaa\\\\1", "2", true),
            ("aaaaaaa\\\\", "u0041", false),
            ("aaaaaaa§005c§005c", "u0041", false),
            ("aaaaaaa\\\\", "§0041", true),
            ("aaaaaaa§005c\\", "§0041", false),
            ("aaaaaaa§005c\\", "\\n", false),
            ("aaaaaaa\\\\", "\\n", true),
            ("aaaaaaa§d83d", "§de00", false),
            ("aaaaaaa§d83d", "\\\\u0074", false),
            ("aaaaaaa§d83d§de00", "\\\\u0074", true),
            ("aaaaaaa§d83d\\\\", "\\\\u0074", false),
            ("aaaaaaa§d83d\\\\§005c\\", "\\n", false),
            ("aaaaaaa§d83d\\\\a", "\\\\u0074", true),
            ("aaaaaaa§005c\\\\\\", "\\n", false),
            ("aaaaaaaaa", "u0041", true),
        ] {
            let joined = [first, second].concat();
            let expected = if is_joined {
                vec![joined]
            } else {
                vec![first.to_owned(), second.to_owned()]
            };
            // Two backslashes and a `u` come back from `cut` with the sign in them too.
            let expected: Vec<_> = expected
                .iter()
                .map(|text| text.replace("\\u", "§"))
                .collect();
            // The first makes the others be cut again, and a line ends after it.
            let pieces = cut(
                &["aaaaaaa bbbbbbbbbbbbbbbbbbbbbbbb\\n", first, second],
                30,
                0,
            )
            .unwrap();
            assert_eq!(pieces[2..], expected, "{first} and {second}");
        }
    }
}
