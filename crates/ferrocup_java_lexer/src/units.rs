//! The one reader of the text: characters, with Unicode escapes translated (JLS 3.3).

use std::iter::FusedIterator;

use ferrocup_text::{Offset, SourceText, TextRange};

/// One character of a text after Unicode escapes are translated, and the bytes it was written as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unit {
    /// What the unit is.
    pub value: UnitValue,
    /// The bytes it was written as: all of the escape, or of both escapes of a surrogate pair.
    pub range: TextRange,
    /// Whether it was written as a Unicode escape.
    pub is_escape: bool,
    /// Where the malformed escape ends that this unit starts, when it is the backslash of one.
    pub(crate) malformed_end: Option<usize>,
}

/// What a [`Unit`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitValue {
    /// A character. One outside the Basic Multilingual Plane is one unit, also when it is written
    /// as two escapes, a high surrogate and then a low one.
    Character(char),
    /// A surrogate that was written as an escape and has no partner. It is not a character.
    Surrogate(u16),
}

impl Unit {
    /// Whether the unit is `character`, however it is written.
    pub fn is(self, character: char) -> bool {
        self.value == UnitValue::Character(character)
    }

    /// Whether the unit is a line terminator, or the first of the two that are one (JLS 3.4).
    pub(crate) fn is_line_terminator(self) -> bool {
        self.is('\n') || self.is('\r')
    }

    /// Whether the unit is a backslash that starts an escape sequence in a literal (JLS 3.10.7).
    /// The one of a malformed Unicode escape does not: it has its error, and is read as itself.
    pub(crate) fn starts_escape_sequence(self) -> bool {
        self.is('\\') && self.malformed_end.is_none()
    }
}

/// The units of `range` in `text`, in order, or `None` when the range goes past the end of the text
/// or cuts a character.
///
/// What comes before the range counts for whether a backslash in it starts an escape. An escape
/// that the range cuts is read as the characters it is written with. A malformed escape is read that
/// way too: [`lex`](crate::lex) reports it.
pub fn units(text: &SourceText, range: TextRange) -> Option<Units<'_>> {
    let range = range.to_usize();
    let text = text.as_str().get(..range.end)?;
    let before = text.get(..range.start)?;
    // Only an odd run of backslashes just before the range can keep one in it from starting an
    // escape, so it is enough to read that run.
    let mut cursor = Cursor::new(before);
    cursor.at = start_of_backslashes(before);
    while cursor.bump().is_some() {}
    cursor.text = text;
    Some(Units { cursor })
}

/// The iterator that [`units`] gives.
#[derive(Clone, Debug)]
pub struct Units<'a> {
    cursor: Cursor<'a>,
}

impl Iterator for Units<'_> {
    type Item = Unit;

    fn next(&mut self) -> Option<Unit> {
        self.cursor.bump()
    }
}

impl FusedIterator for Units<'_> {}

/// Where the run of backslashes at the end of `text` starts, counting one that is written as an
/// escape.
fn start_of_backslashes(text: &str) -> usize {
    let mut rest = text;
    loop {
        if let Some(shorter) = rest.strip_suffix('\\') {
            rest = shorter;
        } else if let Some(shorter) = strip_escaped_backslash(rest) {
            rest = shorter;
        } else {
            return rest.len();
        }
    }
}

/// `text` without the Unicode escape of a backslash at its end, or `None` when it has none there.
fn strip_escaped_backslash(text: &str) -> Option<&str> {
    let digits = text.strip_suffix(['c', 'C'])?.strip_suffix("005")?;
    let before = digits.trim_end_matches('u');
    if before.len() == digits.len() {
        return None;
    }
    before.strip_suffix('\\')
}

/// The count of the bytes that a thread's cursors have read, for the tests that the lexer's work
/// grows with the text and no faster.
#[cfg(test)]
pub(crate) mod work {
    use std::cell::Cell;

    thread_local! {
        static BYTES: Cell<usize> = const { Cell::new(0) };
    }

    /// Counts `bytes` more.
    pub(crate) fn add(bytes: usize) {
        BYTES.set(BYTES.get() + bytes);
    }

    /// How many bytes `run` reads.
    pub(crate) fn of(run: impl FnOnce()) -> usize {
        let before = BYTES.get();
        run();
        BYTES.get() - before
    }
}

