//! What a Markdown comment says, for a layout of it to be compared with the comment itself.
//!
//! It is made from the parser's tree and not from the layout: the nodes, the words with one space for any
//! white space between them, and copied text line by line.

use std::fmt::Write as _;

use ferrocup_java_doc::{DocComment, DocElement, DocNode, NodeKind, PieceKind};
use ferrocup_java_version::JavaVersion;

use super::super::slice;
use super::super::structure::{InlineKind, is_blank, name, place_in_order, sorted};
use super::super::tag_starts::TagStart;
use super::lines::CommentLines;
use super::summary::Summary;
use super::words::without_quotes;
use crate::tokens::trim_end;

/// What marks a node. No comment can hold it, because a NUL is a syntax error.
const MARK: char = '\0';

/// What a comment says. With `sorts_tags`, it is what the comment says once its block tags are in the
/// order of the style.
pub(in super::super) fn content(
    comment: &DocComment,
    version: JavaVersion,
    sorts_tags: bool,
) -> String {
    let mut content = Content {
        lines: CommentLines::of(comment),
        version,
        parts: vec![Part::default()],
        is_spaced: false,
        line_breaks: 0,
        starts_line: true,
        lists: 0,
        quotes: 0,
        tags: 0,
    };
    let mut open = vec![(comment.root(), comment.root().children_with_pieces())];
    while let Some((node, rest)) = open.last_mut() {
        match rest.next() {
            Some(DocElement::Node(child)) => {
                if !content.start(child) {
                    open.push((child, child.children_with_pieces()));
                }
            }
            Some(DocElement::Piece(piece)) => content.piece(piece.kind(), piece.text()),
            None => {
                let node = *node;
                content.end(node);
                open.pop();
            }
        }
    }
    for problem in comment.problems() {
        let start = problem.range.to_usize().start;
        let part = content.parts.iter_mut().rfind(|part| part.start <= start);
        if let Some(part) = part {
            let _ = write!(part.text, "{MARK}{:?}", problem.kind);
        }
    }
    if let Some(description) = content.parts.first_mut() {
        let _ = write!(
            description.text,
            "{MARK}{}",
            Summary::of(comment, &content.lines).shape
        );
    }
    let mut parts = content.parts.into_iter();
    let mut result = parts.next().unwrap_or_default().text;
    let tags = parts.map(|part| (part.place, part.text));
    if sorts_tags {
        result.extend(sorted(tags.collect()));
    } else {
        result.extend(tags.map(|(_, text)| text));
    }
    result
}

/// The description, or a block tag.
#[derive(Debug, Default)]
struct Part {
    /// Where it starts in the file. The description starts before all.
    start: usize,
    place: Option<u8>,
    text: String,
}

#[derive(Debug)]
struct Content<'t> {
    lines: CommentLines<'t>,
    version: JavaVersion,
    parts: Vec<Part>,
    /// Whether white space came since the last text.
    is_spaced: bool,
    /// How many lines ended since then.
    line_breaks: u32,
    /// Whether nothing but the marks of quotes came on this line.
    starts_line: bool,
    lists: usize,
    quotes: usize,
    /// How many inline tags are open. The marks of quotes are text in those.
    tags: usize,
}

/// Whether a node is a reference that is the label of a link, or in a quote such a link itself. The JDK
/// takes the line breaks in those for something else than white space.
fn is_reference_of_link(node: DocNode<'_>, quotes: usize) -> bool {
    let is_reference = |node: DocNode<'_>| node.kind() == NodeKind::Reference;
    let is_link = |node: DocNode<'_>| matches!(node.kind(), NodeKind::Link | NodeKind::Image);
    is_reference(node) && node.parent().is_some_and(is_link)
        || quotes > 0 && is_link(node) && node.children().any(is_reference)
}

/// Whether an HTML tag is a `<br>`.
pub(in super::super) fn is_line_break(tag: &str) -> bool {
    let tag = tag.trim_start_matches('<').trim_end_matches(['>', '/']);
    let name = tag.split_whitespace().next();
    name.is_some_and(|name| name.eq_ignore_ascii_case("br"))
}

/// Whether a node ends with a mark, as code does that a fence ends. One that is four columns in is text of the
/// code.
fn ends_with_mark(node: DocNode<'_>) -> bool {
    let is_layout = |kind: PieceKind| {
        kind.is_frame() || matches!(kind, PieceKind::LineBreak | PieceKind::Whitespace)
    };
    let pieces = node.pieces().filter(|piece| !is_layout(piece.kind()));
    pieces
        .last()
        .is_some_and(|last| last.kind() == PieceKind::Mark)
}

fn is_block(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Paragraph
            | NodeKind::Heading
            | NodeKind::BlockQuote
            | NodeKind::List
            | NodeKind::ListItem
            | NodeKind::CodeBlock
            | NodeKind::HtmlBlock
            | NodeKind::ThematicBreak
            | NodeKind::Table
            | NodeKind::TableRow
            | NodeKind::LinkDefinition
    )
}

impl<'t> Content<'t> {
    fn add(&mut self, text: &str) {
        if let Some(part) = self.parts.last_mut() {
            part.text.push_str(text);
        }
    }

    /// Adds what is before a text that is no node.
    fn before_text(&mut self) {
        if self.is_spaced {
            self.add(" ");
        }
        self.after_text();
    }

