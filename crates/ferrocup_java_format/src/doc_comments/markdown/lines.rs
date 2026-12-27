//! The lines of a Markdown comment.

use std::ops::Range;

use ferrocup_java_doc::{DocComment, PieceKind};
use ferrocup_text::SourceText;

use super::super::slice;
use super::CODE_INDENT;
use super::words::without_quotes;
use crate::tokens::trim_end;

/// Each line of a comment, after its `///` and the white space there that all of them have.
///
/// The comment has no tab, so each byte of white space is one column.
#[derive(Debug)]
pub(super) struct CommentLines<'t> {
    source: &'t SourceText,
    lines: Vec<Range<usize>>,
    /// Where each mark of a quote ends that is before the text of its line.
    quotes: Vec<usize>,
}

impl<'t> CommentLines<'t> {
    pub(super) fn of(comment: &'t DocComment) -> Self {
        let mut lines = Vec::new();
        let mut quotes = Vec::new();
        let mut line = 0..0;
        let mut has_text = false;
        for piece in comment.pieces() {
            let range = piece.range().to_usize();
            match piece.kind() {
                PieceKind::LineMarker => has_text = false,
                // The mark of what is in the quote can be right after it, in the same piece.
                PieceKind::Mark if !has_text => {
                    let marks = range.start..range.end - without_quotes(piece.text()).len();
                    quotes.extend(marks.map(|at| at + 1));
                }
                PieceKind::Whitespace | PieceKind::Margin => {}
                _ => has_text = true,
            }
            match piece.kind() {
                PieceKind::LineMarker | PieceKind::Margin => line = range.end..range.end,
                PieceKind::LineBreak => lines.push(line.clone()),
                _ => line.end = range.end,
            }
        }
        lines.push(line);
        Self {
            source: comment.source(),
            lines,
            quotes,
        }
    }

    pub(super) fn source(&self) -> &'t SourceText {
        self.source
    }

    /// The index of the line that a place is on.
    pub(super) fn index_of(&self, at: usize) -> usize {
        let index = self.lines.partition_point(|line| line.end < at);
        index.min(self.lines.len().saturating_sub(1))
    }

    /// Where the line that a place is on starts.
    pub(super) fn start_of(&self, at: usize) -> usize {
        let line = self.lines.get(self.index_of(at));
        line.map_or(at, |line| line.start.min(at))
    }

    /// The text of the line after the one that a place is on.
    pub(super) fn line_after(&self, at: usize) -> &'t str {
        let line = self.lines.get(self.index_of(at) + 1);
        line.map_or("", |line| slice(self.source, line.clone()))
    }

    /// Where the line that a place is on ends.
    pub(super) fn end_of(&self, at: usize) -> usize {
        let line = self.lines.get(self.index_of(at));
        line.map_or(at, |line| line.end.max(at))
    }

    /// The parts of a range that are on each line, without the white space at the end. A later
    /// line has all of the white space that it starts with.
    pub(super) fn parts(&self, range: &Range<usize>) -> Vec<Range<usize>> {
        let (first, last) = (self.index_of(range.start), self.index_of(range.end));
        let lines = self.lines.get(first..=last).unwrap_or_default().iter();
        let parts = lines.enumerate().map(|(index, line)| {
            let start = if index == 0 { range.start } else { line.start };
            let end = if first + index == last {
                range.end
            } else {
                line.end
            };
            start..start + trim_end(slice(self.source, start..end.max(start))).len()
        });
        parts.collect()
    }

    /// The same in some quotes: how many columns of white space are after the marks of those, and what
    /// comes after that.
    pub(super) fn texts(&self, range: &Range<usize>, quotes: usize) -> Vec<(usize, Range<usize>)> {
        let parts = self.parts(range).into_iter().enumerate();
        let texts = parts.map(|(index, mut part)| {
            let quotes = if index == 0 { 0 } else { quotes };
            let marks = self
                .quotes
                .iter()
                .filter(|mark| part.contains(&(**mark - 1)));
            if let Some(mark) = marks.take(quotes).last() {
                part.start = *mark;
                part.start += usize::from(self.spaces(part.clone()) > 0);
            }
            let columns = self.spaces(part.clone());
            (columns, part.start + columns..part.end)
        });
        texts.collect()
    }

    /// How many columns are before a place on its line, after the marks of the quotes there.
    pub(super) fn column_of(&self, at: usize, quotes: usize) -> usize {
        let line = self.lines.get(self.index_of(at));
        let start = line.map_or(at, |line| line.start);
        let mut marks = self.quotes.iter().rev().filter(|_| quotes > 0);
        match marks.find(|mark| (start..=at).contains(*mark)) {
            Some(mark) => (at - mark).saturating_sub(1),
            None => at - start,
        }
    }

    /// Whether text that is four or more columns in is on a line after the one that a place is on.
    pub(super) fn has_far_line_after(&self, at: usize) -> bool {
        let mut lines = self.lines.iter().skip(self.index_of(at) + 1);
        lines.any(|line| {
            let columns = self.spaces(line.clone());
            columns >= CODE_INDENT && columns < trim_end(slice(self.source, line.clone())).len()
        })
    }

    fn spaces(&self, range: Range<usize>) -> usize {
        let text = slice(self.source, range);
        text.len() - text.trim_start_matches(' ').len()
    }
}