/// A place in a text, and what the units before it say about a backslash there.
///
/// It is small and is copied to look ahead.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cursor<'a> {
    text: &'a str,
    /// The offset of the next unit.
    at: usize,
    /// Whether the last unit was written as an escape.
    after_escape: bool,
    /// Whether the run of backslashes that ends at the last unit is odd.
    odd_backslashes: bool,
}

impl<'a> Cursor<'a> {
    /// A cursor at the start of `text`, before which there is nothing that counts.
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            text,
            at: 0,
            after_escape: false,
            odd_backslashes: false,
        }
    }

    /// The offset of the next unit, or the length of the text at its end.
    pub(crate) fn offset(&self) -> usize {
        self.at
    }

    /// The next unit, which the cursor does not move past.
    pub(crate) fn peek(&self) -> Option<Unit> {
        let mut ahead = *self;
        ahead.bump()
    }

    /// Moves past the next unit and gives it, or gives `None` at the end of the text.
    pub(crate) fn bump(&mut self) -> Option<Unit> {
        let start = self.at;
        // Most of a file is ASCII that is no backslash, which is the unit it is written as, whatever
        // is before it. It needs no decoding.
        if let Some(&byte) = self.text.as_bytes().get(start)
            && byte.is_ascii()
            && byte != b'\\'
        {
            self.at = start + 1;
            #[cfg(test)]
            work::add(1);
            self.after_escape = false;
            self.odd_backslashes = false;
            return Some(Unit {
                value: UnitValue::Character(char::from(byte)),
                range: range(start, start + 1),
                is_escape: false,
                malformed_end: None,
            });
        }
        let character = self.text.get(start..)?.chars().next()?;
        // JLS 3.3. A backslash may start an escape when the run of backslashes before it is even,
        // and a backslash that an escape made counts in that run. javac reads the escape after an
        // escape whatever the run is, at every version, and from Java 17 the section says so.
        let mut unit = Unit {
            value: UnitValue::Character(character),
            range: range(start, start + character.len_utf8()),
            is_escape: false,
            malformed_end: None,
        };
        if character == '\\' && (self.after_escape || !self.odd_backslashes) {
            match escape(self.text, start) {
                Escape::None => {}
                Escape::Malformed { end } => unit.malformed_end = Some(end),
                Escape::Unit { value, end } => {
                    let (value, end) = self.pair(value, end);
                    unit.value = value;
                    unit.range = range(start, end);
                    unit.is_escape = true;
                }
            }
        }
        self.at = unit.range.end().to_usize();
        #[cfg(test)]
        work::add(character.len_utf8());
        self.after_escape = unit.is_escape;
        self.odd_backslashes = unit.is('\\') && !self.odd_backslashes;
        Some(unit)
    }

    /// Moves past the ASCII characters that come next, are written as themselves, are no backslash
    /// and are kept by `keep`, and gives them.
    ///
    /// A byte that is ASCII and no backslash is the unit it is written as, whatever is before it.
    pub(crate) fn skip_plain(&mut self, keep: impl Fn(u8) -> bool) -> &'a str {
        let rest = self.text.get(self.at..).unwrap_or_default();
        let length = rest
            .bytes()
            .take_while(|&byte| byte.is_ascii() && byte != b'\\' && keep(byte))
            .count();
        #[cfg(test)]
        work::add(length + 1);
        if length > 0 {
            self.at += length;
            self.after_escape = false;
            self.odd_backslashes = false;
        }
        rest.get(..length).unwrap_or_default()
    }

    /// The next two characters as bytes, or `None` when a backslash, which may start an escape, is
    /// one of them. A byte is zero where the text has ended or the character is not ASCII, and so is
    /// the byte after that one.
    pub(crate) fn two_plain_bytes(&self) -> Option<[u8; 2]> {
        #[cfg(test)]
        work::add(2);
        let mut bytes = [0; 2];
        for (index, byte) in bytes.iter_mut().enumerate() {
            match self.text.as_bytes().get(self.at + index) {
                Some(b'\\') => return None,
                Some(next) if next.is_ascii() => *byte = *next,
                // Nothing after it can belong to a token that starts before it.
                _ => break,
            }
        }
        Some(bytes)
    }

    /// What the escape that ends at `end` makes, and where that ends: a character, or a surrogate.
    /// A high surrogate takes the escape right after it when that is a low one, because an escape
    /// makes one UTF-16 code unit, and a character outside the Basic Multilingual Plane needs two
    /// (JLS 3.1, 3.3).
    fn pair(&self, value: u16, end: usize) -> (UnitValue, usize) {
        if (0xD800..0xDC00).contains(&value)
            && let Escape::Unit {
                value: low,
                end: low_end,
            } = escape(self.text, end)
            && let Some(Ok(character)) = char::decode_utf16([value, low]).next()
        {
            return (UnitValue::Character(character), low_end);
        }
        let value = char::from_u32(u32::from(value))
            .map_or(UnitValue::Surrogate(value), UnitValue::Character);
        (value, end)
    }
}

