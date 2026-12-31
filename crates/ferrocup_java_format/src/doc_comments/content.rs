//! What a documentation comment says, for a layout of it to be compared with the comment itself.
//!
//! It is made from the parser's tree and not from the layout, so that a word that the layout reads as
//! something else is noticed. What the style lets a layout change is not in it.

use std::fmt::Write as _;
use std::ops::Range;

use ferrocup_java_doc::{DocComment, DocElement, DocNode, DocPiece, NodeKind, PieceKind};
use ferrocup_java_lexer::{UnitValue, units};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::Offset;

use super::structure::{
    InlineKind, first_word, form_feeds_at_start, is_block_tag, name, place_in_order, sorted,
};
use super::tag_starts::{TagStart, TagStarts};
use crate::tokens::trim_end;

/// What ends a part that is not text. No comment can hold it, because a NUL is a syntax error.
const END: char = '\0';

/// What a comment says, as one text: its words with one space for any white space between them, the
/// starts and the ends of its nodes, and copied text line by line. With `sorts_tags`, it is what the
/// comment says once its block tags are in the order of the style.
pub(super) fn content(comment: &DocComment, version: JavaVersion, sorts_tags: bool) -> String {
    let mut content = Content {
        version,
        tag_starts: TagStarts::of(comment),
        space: 0..0,
        result: String::with_capacity(comment.range().to_usize().len()),
        is_spaced: false,
        line_breaks: 0,
        is_after_word: false,
        is_at_edge: true,
        is_after_break: false,
        copied: 0,
        element: None,
        joined: 0,
        left_out: None,
        is_before_name: false,
        is_hidden: false,
        tags: Vec::new(),
    };
    let mut open = vec![(comment.root(), comment.root().children_with_pieces())];
    // How many nodes are around the value of an attribute that is copied.
    let mut value = None;
    while let Some((node, rest)) = open.last_mut() {
        match rest.next() {
            Some(DocElement::Node(child)) => {
                content.start(child);
                open.push((child, child.children_with_pieces()));
            }
            Some(DocElement::Piece(piece)) => {
                let is_quote =
                    piece.kind() == PieceKind::Mark && matches!(piece.text(), "\"" | "'");
                if node.kind() == NodeKind::Attribute && is_quote && content.copied == 0 {
                    content.before_text();
                    content.copied += 1;
                    value = Some(open.len());
                }
                content.piece(piece);
            }
            None => {
                let node = *node;
                if value == Some(open.len()) {
                    content.copied -= 1;
                    value = None;
                }
                content.end(node);
                open.pop();
            }
        }
    }
    let (mut result, mut tags) = content.parts();
    for problem in comment.problems() {
        let tag = tags
            .iter_mut()
            .rfind(|tag| tag.start <= problem.range.start());
        let text = tag.map_or(&mut result, |tag| &mut tag.content);
        let _ = write!(text, "{END}{:?}", problem.kind);
    }
    let tags = tags.into_iter().map(|tag| (tag.place, tag.content));
    if sorts_tags {
        result.extend(sorted(tags.collect()));
    } else {
        result.extend(tags.map(|(_, content)| content));
    }
    let _ = write!(result, "{END}{}", deprecated_lines(comment));
    result
}

/// What is said in one block tag.
#[derive(Debug)]
struct TagContent {
    start: Offset,
    place: Option<u8>,
    content: String,
}

#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says one thing about the place that is read, and most go together"
)]
struct Content {
    version: JavaVersion,
    tag_starts: TagStarts,
    /// White space in copied text for which the layout has one space.
    space: Range<usize>,
    result: String,
    /// Whether white space came since the last text, and how many line breaks that an empty line can
    /// be made of.
    is_spaced: bool,
    line_breaks: u32,
    /// Whether the last thing that was added is a word, after which an empty line starts a paragraph.
    is_after_word: bool,
    /// Whether white space here says nothing: it is beside a part that has a line of its own.
    is_at_edge: bool,
    /// Whether the last piece ended a line of copied text, so that the next has no star before it.
    is_after_break: bool,
    /// How many of the open nodes are copied.
    copied: u32,
    /// The element whose text is copied, and how many of them are open.
    element: Option<(String, u32)>,
    /// How many of the open nodes have line breaks that say nothing.
    joined: u32,
    /// An end tag after a word or an HTML comment, which can be left out when a new part of the page is
    /// next.
    left_out: Option<String>,
    /// Whether the name of a block tag is next, after which an empty line starts no paragraph.
    is_before_name: bool,
    /// Whether the node that is read is not added.
    is_hidden: bool,
    /// The block tags: where each starts in the file and in `result`, and its place in the order.
    tags: Vec<(Offset, usize, Option<u8>)>,
}

/// Whether an element has a part of the page to itself.
fn is_block(name: &str) -> bool {
    const BLOCKS: [&str; 16] = [
        "ul",
        "ol",
        "dl",
        "li",
        "dt",
        "dd",
        "blockquote",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "pre",
        "table",
        "p",
    ];
    BLOCKS.contains(&name)
}

