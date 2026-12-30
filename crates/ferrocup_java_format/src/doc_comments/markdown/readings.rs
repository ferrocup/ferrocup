//! The comments that the JDK reads otherwise than the parser does.
//!
//! `docs/design/doc-comments.md` lists the readings of a Markdown comment that the parser does not follow.
//! A comment with one of them is not laid out, as the maintainer decided. Each is looked for by what it
//! looks like, which also finds comments that both read in the same way. Two are found where the layout
//! reads an item: one that starts with another item, and one that starts with nothing.

use std::iter::successors;

use ferrocup_java_doc::{DocComment, DocNode, DocPiece, NodeKind, PieceKind};

use super::super::slice;
use super::super::structure::name;
use super::lines::CommentLines;
use super::words::{PREFORMATTED, starts_html};
use super::{CODE_INDENT, TAG_INDENT};
use crate::tokens::{decoded, hides_space, is_marker_alone, trim_end};

/// What stands for code or an inline tag in the text that is searched.
const LEFT_OUT: char = '\u{FFFC}';

/// Whether a comment may have a reading that the parser does not follow.
pub(super) fn has_unfollowed(comment: &DocComment, lines: &CommentLines<'_>) -> bool {
    let prose = text(comment, true);
    // A node is before all that is in it, so these are in order.
    let starts: Vec<usize> = comment
        .nodes()
        .map(|node| node.range().to_usize().start)
        .collect();
    // The JDK stops with an error, or takes the end of the comment for a part of what is there.
    comment.root().text().trim_end().ends_with(['\\', '{'])
        || comment
            .nodes()
            .any(|node| node.kind() == NodeKind::BlockTag && ends_in_hidden(node))
        || ends_in_hidden(comment.root())
        // It loses the end of a line after this.
        || comment.root().text().contains("{@@")
        // Backticks that start no code. The JDK is then wrong about some of the lines after them.
        || prose.contains('`')
        // A mark in a label that is text.
        || prose.contains("\\]")
        || prose.split_whitespace().any(is_mixed_underline)
        // A reference with two `#`, which can have a tag in it.
        || prose
            .split_whitespace()
            .any(|word| word.trim_start_matches('#').contains("##"))
        || prose.lines().any(|line| line.matches("]:").count() > 1)
        || has_hidden_line_end(&text(comment, false))
        || has_hidden_space(lines)
        || has_marker_alone(lines)
        || has_quote_of_marks(&text(comment, false))
        || has_open_address(&prose)
        || has_nested_brackets(&prose)
        || has_broken_bracket(&prose)
        || comment.nodes().any(|node| is_unfollowed(node, lines, &starts))
}

/// The text of a comment. As prose, it has one character for each piece of code and each inline tag.
fn text(comment: &DocComment, is_prose: bool) -> String {
    let left_out = |node: &DocNode<'_>| {
        is_prose
            && matches!(
                node.kind(),
                NodeKind::CodeSpan | NodeKind::CodeBlock | NodeKind::InlineTag
            )
    };
    let mut left_out = comment.nodes().filter(left_out).peekable();
    let mut text = String::new();
    let mut end = 0;
    for piece in comment.pieces() {
        let at = piece.range().to_usize();
        while let Some(node) = left_out.next_if(|node| node.range().to_usize().start <= at.start) {
            let node = node.range().to_usize();
            if node.start >= end {
                text.push(LEFT_OUT);
            }
            end = end.max(node.end);
        }
        if piece.kind() == PieceKind::LineBreak && at.start >= end {
            text.push('\n');
        } else if at.start >= end && !piece.kind().is_frame() {
            text.push_str(piece.text());
        }
    }
    text
}

/// Whether a word is some `=` and some `-`, which the JDK takes for the line under a heading.
fn is_mixed_underline(word: &str) -> bool {
    word.contains('=') && word.contains('-') && word.chars().all(|mark| matches!(mark, '=' | '-'))
}

/// Whether a line that ends in a backslash is before an empty one, also in code or in an inline tag. The
/// backslash hides two characters, so whether the JDK sees a tag after them depends on white space in the
/// empty line, which the layout does not write.
fn has_hidden_line_end(text: &str) -> bool {
    let after = text.lines().skip(1);
    let mut pairs = text.lines().zip(after);
    pairs.any(|(line, after)| decoded(line).ends_with('\\') && after.trim().is_empty())
}