/// What a backslash that may start an escape does start.
enum Escape {
    /// No escape: no `u` is after the backslash.
    None,
    /// An escape without its four hexadecimal digits. It ends after the digits that are there.
    Malformed { end: usize },
    /// One UTF-16 code unit.
    Unit { value: u16, end: usize },
}

/// Reads the escape at `start`: a backslash, one or more `u` and four hexadecimal digits
/// (JLS 3.3).
fn escape(text: &str, start: usize) -> Escape {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'\\') || bytes.get(start + 1) != Some(&b'u') {
        return Escape::None;
    }
    let mut end = start + 1;
    while bytes.get(end) == Some(&b'u') {
        end += 1;
    }
    let mut value = 0;
    for _ in 0..4 {
        let digit = bytes
            .get(end)
            .and_then(|&byte| char::from(byte).to_digit(16))
            .and_then(|digit| u16::try_from(digit).ok());
        let Some(digit) = digit else {
            #[cfg(test)]
            work::add(end + 1 - start);
            return Escape::Malformed { end };
        };
        value = value << 4 | digit;
        end += 1;
    }
    #[cfg(test)]
    work::add(end - start);
    Escape::Unit { value, end }
}

/// The range between two offsets into a [`SourceText`], whose every offset fits in a `u32`.
pub(crate) fn range(start: usize, end: usize) -> TextRange {
    let offset = |at| Offset::from_usize(at).unwrap_or(Offset::new(u32::MAX));
    TextRange::new(offset(start), offset(end)).unwrap_or(TextRange::empty(offset(start)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text in which `§` stands for a backslash and a `u`, so that no Unicode escape is written
    /// in this file.
    fn java(text: &str) -> SourceText {
        SourceText::from_string(text.replace('§', "\\u")).unwrap()
    }

    /// What each unit is: its character, or `?` for a surrogate, with a `*` when it was an escape. A
    /// backslash and a `u` that are no escape show as `§` too.
    fn show(units: impl Iterator<Item = Unit>) -> String {
        let mut shown = String::new();
        for unit in units {
            shown.push(match unit.value {
                UnitValue::Character(character) => character,
                UnitValue::Surrogate(_) => '?',
            });
            if unit.is_escape {
                shown.push('*');
            }
        }
        shown.replace("\\u", "§")
    }

    /// The units of a whole text.
    fn read(text: &str) -> String {
        let text = java(text);
        show(units(&text, range(0, text.as_str().len())).unwrap())
    }

    #[test]
    fn an_escape_is_one_unit_with_the_bytes_it_is_written_as() {
        let text = java("a§0062§uu0063é");
        let units: Vec<_> = units(&text, range(0, text.as_str().len()))
            .unwrap()
            .map(|unit| (unit.value, unit.range.to_string(), unit.is_escape))
            .collect();
        let expected = [
            ('a', "0..1", false),
            ('b', "1..7", true),
            ('c', "7..15", true),
            ('é', "15..17", false),
        ]
        .map(|(character, range, is_escape)| {
            (UnitValue::Character(character), range.to_owned(), is_escape)
        });
        assert_eq!(units, expected);
        assert_eq!(read("§00E9§00e9"), "é*é*");
    }

    /// The rows of the table in the design document, which javac 8, 11, 17, 21, 23, 25 and 27 were
    /// each seen to read so.
    #[test]
    fn a_backslash_starts_an_escape_after_an_even_run_or_after_an_escape() {
        let escaped = "§005c";
        let letter = "§0041";
        for (written, units) in [
            (["\\", letter, "", ""], r"\§0041"),
            (["\\", "\\", letter, ""], r"\\A*"),
            ([escaped, escaped, "", ""], r"\*\*"),
            ([escaped, letter, "", ""], r"\*A*"),
            ([escaped, "\\", letter, ""], r"\*\A*"),
            ([escaped, escaped, "\\", letter], r"\*\*\§0041"),
            (["\\", escaped, "", ""], r"\§005c"),
            (["\\", escaped, letter, ""], r"\§005cA*"),
            ([escaped, "u0041", "", ""], r"\*u0041"),
        ] {
            assert_eq!(read(&written.concat()), units, "{written:?}");
        }
    }

    #[test]
    fn any_other_character_ends_a_run_of_backslashes() {
        assert_eq!(read(r"\a§0041"), r"\aA*");
        assert_eq!(read(r"\§005c"), r"\§005c");
        assert_eq!(read(r"\§005c§0041"), r"\§005cA*");
    }

    /// JLS 3.1 and 3.3.
    #[test]
    fn two_escapes_that_make_a_surrogate_pair_are_one_unit() {
        let text = java("§D83D§uDE00");
        let units: Vec<_> = units(&text, range(0, 13)).unwrap().collect();
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].value, UnitValue::Character('😀'));
        assert_eq!(units[0].range, range(0, 13));
    }

    /// JLS 3.1 and 3.3.
    #[test]
    fn a_surrogate_with_no_partner_is_a_unit_that_is_no_character() {
        let text = java("§DE00§D83D");
        let units: Vec<_> = units(&text, range(0, 12)).unwrap().collect();
        assert_eq!(units[0].value, UnitValue::Surrogate(0xDE00));
        assert_eq!(units[1].value, UnitValue::Surrogate(0xD83D));
        assert_eq!(read("§D83D§0041"), "?*A*");
        assert_eq!(read("§D83D§D83D§DE00"), "?*😀*");
        assert_eq!(read("§D83D\\n"), "?*\\n");
        // The low half has to be written as an escape, and it cannot be written in another way.
        assert_eq!(read("§D83D§DE0"), "?*§DE0");
    }

    #[test]
    fn a_malformed_escape_is_read_as_it_is_written() {
        for text in ["§", "§004", "§§", "§00g1", "§ 0041"] {
            assert_eq!(read(text), text);
        }
        assert_eq!(read("§§0031"), "§1*");
        let ends = |text| {
            let text = java(text);
            Cursor::new(text.as_str()).bump().unwrap().malformed_end
        };
        assert_eq!(ends("§12;"), Some(4));
        assert_eq!(ends("§uu00g1"), Some(6));
        assert_eq!(ends("§"), Some(2));
        assert_eq!(ends("§0041"), None);
        assert_eq!(ends("\\n"), None);
    }

    #[test]
    fn what_is_before_a_range_counts_for_a_backslash_in_it() {
        let text = java("\\§0041 §005c\\§0041§005c§005c\\§0041");
        let from = |start| show(units(&text, range(start, text.as_str().len())).unwrap());
        assert_eq!(from(0), r"\§0041 \*\A*\*\*\§0041");
        // Each place that is between two units gives the rest of them.
        let all: Vec<_> = units(&text, range(0, text.as_str().len()))
            .unwrap()
            .collect();
        for (index, unit) in all.iter().enumerate() {
            let rest = units(
                &text,
                range(unit.range.start().to_usize(), text.as_str().len()),
            );
            assert_eq!(rest.unwrap().collect::<Vec<_>>(), all[index..], "{unit:?}");
        }
    }

    #[test]
    fn an_escape_that_a_range_cuts_is_read_as_it_is_written() {
        let text = java("a§0041b");
        let read = |start, end| show(units(&text, range(start, end)).unwrap());
        assert_eq!(read(1, 7), "A*");
        assert_eq!(read(1, 6), "§004");
        assert_eq!(read(2, 8), "u0041b");
        assert_eq!(read(3, 3), "");
        let pair = java("§D83D§DE00");
        assert_eq!(show(units(&pair, range(0, 6)).unwrap()), "?*");
    }

    #[test]
    fn a_range_that_is_not_one_of_the_text_has_no_units() {
        let text = java("é");
        assert!(units(&text, range(0, 3)).is_none());
        assert!(units(&text, range(0, 1)).is_none());
        assert!(units(&text, range(1, 2)).is_none());
        assert!(units(&text, range(2, 2)).is_some());
    }
}