fn is_copied_element(name: &str) -> bool {
    matches!(name, "pre" | "table" | "code")
}

impl Content {
    /// What was read before the first block tag, and in each.
    fn parts(self) -> (String, Vec<TagContent>) {
        let mut before = self.result;
        let mut tags = Vec::new();
        for (start, at, place) in self.tags.into_iter().rev() {
            let content = before.split_off(at);
            tags.push(TagContent {
                start,
                place,
                content,
            });
        }
        tags.reverse();
        (before, tags)
    }

    /// Adds a part of the page that has lines of its own, or its start.
    fn edge(&mut self, text: &str) {
        self.left_out = None;
        self.result.push_str(text);
        self.is_after_word = false;
        self.is_spaced = false;
        self.is_at_edge = true;
        self.line_breaks = 0;
    }

    /// Adds the end tag of an item before something that does not end the item itself.
    fn end_item(&mut self) {
        if let Some(end) = self.left_out.take_if(|end| !end.ends_with("</p>")) {
            self.result.push_str(&end);
        }
    }

    /// Adds what is due before text.
    fn before_text(&mut self) {
        if self.copied > 0 || self.element.is_some() {
            return;
        }
        if self.line_breaks > 1 && self.is_after_word {
            self.end_item();
            self.edge("\n<p>");
        }
        if let Some(end) = self.left_out.take() {
            self.result.push_str(&end);
        }
        if self.is_spaced && !self.is_at_edge {
            self.result.push(' ');
        }
        self.is_spaced = false;
        self.is_at_edge = false;
        self.is_after_word = true;
        self.line_breaks = 0;
    }

    fn start(&mut self, node: DocNode<'_>) {
        let kind = node.kind();
        let is_open = self.copied > 0 || self.element.is_some();
        self.joined += u32::from(is_joined(kind));
        if matches!(kind, NodeKind::Comment | NodeKind::Description) {
            return;
        }
        if is_block_tag(node) {
            self.element = None;
            let tag = match node.kind() {
                NodeKind::BlockTag => format!("@{}", name(node)),
                _ => first_word(node).to_owned(),
            };
            let place = place_in_order(&tag);
            let at = self.result.len();
            self.tags.push((node.range().start(), at, place));
            self.edge("\n");
            self.is_before_name = true;
        }
        let name = name(node).to_ascii_lowercase();
        let is_element = matches!(kind, NodeKind::HtmlStartTag | NodeKind::HtmlEndTag);
        if is_element && !is_open && self.joined == 1 {
            let is_plain = node.children().next().is_none();
            let is_start = kind == NodeKind::HtmlStartTag;
            if is_start && is_block(&name) && !matches!(name.as_str(), "li" | "dt" | "dd") {
                self.end_item();
            }
            self.is_hidden = true;
            match name.as_str() {
                "p" if is_start && is_plain => {
                    // The first one says nothing.
                    if !self.result.is_empty() && !self.result.ends_with("\n<p>") {
                        self.edge("\n<p>");
                    }
                    return;
                }
                "p" | "li" | "dt" | "dd" if !is_start => {
                    if name != "p" || self.is_after_word && self.left_out.is_none() {
                        self.left_out = Some(format!("{END}</{name}>"));
                    }
                    return;
                }
                "br" if is_start => {
                    let end = self.left_out.take();
                    self.result.push_str(&end.unwrap_or_default());
                    self.edge("\n");
                    if is_plain {
                        self.edge("<br>\n");
                        return;
                    }
                    self.is_hidden = false;
                }
                _ => self.is_hidden = false,
            }
            if is_block(&name) {
                if is_start || !name.starts_with('h') {
                    self.edge("\n");
                } else {
                    // The end of a heading is on the line of its text, and starts no paragraph.
                    self.line_breaks = 0;
                }
            }
        }
        // It ends nothing, so the end tag waits for what is after it.
        let mut left_out = None;
        if kind == NodeKind::HtmlComment && self.joined == 1 {
            left_out = self.left_out.take();
            self.edge("\n");
        }
        if kind == NodeKind::InlineTag && InlineKind::of(node, self.version) == InlineKind::Snippet
        {
            self.end_item();
            self.edge("\n");
        }
        if self.is_copied(node) {
            self.before_text();
            self.copied += 1;
            if let Some(TagStart::Joined { space }) = self.tag_starts.get(node) {
                self.space = space.clone();
            }
        } else {
            self.before_text();
        }
        if kind == NodeKind::Snippet {
            // Its text starts with the end of the line, before which white space says nothing.
            self.result.truncate(trim_end(&self.result).len());
        }
        let _ = write!(self.result, "{END}{kind:?}{END}");
        self.left_out = left_out;
    }