/// Whether white space that is hidden from the JDK ends a line. It has to stay, and the layout has none
/// there. After a backslash alone the words are laid out, because that one goes on hiding a space.
fn has_hidden_space(lines: &CommentLines<'_>) -> bool {
    lines
        .all()
        .filter(|(line, text)| text.len() < line.len())
        .any(|(_, text)| !text.ends_with('\\') && hides_space(&decoded(text)))
}

/// Whether white space is on a line after the marker of an item with nothing else. The JDK leaves out the
/// marker where the description ends there, and the parser reads one after text as text.
fn has_marker_alone(lines: &CommentLines<'_>) -> bool {
    let lines: Vec<_> = lines.all().collect();
    lines.iter().enumerate().any(|(index, (line, text))| {
        let before = lines
            .iter()
            .take(index)
            .rev()
            .map(|(_, text)| decoded(text));
        text.len() < line.len() && is_marker_alone(&decoded(text), before)
    })
}

/// Whether a backslash is right before the last character of a part of a comment. It hides two characters
/// from the JDK, which writes one more on the page when that part is the last and nothing is after it.
fn ends_in_hidden(node: DocNode<'_>) -> bool {
    let pieces = node.pieces().filter(|piece| !piece.kind().is_frame());
    let text: String = pieces.map(DocPiece::text).collect();
    text.trim_end().chars().rev().nth(1) == Some('\\')
}

/// Whether four columns and a `>` are after another one, on its line or on the line after it.
fn has_quote_of_marks(text: &str) -> bool {
    let is_far = |text: &str| text.starts_with("    ") && text.trim_start().starts_with('>');
    let mut is_after_mark = false;
    text.lines().any(|line| {
        // White space that ends a line goes, but for what two spaces make a break of.
        let line = if line.ends_with("  ") {
            line
        } else {
            trim_end(line)
        };
        let mut after_marks = line.split('>').skip(1);
        let is_on_line =
            after_marks.any(|after| after.starts_with("    ") && after.trim().is_empty());
        let is_found = is_on_line && line.matches('>').count() > 1 || is_after_mark && is_far(line);
        is_after_mark = line.trim_end().ends_with('>');
        is_found
    })
}

/// Whether the address of a link or of a definition has a `(` that is not closed.
fn has_open_address(text: &str) -> bool {
    let starts = text.match_indices("](").chain(text.match_indices("]:"));
    let mut addresses = starts.filter_map(|(at, _)| {
        let after = text.get(at + 2..)?;
        after.split_whitespace().next()
    });
    addresses.any(|address| address.matches('(').count() > address.matches(')').count())
}

/// Whether a pair of brackets is in another pair, or three or more pairs follow each other. `javadoc` pairs
/// some of those otherwise when one names a program element. A pair with nothing in it does not count.
fn has_nested_brackets(text: &str) -> bool {
    let mut open: Vec<Pair> = Vec::new();
    // The pair that ended right before this, and how many are before that without a gap.
    let mut last: Option<(usize, u32)> = None;
    let mut before = ' ';
    for (at, character) in text.char_indices() {
        // After a backslash it is text.
        let character = if before == '\\' { LEFT_OUT } else { character };
        if character == '[' {
            let follows = last.filter(|(end, _)| *end == at);
            open.push(Pair {
                start: at,
                follows: follows.map_or(0, |(_, pairs)| pairs),
                is_around: false,
            });
        } else if character == ']'
            && let Some(pair) = open.pop()
        {
            let pairs = pair.follows + u32::from(pair.start + 1 < at);
            if pair.is_around || pairs > 2 {
                return true;
            }
            last = Some((at + 1, pairs));
            if let Some(around) = open.last_mut() {
                around.is_around |= pair.start + 1 < at;
            }
        }
        before = character;
    }
    false
}

/// A bracket that is open.
#[derive(Debug)]
struct Pair {
    start: usize,
    /// How many pairs are right before it.
    follows: u32,
    is_around: bool,
}