    /// Whether the white space in an inline tag is a part of what it says.
    fn is_copied(&self, tag: DocNode<'_>) -> bool {
        InlineKind::of(tag, self.version) != InlineKind::Words
            || self.lines.tag_starts.get(tag) == Some(&TagStart::Copied)
    }

    fn after_text(&mut self) {
        self.is_spaced = false;
        self.line_breaks = 0;
        self.starts_line = false;
    }

    /// Adds the start of a node. Gives whether all of the node was added.
    fn start(&mut self, node: DocNode<'t>) -> bool {
        let kind = node.kind();
        let range = node.range().to_usize();
        match kind {
            NodeKind::Comment | NodeKind::Description => return false,
            NodeKind::BlockTag => {
                self.parts.push(Part {
                    start: range.start,
                    place: place_in_order(&format!("@{}", name(node))),
                    text: String::new(),
                });
                self.after_text();
            }
            NodeKind::HardBreak => {
                self.add(&format!("{MARK}{kind:?}{MARK}"));
                self.after_text();
                self.starts_line = true;
                return true;
            }
            _ => {}
        }
        if is_block(kind) {
            // In a list, an empty line puts space between the items on the page.
            if self.lists > 0 && self.line_breaks > 1 {
                self.add("\n\n");
            }
            self.after_text();
        } else {
            self.before_text();
        }
        self.add(&format!("{MARK}{kind:?}{MARK}"));
        let is_shown = matches!(kind, NodeKind::CodeBlock | NodeKind::HtmlBlock);
        let is_tag = matches!(kind, NodeKind::InlineTag | NodeKind::Erroneous);
        if is_shown {
            let column = self.lines.column_of(range.start, self.quotes);
            let texts = self.lines.texts(&range, self.quotes);
            for (index, (columns, line)) in texts.into_iter().enumerate() {
                let text = slice(self.lines.source(), line);
                let columns = if index == 0 {
                    columns
                } else {
                    columns.saturating_sub(column)
                };
                let columns = if text.is_empty() { 0 } else { columns };
                self.add(&format!("\n{}{text}", " ".repeat(columns)));
            }
            self.add(if ends_with_mark(node) { "\nend" } else { "" });
        } else if matches!(kind, NodeKind::CodeSpan | NodeKind::HtmlInline)
            || is_reference_of_link(node, self.quotes)
        {
            let texts = self.lines.texts(&range, self.quotes);
            for (_, line) in texts {
                self.add("\n");
                self.add(slice(self.lines.source(), line));
            }
        } else if is_tag && self.is_copied(node) {
            let mut text = range.clone();
            if let Some(TagStart::Joined { space }) = self.lines.tag_starts.get(node) {
                text.start = space.end;
                let name = range.start..space.start;
                // The layout can have one space there.
                self.add(&format!("\n{} ", slice(self.lines.source(), name)));
            } else {
                self.add("\n");
            }
            for (index, line) in self.lines.parts(&text).into_iter().enumerate() {
                self.add(if index > 0 { "\n" } else { "" });
                self.add(slice(self.lines.source(), line));
            }
        } else {
            self.lists += usize::from(kind == NodeKind::List);
            self.quotes += usize::from(kind == NodeKind::BlockQuote);
            self.tags += usize::from(is_tag);
            return false;
        }
        self.add(&MARK.to_string());
        self.after_text();
        // The JDK reads no Markdown on the line that a snippet ends on.
        if kind == NodeKind::InlineTag && name(node) == "snippet" {
            let end = self.lines.end_of(range.end);
            let after = slice(self.lines.source(), range.end..end);
            self.add(if after.trim_matches(is_blank).is_empty() {
                "\n"
            } else {
                ""
            });
            // An item ends after one to the JDK, so such a line is code.
            if self.lists > 0 && self.lines.has_far_line_after(range.end) {
                self.add("far");
            }
        }
        // White space after a `<br>` says nothing.
        self.is_spaced = kind == NodeKind::HtmlInline && is_line_break(node.text());
        true
    }

    fn end(&mut self, node: DocNode<'t>) {
        let kind = node.kind();
        if matches!(kind, NodeKind::Comment | NodeKind::Description) {
            return;
        }
        self.add(&MARK.to_string());
        self.lists -= usize::from(kind == NodeKind::List);
        self.quotes -= usize::from(kind == NodeKind::BlockQuote);
        self.tags -= usize::from(matches!(kind, NodeKind::InlineTag | NodeKind::Erroneous));
    }

    fn piece(&mut self, kind: PieceKind, text: &str) {
        match kind {
            PieceKind::LineBreak => {
                self.is_spaced = true;
                self.line_breaks += 1;
                self.starts_line = true;
            }
            PieceKind::Whitespace => self.is_spaced = true,
            _ if kind.is_frame() => {}
            _ => {
                // The marks of a quote say nothing that its node does not say.
                let is_quote = kind == PieceKind::Mark
                    && self.starts_line
                    && self.quotes > 0
                    && self.tags == 0;
                let text = if is_quote { without_quotes(text) } else { text };
                if text.is_empty() {
                    return;
                }
                self.before_text();
                // A form feed or a tab at the end of a line is in some pieces, and goes.
                self.add(trim_end(text));
            }
        }
    }
}
