//! The part of a Markdown comment that `javadoc` may show as the summary, and what stays as it is there.
//!
//! The summary is the first sentence. Where that ends depends for the JDK on the lines of the file: an empty
//! line can end it, and so can a line that starts with one of some marks. Its end is not looked for here.
//! All that it can reach is taken for the summary, by the lines alone: everything up to the first empty line
//! that is not in an inline tag, or the whole description where an empty line may not end the sentence. That
//! was found by running the JDK. It is so in a comment that starts with an empty line, and after a tag or a
//! reference that ends its line, before an empty line or a mark.

use std::fmt::Write as _;
use std::ops::Range;

use ferrocup_java_doc::{DocComment, NodeKind};

use super::super::structure::is_blank;
use super::CODE_INDENT;
use super::lines::CommentLines;

#[derive(Debug)]
pub(super) struct Summary {
    /// Where the part ends in the file: at an empty line, at the first block tag, or with the comment.
    pub(super) end: usize,
    /// Where its empty lines are, and its lines that start with a mark. No layout changes it.
    pub(super) shape: String,
}

/// Whether a word that starts a line with this can end the sentence. A `.` does between a `(` and its `)`.
pub(super) fn starts_with_mark(word: &str) -> bool {
    word.starts_with(['*', '_', '+', '-', '=', '#', '>', '.'])
}

impl Summary {
    pub(super) fn of(comment: &DocComment, lines: &CommentLines<'_>) -> Self {
        let tag = comment
            .nodes()
            .find(|node| node.kind() == NodeKind::BlockTag);
        let description_end = tag.map_or(usize::MAX, |tag| tag.range().to_usize().start);
        let texts: Vec<_> = lines
            .all()
            .take_while(|(line, _)| line.start < description_end)
            .collect();
        let empty = first_empty_line(comment, &texts);
        let read = texts.get(..empty).unwrap_or_default();
        let is_whole = empty == 0 || has_endless_line(read, texts.get(empty));
        let end = texts.get(empty).filter(|_| !is_whole);
        Self {
            end: end.map_or(description_end, |(line, _)| line.start),
            shape: shape(&texts, if is_whole { texts.len() } else { empty }),
        }
    }
}

/// The index of the first line that has nothing on it and is not in an inline tag.
fn first_empty_line(comment: &DocComment, texts: &[(Range<usize>, &str)]) -> usize {
    let tags = comment.nodes().filter(|node| {
        node.kind() == NodeKind::InlineTag
            || node.kind() == NodeKind::Erroneous && node.text().starts_with("{@")
    });
    let mut tags = tags.map(|tag| tag.range().to_usize()).peekable();
    // Where the tags end that started before the line.
    let mut end = 0;
    let index = texts.iter().position(|(line, text)| {
        while let Some(tag) = tags.next_if(|tag| tag.start < line.start) {
            end = end.max(tag.end);
        }
        text.is_empty() && end <= line.start
    });
    index.unwrap_or(texts.len())
}

/// Whether a line ends as a tag or a reference does, right before an empty line or a mark.
fn has_endless_line(texts: &[(Range<usize>, &str)], after: Option<&(Range<usize>, &str)>) -> bool {
    let nexts = texts.iter().skip(1).chain(after);
    texts.iter().zip(nexts).any(|((_, text), (_, next))| {
        let next = next.trim_start_matches(is_blank);
        text.ends_with(['}', ']']) && (next.is_empty() || starts_with_mark(next))
    })
}

/// How many characters are before each empty line and each line with a mark, up to an index and the empty
/// lines that follow there. A mark that is four or more columns in counts as another one.
fn shape(texts: &[(Range<usize>, &str)], end: usize) -> String {
    let mut shape = String::new();
    let (mut length, mut empty_lines) = (0, 0);
    for (index, (_, text)) in texts.iter().enumerate() {
        let words = text.trim_start_matches(is_blank);
        if words.is_empty() {
            empty_lines += 1;
            continue;
        }
        // Those at the end of the description are left out.
        if empty_lines > 0 {
            let _ = write!(shape, "{length} empty {empty_lines},");
            empty_lines = 0;
        }
        if index >= end {
            break;
        }
        if let Some(mark) = words.chars().next().filter(|_| starts_with_mark(words)) {
            let is_far = text.len() - words.len() >= CODE_INDENT;
            let _ = write!(shape, "{length} {mark} {is_far},");
        }
        let characters = words.chars().filter(|character| !is_blank(*character));
        length += characters.count();
    }
    shape
}