/// Whether a node is something that the JDK reads otherwise in some places. All nodes start at `starts`.
fn is_unfollowed(node: DocNode<'_>, lines: &CommentLines<'_>, starts: &[usize]) -> bool {
    let is_in =
        |kind| successors(node.parent(), |node| node.parent()).any(|node| node.kind() == kind);
    match node.kind() {
        // A declaration or an instruction in HTML, but for a comment.
        NodeKind::HtmlInline | NodeKind::HtmlBlock => {
            let text = node.text();
            text.starts_with("<?")
                || text.starts_with("<!") && !text.starts_with("<!--")
                // An empty line ends the block, but not the text whose white space shows.
                || node.kind() == NodeKind::HtmlBlock && has_open_text(text)
        }
        NodeKind::Paragraph => {
            let is_in_tag = is_in(NodeKind::BlockTag);
            let mut texts = paragraph_lines(node, lines).into_iter().skip(1);
            texts.any(|(column, text)| {
                is_delimiter_row(text)
                    || is_item(text)
                        && (column >= CODE_INDENT || is_in_tag && !is_last(node, starts))
            }) || is_in(NodeKind::ListItem) && has_text_outside(node, lines)
        }
        // After the line that it ends on, the JDK starts a new block, which the parser reads as text.
        NodeKind::InlineTag | NodeKind::Link if can_be_block(node) => {
            let after = lines.line_after(node.range().to_usize().end);
            !is_alone_on_line(node)
                // It ends the quote that it is in, so that a line after it with no mark is in none.
                || is_in(NodeKind::BlockQuote)
                || may_start_block(after.trim_start_matches('>'))
                // It ends the item that it is in, so that what is four columns in after it is code.
                || is_in(NodeKind::ListItem)
                    && lines.has_far_line_after(node.range().to_usize().end)
        }
        // An escape of the documentation tool.
        NodeKind::Escape => true,
        NodeKind::CodeBlock => {
            // A fence in an item in a quote, and one with the mark of the other kind right after it.
            let text = node.text();
            let after = text.trim_start_matches('`').trim_start_matches('~');
            let marks = text.get(..text.len() - after.len()).unwrap_or_default();
            is_in(NodeKind::ListItem) && is_in(NodeKind::BlockQuote)
                || has_no_end(text)
                || is_moved_in_tag(node, lines)
                || marks.contains('`') && marks.contains('~')
                || marks.contains('~') && after.starts_with('`')
        }
        // It is copied, but what is after it can be text that shows its white space.
        NodeKind::Heading | NodeKind::Table => {
            let tags = node.descendants();
            let tags = tags.filter(|node| node.kind() == NodeKind::HtmlInline);
            // Code right after it, where an empty line would hide the tags in it from the JDK.
            let after = lines.line_after(node.range().to_usize().end);
            let after = after.trim_start_matches('>');
            let is_before_code = after.starts_with("    ") && !after.trim().is_empty();
            has_open_text(&tags.map(DocNode::text).collect::<String>())
                || is_before_code && (node.kind() == NodeKind::Table || has_tag_in_heading(node))
                || is_in(NodeKind::ListItem)
                    && has_tag_in_heading(node)
                    && starts
                        .last()
                        .is_some_and(|last| *last >= node.range().to_usize().end)
        }
        // One whose last line has nothing after its mark.
        NodeKind::BlockQuote => {
            let mut pieces = node.pieces().collect::<Vec<_>>().into_iter().rev();
            let last = pieces.find(|piece| piece.kind() != PieceKind::Whitespace);
            last.is_some_and(|last| last.kind() == PieceKind::Mark && last.text().ends_with('>'))
        }
        // One before a line that starts as a title does.
        NodeKind::LinkDefinition => {
            let after = text_after(node).unwrap_or_default();
            after.starts_with(['"', '\'', '('])
        }
        NodeKind::Reference => node.text().contains("##"),
        // One without a title, before a tag in an item.
        NodeKind::BlockTag => {
            let mut pieces = node.pieces();
            let name = pieces.find(|piece| piece.kind() == PieceKind::Name);
            name.is_some_and(|name| name.text() == "spec")
                && !node
                    .children()
                    .any(|child| child.kind() == NodeKind::Description)
        }
        _ => false,
    }
}

/// The text of each line of a paragraph, without what is before it, and the column where it starts.
fn paragraph_lines<'t>(node: DocNode<'_>, lines: &CommentLines<'t>) -> Vec<(usize, &'t str)> {
    let texts = lines
        .texts(&node.range().to_usize(), usize::MAX)
        .into_iter();
    let texts = texts.map(|(_, text)| {
        let column = lines.column_of(text.start, 0);
        (column, slice(lines.source(), text))
    });
    texts.collect()
}

/// Whether text is the second line of a table. In a paragraph it is a table for a reader of the file only,
/// who would lose it. The same holds for an item.
fn is_delimiter_row(text: &str) -> bool {
    text.contains('|')
        && text.contains('-')
        && text
            .chars()
            .all(|mark| matches!(mark, '|' | '-' | ':' | ' '))
}

