//! The first sentence of a Markdown comment, which `javadoc` shows as the summary.
//!
//! What ends it was found by running the JDK. It ends at a period before white space, at an empty line, and
//! before a later line that starts with one of some marks, unless the mark is four or more columns in.
//! None of these counts in an inline tag, and no period counts in code or between a `(` and the next `)`.
//!
//! The text after an inline tag or a reference is searched on its own. When an empty line or such a mark is
//! on the line right after the tag, nothing ends the sentence up to the next tag. The start of the comment
//! is the same as the end of a tag here. White space between the tag and the end of its line makes a
//! difference to the JDK. It makes none here, because the layout never has any.

use std::ops::Range;

use ferrocup_java_doc::{DocComment, DocNode, NodeKind, PieceKind};

use super::super::structure::is_blank;

#[derive(Debug)]
pub(super) struct Summary {
    /// How many characters it has without its white space.
    pub(super) length: usize,
    /// Where it ends in the file.
    pub(super) end: usize,
    /// The marks in it that start a line and do not end it, as they are right after a tag.
    pub(super) marks: Vec<usize>,
}

/// Whether a word that starts a line with this ends the sentence, whatever is after it.
pub(super) fn ends_with_mark(word: &str) -> bool {
    word.starts_with(['*', '_', '+', '-', '=', '#', '>'])
}

/// What is known about the text since the last tag.
#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// Nothing is after the tag.
    Start,
    /// Nothing but the end of a line is after it.
    LineBreak,
    Text,
    /// Nothing ends the sentence here.
    Endless,
}

impl Summary {
    pub(super) fn of(comment: &DocComment) -> Self {
        let tag = comment
            .nodes()
            .find(|node| node.kind() == NodeKind::BlockTag);
        let end = tag.map_or(usize::MAX, |tag| tag.range().to_usize().start);
        let mut summary = Self {
            length: 0,
            end,
            marks: Vec::new(),
        };
        let left_out = left_out(comment);
        let brackets = Brackets::of(comment, &left_out, end);
        let mut left_out = left_out.into_iter().peekable();
        let (mut state, mut line_breaks, mut column) = (State::Start, 0, 0);
        let (mut is_after_period, mut before) = (false, ' ');
        // Where the `)` is that ends what is in brackets.
        let mut bracket_end = 0;
        for piece in comment.pieces() {
            let at = piece.range().to_usize().start;
            if at >= end {
                break;
            }
            let is_line_break = piece.kind() == PieceKind::LineBreak;
            if is_line_break {
                column = 0;
            } else if piece.kind().is_frame() {
                continue;
            }
            while left_out.next_if(|(range, _)| range.end <= at).is_some() {}
            let inside = left_out.peek().filter(|(range, _)| range.start <= at);
            let is_code = inside.is_some_and(|(_, is_tag)| !is_tag);
            if inside.is_some() && !is_code {
                // The end of a line can be written as an escape.
                let text = if is_line_break { "" } else { piece.text() };
                let characters = text.chars().filter(|character| !is_space(*character));
                summary.length += characters.count();
                column += text.len();
                state = State::Start;
                (line_breaks, is_after_period, before) = (0, false, ' ');
                continue;
            }
            if is_line_break {
                line_breaks += 1;
                match state {
                    State::Start => state = State::LineBreak,
                    State::LineBreak => state = State::Endless,
                    State::Text if is_after_period || line_breaks > 1 => {
                        summary.end = at;
                        return summary;
                    }
                    State::Text | State::Endless => {}
                }
                continue;
            }
            for (index, character) in piece.text().char_indices() {
                let is_mark = line_breaks > 0
                    && column < 4
                    && ends_with_mark(piece.text().get(index..).unwrap_or_default());
                column += 1;
                if is_space(character) {
                    if state == State::Text && is_after_period {
                        summary.end = at + index;
                        return summary;
                    }
                    continue;
                }
                match state {
                    State::LineBreak if is_mark => {
                        summary.marks.push(at + index);
                        state = State::Endless;
                    }
                    State::Text if is_mark => {
                        summary.end = at + index;
                        return summary;
                    }
                    State::Endless => {}
                    _ => state = State::Text,
                }
                summary.length += 1;
                line_breaks = 0;
                if character == '(' && !is_code && before != '\\' && bracket_end <= at + index {
                    bracket_end = brackets.end_after(at + index);
                }
                is_after_period = character == '.' && !is_code && bracket_end <= at + index;
                before = character;
            }
        }
        summary
    }

    /// Whether a line that has some place before its first word has to start there in the layout too.
    pub(super) fn keeps_line(&self, before: &Range<usize>) -> bool {
        let is_before = |at: usize| before.start <= at && at <= before.end;
        is_before(self.end) || self.marks.iter().any(|mark| is_before(*mark))
    }
}

/// Where the `)` of a comment and its tags are.
#[derive(Debug)]
struct Brackets {
    ends: Vec<usize>,
    tags: Vec<usize>,
}

impl Brackets {
    fn of(comment: &DocComment, left_out: &[(Range<usize>, bool)], end: usize) -> Self {
        let mut ends = Vec::new();
        for piece in comment.pieces() {
            let at = piece.range().to_usize().start;
            ends.extend(piece.text().match_indices(')').map(|(index, _)| at + index));
        }
        let tags = left_out.iter().filter(|(_, is_tag)| *is_tag);
        let tags = tags.map(|(range, _)| range.start).chain([end]);
        Self {
            ends,
            tags: tags.collect(),
        }
    }

    /// Where the next `)` is after a place, if no tag is before it.
    fn end_after(&self, at: usize) -> usize {
        let next = |places: &[usize]| {
            let index = places.partition_point(|place| *place <= at);
            places.get(index).copied()
        };
        let end = next(&self.ends).unwrap_or(usize::MAX);
        let tag = next(&self.tags).unwrap_or(usize::MAX);
        if end < tag { end } else { at }
    }
}

fn is_space(character: char) -> bool {
    is_blank(character) || matches!(character, '\r' | '\n')
}

/// Where the code, the inline tags and the references of a comment are, and whether each is one of the last
/// two.
fn left_out(comment: &DocComment) -> Vec<(Range<usize>, bool)> {
    let is_reference = |node: DocNode<'_>| node.kind() == NodeKind::Reference;
    let mut left_out: Vec<(Range<usize>, bool)> = Vec::new();
    for node in comment.nodes() {
        let is_tag = match node.kind() {
            NodeKind::CodeSpan | NodeKind::CodeBlock => false,
            NodeKind::InlineTag | NodeKind::Reference => true,
            NodeKind::Link | NodeKind::Image if node.children().any(is_reference) => true,
            _ => continue,
        };
        let range = node.range().to_usize();
        if left_out
            .last()
            .is_none_or(|(last, _)| last.end <= range.start)
        {
            left_out.push((range, is_tag));
        }
    }
    left_out
}