    fn end(&mut self, node: DocNode<'_>) {
        let kind = node.kind();
        let is_alone = self.joined == 1;
        self.joined -= u32::from(is_joined(kind));
        if std::mem::take(&mut self.is_hidden)
            || matches!(kind, NodeKind::Comment | NodeKind::Description)
        {
            return;
        }
        self.result.push(END);
        if self.is_copied(node) {
            self.copied -= 1;
        }
        if self.copied > 0 {
            return;
        }
        let name = name(node).to_ascii_lowercase();
        let is_start = kind == NodeKind::HtmlStartTag;
        if matches!(kind, NodeKind::HtmlStartTag | NodeKind::HtmlEndTag) && is_alone {
            match &mut self.element {
                Some((open, depth)) if *open == name => {
                    // One `</code>` ends any number of `<code>`.
                    *depth = if is_start {
                        *depth + u32::from(name != "code")
                    } else {
                        *depth - 1
                    };
                    if *depth > 0 {
                        return;
                    }
                    self.element = None;
                }
                Some(_) => return,
                None if is_start && is_copied_element(&name) => {
                    self.element = Some((name, 1));
                    return;
                }
                None => {}
            }
            if is_block(&name) || is_start && name == "br" {
                self.edge("\n");
            }
        }
        let is_snippet = kind == NodeKind::InlineTag
            && InlineKind::of(node, self.version) == InlineKind::Snippet;
        if self.element.is_none()
            && (is_snippet || kind == NodeKind::HtmlComment && self.joined == 0)
        {
            let left_out = self.left_out.take();
            self.edge("\n");
            self.left_out = left_out;
        }
    }

    /// Whether the white space in a node is a part of what it says.
    fn is_copied(&self, node: DocNode<'_>) -> bool {
        match node.kind() {
            NodeKind::InlineTag => {
                InlineKind::of(node, self.version) != InlineKind::Words
                    || self.tag_starts.get(node) == Some(&TagStart::Copied)
            }
            NodeKind::HtmlComment | NodeKind::HtmlDoctype => true,
            NodeKind::Erroneous => node.text().starts_with("{@"),
            _ => false,
        }
    }

    fn piece(&mut self, piece: DocPiece<'_>) {
        let (kind, text) = (piece.kind(), piece.text());
        if self.is_hidden || kind.is_frame() {
            self.is_after_break = false;
            return;
        }
        let start = piece.range().to_usize().start;
        if self.space.contains(&start) {
            if start == self.space.start {
                self.result.push(' ');
            }
            return;
        }
        if self.copied > 0 || self.element.is_some() {
            if kind == PieceKind::LineBreak {
                self.result.truncate(trim_end(&self.result).len());
                self.result.push('\n');
            } else if self.is_after_break {
                let start = form_feeds_at_start(text);
                self.result.push_str(text.get(start..).unwrap_or_default());
            } else {
                self.result.push_str(text);
            }
            self.is_after_break = kind == PieceKind::LineBreak;
            return;
        }
        if kind == PieceKind::LineBreak {
            self.is_spaced = true;
            self.line_breaks += u32::from(self.joined == 0);
            return;
        }
        let is_blank = |character: char| matches!(character, ' ' | '\t' | '\u{C}');
        for (index, word) in text.split(is_blank).enumerate() {
            self.is_spaced |= index > 0;
            if !word.is_empty() {
                self.before_text();
                self.result.push_str(word);
            }
        }
        if kind == PieceKind::Name && std::mem::take(&mut self.is_before_name) {
            self.is_after_word = false;
        }
    }
}

/// Whether an empty line in a node starts no paragraph.
fn is_joined(kind: NodeKind) -> bool {
    !matches!(
        kind,
        NodeKind::Comment | NodeKind::Description | NodeKind::BlockTag
    )
}

/// How many lines of a comment start with `@deprecated`, as javac looks for it: after white space
/// and any run of stars, and followed by white space or by the end of the line.
fn deprecated_lines(comment: &DocComment) -> usize {
    // With no backslash before a `u` there is no escape (JLS 3.3), and most comments do not have the
    // word at all.
    let written = comment.source().as_str().get(comment.range().to_usize());
    if written.is_some_and(|text| !text.contains("\\u") && !text.contains("@deprecated")) {
        return 0;
    }
    let units = units(comment.source(), comment.range())
        .into_iter()
        .flatten();
    let text: String = units
        .map(|unit| match unit.value {
            UnitValue::Character(character) => character,
            UnitValue::Surrogate(_) => char::REPLACEMENT_CHARACTER,
        })
        .collect();
    let text = text.strip_prefix("/*").unwrap_or(&text);
    let text = text.strip_suffix("*/").unwrap_or(text);
    let is_marked = |line: &&str| {
        let blanks = [' ', '\t', '\u{C}'];
        let line = line.trim_start_matches(blanks).trim_start_matches('*');
        let line = line.trim_start_matches(blanks);
        let rest = line.strip_prefix("@deprecated");
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
    };
    text.split(['\n', '\r']).filter(is_marked).count()
}