/// Whether a line starts as an item does. Four columns in it is text, but what is after it in a tag can be
/// in the item for the JDK.
fn is_item(text: &str) -> bool {
    let after = text.trim_start_matches(|digit: char| digit.is_ascii_digit());
    let is_numbered = after.len() < text.len() && after.starts_with(['.', ')']);
    let is_marked = after.len() == text.len() && after.starts_with(['-', '+', '*']);
    let next = after.chars().nth(1);
    (is_numbered || is_marked) && next.is_none_or(|next| next == ' ')
}

/// Whether the page can have a block where an inline tag or a link to a program element is. What is after it on its line is no
/// Markdown to the JDK then, and the next line starts a new block.
///
/// It has none only when all that the page shows is sure to be text in a line.
fn can_be_block(node: DocNode<'_>) -> bool {
    let is_reference = |node: DocNode<'_>| node.kind() == NodeKind::Reference;
    // The JDK reads any other link itself.
    if node.kind() == NodeKind::Link && !node.children().any(is_reference) {
        return false;
    }
    node.text().contains(['\n', '\r']) && has_empty_line(node)
        || node.descendants().any(|inner| match inner.kind() {
            NodeKind::InlineTag => is_alone_on_line(inner),
            NodeKind::HtmlInline => is_block_html(inner.text()),
            kind => !matches!(
                kind,
                NodeKind::Description
                    | NodeKind::Paragraph
                    | NodeKind::Reference
                    | NodeKind::CodeSpan
                    | NodeKind::Emphasis
                    | NodeKind::Strong
                    | NodeKind::Link
                    | NodeKind::Image
                    | NodeKind::Autolink
                    | NodeKind::HardBreak
                    | NodeKind::BackslashEscape
                    | NodeKind::Entity
            ),
        })
}

/// Whether an inline tag shows what the comment does not say: a snippet, the comment that is inherited, or
/// what a tag that the JDK does not have is made into. The layout keeps the end of the line after one.
pub(super) fn is_alone_on_line(node: DocNode<'_>) -> bool {
    const TEXT: [&str; 10] = [
        "code",
        "docRoot",
        "index",
        "link",
        "linkplain",
        "literal",
        "return",
        "summary",
        "systemProperty",
        "value",
    ];
    node.kind() == NodeKind::InlineTag && !TEXT.contains(&name(node))
}

/// Whether nothing is on one of the lines of a node.
fn has_empty_line(node: DocNode<'_>) -> bool {
    let mut is_empty = false;
    node.pieces().any(|piece| {
        let is_end = piece.kind() == PieceKind::LineBreak;
        let is_layout = piece.kind().is_frame() || piece.kind() == PieceKind::Whitespace;
        let ends_empty = is_end && is_empty;
        is_empty = is_end || is_empty && is_layout;
        ends_empty
    })
}

/// Whether a heading that starts with a `#` has an inline tag in it. In an item, the JDK then reads no tag in
/// what is after an empty line and four or more columns in, and the layout can move that to there. Outside of
/// one it reads a tag there while no empty line is between the two, and the layout adds one.
///
/// It does not do so for the tags whose page is sure to have a word or two, or for a link in brackets.
fn has_tag_in_heading(heading: DocNode<'_>) -> bool {
    const WORDS: [&str; 5] = ["code", "docRoot", "literal", "systemProperty", "value"];
    let is_other =
        |node: DocNode<'_>| node.kind() == NodeKind::InlineTag && !WORDS.contains(&name(node));
    heading.text().starts_with('#') && heading.descendants().any(is_other)
}

/// Whether HTML can be a block, going by the names of its elements.
fn is_block_html(html: &str) -> bool {
    let mut starts = html.match_indices('<').filter_map(|(at, _)| html.get(at..));
    starts.any(|html| !html.starts_with("<!--") && starts_html(html))
}

/// Whether HTML starts text whose white space shows, and does not end it.
fn has_open_text(html: &str) -> bool {
    let html = html.to_ascii_lowercase();
    let is_open = |name: &&str| {
        let start = html.rfind(&format!("<{name}"));
        start > html.rfind(&format!("</{name}"))
    };
    PREFORMATTED.iter().any(is_open)
}

