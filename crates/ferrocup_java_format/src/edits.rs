//! The edits that turn a file into what was printed of it.

use std::ops::Range;

use ferrocup_java_lexer::{Unit, units};
use ferrocup_text::{Offset, SourceText, TextEdit, TextRange};

use crate::error::InternalError;

/// What ends a line, each a whole terminator or a half of one.
pub(crate) const LINE_ENDS: [char; 2] = ['\r', '\n'];

/// A text or a rewrite that was printed: where it is in the file, and where in the output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    pub(crate) input: TextRange,
    pub(crate) output: Range<usize>,
}

/// The formatted text, with the record of where each part of it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Printed {
    text: String,
    pieces: Vec<Piece>,
    /// The strings that take less room on one line than they did, by the token of the first.
    pub(crate) shorter: Vec<(u32, Vec<String>)>,
    /// Where the documentation comments start that may not be filled, and are missing from the text.
    /// The text is not to be used while there are any.
    pub(crate) refused: Vec<Offset>,
}

impl Printed {
    pub(crate) fn new(text: String, pieces: Vec<Piece>) -> Self {
        Self {
            text,
            pieces,
            shorter: Vec::new(),
            refused: Vec::new(),
        }
    }

    /// The formatted text.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// Whether a piece starts a line of the output.
    pub(crate) fn breaks_before(&self, piece: usize) -> bool {
        let end = |piece: &Piece| piece.output.end;
        let before = piece
            .checked_sub(1)
            .and_then(|piece| self.pieces.get(piece));
        let gap = self
            .pieces
            .get(piece)
            .and_then(|piece| self.text.get(before.map_or(0, end)..piece.output.start));
        gap.is_some_and(|gap| gap.contains(LINE_ENDS))
    }

    /// Whether nothing but white space is before a piece on its line of the output. Unlike
    /// [`Self::breaks_before`], that is so on the first line too, and after what is left out.
    pub(crate) fn starts_line(&self, piece: usize) -> bool {
        let before = self
            .pieces
            .get(piece)
            .and_then(|piece| self.text.get(..piece.output.start));
        let before = before.map(|before| before.trim_end_matches([' ', '\t', '\u{C}']));
        before.is_some_and(|before| before.is_empty() || before.ends_with(LINE_ENDS))
    }

    /// The edits that turn `source`, the text that was formatted, into this one. They are in order,
    /// and none replaces text with the same text.
    ///
    /// Whitespace that changed is one edit for each place between two tokens, without what is the
    /// same at either end of it. A comment, text that is copied or a rewrite is one edit for all of
    /// it when it changed. No other token is in an edit.
    ///
    /// # Errors
    ///
    /// Refuses a record that is not in order, does not fit `source`, or leaves out text of it that is
    /// not layout. Another text of the same shape is not noticed.
    pub fn edits(&self, source: &SourceText) -> Result<Vec<TextEdit>, InternalError> {
        self.edits_of(source, |_| true)
    }

    /// The edits of some of the pieces, by their numbers, and of the whitespace around them. Where the next
    /// piece is not one of them and starts a line, the indent of that line is left as it is.
    pub(crate) fn edits_of(
        &self,
        source: &SourceText,
        is_kept: impl Fn(usize) -> bool,
    ) -> Result<Vec<TextEdit>, InternalError> {
        let mut edits = Vec::new();
        let (mut input_end, mut output_end) = (0, 0);
        let mut is_after_kept = false;
        for (number, piece) in self.pieces.iter().enumerate() {
            let is_this_kept = is_kept(number);
            #[cfg(test)]
            crate::work::add(1);
            let input = piece.input.to_usize();
            let gap = self.gap(
                source,
                input_end..input.start,
                output_end..piece.output.start,
            )?;
            let change = self.change(source, input.clone(), piece.output.clone())?;
            if is_this_kept {
                edits.extend(gap.and_then(Change::trimmed).map(Change::into_edit));
                edits.extend(change.map(Change::into_edit));
            } else if is_after_kept {
                let breaks = gap.and_then(Change::without_indent);
                edits.extend(breaks.and_then(Change::trimmed).map(Change::into_edit));
            }
            is_after_kept = is_this_kept;
            (input_end, output_end) = (input.end, piece.output.end);
        }
        let input = input_end..source.as_str().len();
        let gap = self.gap(source, input, output_end..self.text.len())?;
        if is_kept(self.pieces.len().saturating_sub(1)) {
            edits.extend(gap.and_then(Change::trimmed).map(Change::into_edit));
        }
        Ok(edits)
    }

