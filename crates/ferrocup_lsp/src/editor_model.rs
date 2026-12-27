//! A model of the text that an editor holds, against which the text that the server holds is
//! checked. Tests use it, and so does a fuzz target, which includes this file.
//!
//! It is written apart from `ferrocup_text`, from the specification of the protocol alone, and
//! shares nothing with it: it works on a list of characters, and walks it from the start for each
//! position. It uses nothing but the standard library.

use std::ops::Range;

/// What the `character` of a position counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Bytes,
    Utf16,
}

impl Unit {
    fn size(self, character: char) -> u32 {
        match (self, u32::from(character)) {
            (Self::Bytes, 0..=0x7F) | (Self::Utf16, 0..=0xFFFF) => 1,
            (Self::Bytes, 0x80..=0x7FF) | (Self::Utf16, _) => 2,
            (Self::Bytes, 0x800..=0xFFFF) => 3,
            (Self::Bytes, _) => 4,
        }
    }
}

/// A line and a `character`, as the protocol writes a position.
pub(crate) type Position = (u32, u32);

/// The text of one document in an editor.
#[derive(Clone, Debug)]
pub(crate) struct EditorModel {
    characters: Vec<char>,
    unit: Unit,
}

impl EditorModel {
    pub(crate) fn new(text: &str, unit: Unit) -> Self {
        Self {
            characters: text.chars().collect(),
            unit,
        }
    }

    pub(crate) fn text(&self) -> String {
        self.characters.iter().collect()
    }

    /// How many characters a line ending at `index` has, or 0 when there is none.
    fn line_ending(&self, index: usize) -> usize {
        match (self.characters.get(index), self.characters.get(index + 1)) {
            (Some('\r'), Some('\n')) => 2,
            (Some('\r' | '\n'), _) => 1,
            _ => 0,
        }
    }

    /// The index of the character that `position` is before, or `None` when it is inside one.
    fn find(&self, (line, character): Position) -> Option<usize> {
        let mut index = 0;
        let mut lines_left = line;
        while lines_left > 0 {
            if index == self.characters.len() {
                return Some(index);
            }
            let ending = self.line_ending(index);
            if ending > 0 {
                lines_left -= 1;
            }
            index += ending.max(1);
        }
        let mut units_left = character;
        while units_left > 0 {
            let Some(&next) = self.characters.get(index) else {
                break;
            };
            if self.line_ending(index) > 0 {
                break;
            }
            units_left = units_left.checked_sub(self.unit.size(next))?;
            index += 1;
        }
        Some(index)
    }

    /// The position before the character at `index`, or the end of the text when there is none.
    /// Between the two characters of one line ending there is no position, so it gives the one
    /// before them.
    pub(crate) fn position(&self, index: usize) -> Position {
        let (mut line, mut character) = (0, 0);
        let mut at = 0;
        while let Some(&next) = self.characters.get(at) {
            let ending = self.line_ending(at);
            if at >= index || at + ending > index {
                break;
            }
            if ending > 0 {
                line += 1;
                character = 0;
                at += ending;
            } else {
                character += self.unit.size(next);
                at += 1;
            }
        }
        (line, character)
    }

    /// The bytes that a range covers, or `None` when it ends before it starts or has an end inside a
    /// character.
    pub(crate) fn bytes(&self, (start, end): (Position, Position)) -> Option<Range<usize>> {
        if end < start {
            return None;
        }
        let bytes = |characters: &[char]| characters.iter().map(|it| it.len_utf8()).sum();
        let before = |at| self.characters.get(..self.find(at)?).map(bytes);
        Some(before(start)?..before(end)?)
    }

    /// Puts `text` in the place of a range, or of the whole text without one. Gives back whether it
    /// could: a range that ends before it starts, or with an end inside a character, changes
    /// nothing.
    pub(crate) fn replace(&mut self, range: Option<(Position, Position)>, text: &str) -> bool {
        let Some((start, end)) = range else {
            self.characters = text.chars().collect();
            return true;
        };
        if end < start {
            return false;
        }
        let (Some(start), Some(end)) = (self.find(start), self.find(end)) else {
            return false;
        };
        self.characters.splice(start..end, text.chars());
        true
    }

    /// Makes `edits`, each with a start and an end that are positions in the text as it is now. Gives
    /// back whether it could: they must be in order without an overlap, and each end must be a place
    /// that the text has. A column past the end of its line is none, and nor is one inside a
    /// character.
    pub(crate) fn apply(&mut self, edits: &[(Position, Position, String)]) -> bool {
        let mut ranges = Vec::new();
        let mut last = 0;
        for (start, end, text) in edits {
            let place = |at| self.find(at).filter(|&index| self.position(index) == at);
            let (Some(start), Some(end)) = (place(*start), place(*end)) else {
                return false;
            };
            if start < last || end < start {
                return false;
            }
            last = end;
            ranges.push((start..end, text));
        }
        // From the last one back, so that no edit moves what is before it.
        for (range, text) in ranges.into_iter().rev() {
            self.characters.splice(range, text.chars());
        }
        true
    }
}