/// Whether code between fences starts on the first line of the text of a tag, also as the first of an item
/// there, and the layout moves that line. The JDK leaves out the white space before that line only, so the
/// text of the code would move on the page. A line that is less far in than the first would move alone.
fn is_moved_in_tag(code: DocNode<'_>, lines: &CommentLines<'_>) -> bool {
    let range = code.range().to_usize();
    let mut around = successors(code.parent(), |node| node.parent());
    let description = around.find(|around| around.kind() == NodeKind::Description);
    let is_in_quote = successors(code.parent(), |node| node.parent())
        .any(|around| around.kind() == NodeKind::BlockQuote);
    let of_tag = description.filter(|description| {
        let is_of_tag = description.parent().map(DocNode::kind) == Some(NodeKind::BlockTag);
        is_of_tag && !is_in_quote
    });
    let Some(description) = of_tag else {
        return false;
    };
    let start = description.range().to_usize().start;
    let column = lines.column_of(range.start, 0);
    lines.index_of(start) == lines.index_of(range.start)
        && (lines.column_of(start, 0) != TAG_INDENT
            || lines
                .texts(&range, 0)
                .iter()
                .skip(1)
                .any(|(columns, text)| *columns < column && !text.is_empty()))
}

/// Whether nothing is after a node in what it is in. All nodes start at `starts`.
fn is_last(node: DocNode<'_>, starts: &[usize]) -> bool {
    let end = node.range().to_usize().end;
    let next = starts.get(starts.partition_point(|start| *start < end));
    node.parent().is_none_or(|parent| {
        let parent_end = parent.range().to_usize().end;
        next.is_none_or(|next| *next >= parent_end)
    })
}

/// Whether a paragraph in an item has what can be a block, and that or a line after it is less far in than
/// the paragraph. It ends the item to the JDK, so the layout would move such a line into it.
fn has_text_outside(paragraph: DocNode<'_>, lines: &CommentLines<'_>) -> bool {
    // Any other one that can be a block has the comment left alone.
    let tags = paragraph
        .descendants()
        .filter(|node| is_alone_on_line(*node));
    let mut tags = tags.map(|node| node.range().to_usize()).peekable();
    let Some(first) = tags.peek().map(|first| lines.index_of(first.start)) else {
        return false;
    };
    let range = paragraph.range().to_usize();
    let column = lines.column_of(range.start, 0);
    let texts = lines.texts(&range, usize::MAX).into_iter().skip(1);
    // The lines in a tag are its own.
    let mut end = 0;
    texts.into_iter().any(|(_, text)| {
        while let Some(tag) = tags.next_if(|tag| tag.start < text.start) {
            end = end.max(tag.end);
        }
        lines.index_of(text.start) >= first
            && text.start >= end
            && lines.column_of(text.start, 0) < column
    })
}

/// Whether a line that would be text after a paragraph could start a block where none is before it.
fn may_start_block(line: &str) -> bool {
    // A line of white space is empty, whatever is in it.
    let line = trim_end(line);
    let text = line.trim_start_matches(' ');
    let is_line = |mark| !text.is_empty() && text.chars().all(|next| next == mark);
    line.len() - text.len() > 3 && !text.is_empty()
        || text.starts_with('<')
        || text.starts_with(|digit: char| digit.is_ascii_digit()) && is_item(text)
        || text.starts_with('[') && text.contains("]:")
        || text.contains('|')
        || is_line('-')
        || is_line('=')
}

/// Whether a line ends right after a `[` or right before a `]`. The JDK stops with an error on a reference
/// like that.
fn has_broken_bracket(text: &str) -> bool {
    let starts = |line: &str| {
        let line = line.trim_start_matches([' ', '>']);
        line.starts_with(']')
    };
    text.lines()
        .any(|line| line.trim_end().ends_with('[') || starts(line))
}

/// Whether code starts with a fence and does not end with one. A line that is added after it would be in it.
fn has_no_end(code: &str) -> bool {
    let is_fence = |line: &str| line.starts_with("```") || line.starts_with("~~~");
    let line_ends = ['\n', '\r'];
    let lines = code.trim_end_matches(line_ends).rsplit_once(line_ends);
    let end = lines.map_or("", |(_, end)| end);
    let end = end.trim_start().trim_start_matches(['/', ' ', '>']);
    is_fence(code) && !is_fence(end)
}

/// The text of the line after a node, without what is before the text there.
fn text_after(node: DocNode<'_>) -> Option<&str> {
    let root = successors(Some(node), |node| node.parent()).last()?;
    let end = node.range().to_usize().end - root.range().to_usize().start;
    let (_, line) = root.text().get(end..)?.split_once(['\n', '\r'])?;
    Some(line.trim_start().trim_start_matches(['/', ' ', '>']))
}