    /// The change of what is between two pieces, which has to be layout in the file.
    ///
    /// It can hold Unicode escapes: a part of a line terminator, or the Ctrl-Z that ends the file.
    fn gap<'a>(
        &'a self,
        source: &'a SourceText,
        input: Range<usize>,
        output: Range<usize>,
    ) -> Result<Option<Change<'a>>, InternalError> {
        let layout = [' ', '\t', '\u{C}', '\r', '\n', '\u{1A}'];
        let is_layout = Offset::from_usize(input.start)
            .zip(Offset::from_usize(input.end))
            .and_then(|(start, end)| units(source, TextRange::new(start, end)?))
            .is_some_and(|mut units| units.all(|unit| layout.iter().any(|&c| unit.is(c))));
        if !is_layout {
            return Err(InternalError::RecordOutOfOrder);
        }
        self.change(source, input, output)
    }

    /// What replaces a range of the file, if that is another text.
    fn change<'a>(
        &'a self,
        source: &'a SourceText,
        input: Range<usize>,
        output: Range<usize>,
    ) -> Result<Option<Change<'a>>, InternalError> {
        let change = || {
            let range = source_range(input.clone())?;
            let old = source.as_str().get(input)?;
            let new = self.text.get(output)?;
            Some((old != new).then_some(Change { range, old, new }))
        };
        change().ok_or(InternalError::RecordOutOfOrder)
    }
}

/// A range of a file in bytes, if its start is not after its end.
fn source_range(range: Range<usize>) -> Option<TextRange> {
    TextRange::new(
        Offset::from_usize(range.start)?,
        Offset::from_usize(range.end)?,
    )
}

/// A text of the file, and the one that replaces it.
#[derive(Clone, Copy, Debug)]
struct Change<'a> {
    range: TextRange,
    old: &'a str,
    new: &'a str,
}

impl Change<'_> {
    /// The change of whitespace without the indent of the line after it, or `None` when it takes the
    /// line's start away.
    fn without_indent(self) -> Option<Self> {
        let text = SourceText::from_string(self.old.to_owned()).ok()?;
        let all = source_range(0..self.old.len())?;
        let is_end = |unit: &Unit| LINE_ENDS.iter().any(|&end| unit.is(end));
        let line = units(&text, all)?.filter(is_end).last()?;
        let line = line.range.to_usize().end;
        let start = self.range.to_usize().start;
        let old = self.old.get(..line)?;
        let new = self.new.get(..=self.new.rfind(LINE_ENDS)?)?;
        let range = source_range(start..start + line)?;
        (old != new).then_some(Self { range, old, new })
    }

    /// The change without the characters that both texts start with, and then those that both end
    /// with.
    fn trimmed(self) -> Option<Self> {
        let same = |pair: &(char, char)| pair.0 == pair.1;
        let pairs = self.old.chars().zip(self.new.chars());
        let start: usize = pairs.take_while(same).map(|pair| pair.0.len_utf8()).sum();
        let (old, new) = (self.old.get(start..)?, self.new.get(start..)?);
        let pairs = old.chars().rev().zip(new.chars().rev());
        let end: usize = pairs.take_while(same).map(|pair| pair.0.len_utf8()).sum();
        let first = self.range.to_usize().start + start;
        Some(Self {
            range: source_range(first..first + old.len() - end)?,
            old: old.get(..old.len() - end)?,
            new: new.get(..new.len() - end)?,
        })
    }

    fn into_edit(self) -> TextEdit {
        TextEdit::new(self.range, self.new)
    }
}

#[cfg(test)]
mod tests;
