//! The white space between the name of `{@code` or `{@literal` and the text of the tag.
//!
//! The documentation tool leaves one space out there, and puts any other white space on the page. That
//! shows only when no white space is before it, so a line can end there in `a {@code b}` and not in
//! `(a {@code b})` where the tag is right after the `(`. JDK 9 and later do it, and JDK 8 has none of the
//! white space on the page.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use ferrocup_java_doc::{DocComment, DocNode, NodeKind, PieceKind};

use super::markdown::is_line_break;
use super::structure::{is_blank, is_in_attribute, name};

/// How a tag starts whose white space takes more than its kind to lay out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TagStart {
    /// The text of a `{@code}` is on the line after the name, and comes up to it. The page stays the same.
    Joined {
        /// What is between the two.
        space: Range<usize>,
    },
    /// The text of a `{@literal}`, or its `}`, that starts here stays on the line of the name, after one space.
    Bound { text: usize },
    /// A `{@literal}` that is copied, because its white space shows.
    Copied,
}

/// The tags of a comment that have a [`TagStart`], by where they start.
#[derive(Debug, Default)]
pub(super) struct TagStarts(BTreeMap<usize, TagStart>);

impl TagStarts {
    pub(super) fn of(comment: &DocComment) -> Self {
        let is_read = |node: &DocNode<'_>| {
            node.kind() == NodeKind::InlineTag && matches!(name(*node), "code" | "literal")
        };
        let mut tags = comment.nodes().filter(is_read).peekable();
        let mut starts = BTreeMap::new();
        if tags.peek().is_none() {
            return Self(starts);
        }
        let after_space = after_space(comment);
        for tag in tags {
            let start = tag.range().to_usize().start;
            let is_after_space = after_space.contains(&start) && !is_at_start_of_other(tag);
            starts.extend(tag_start(tag, is_after_space).map(|kind| (start, kind)));
        }
        Self(starts)
    }

    pub(super) fn get(&self, tag: DocNode<'_>) -> Option<&TagStart> {
        self.0.get(&tag.range().to_usize().start)
    }
}

/// Where the inline tags are that have white space before them, or that start a line or a part of the page.
fn after_space(comment: &DocComment) -> BTreeSet<usize> {
    let blocks = comment.nodes().filter(|node| is_block(*node));
    let block_ends: BTreeSet<usize> = blocks.map(|node| node.range().to_usize().end).collect();
    let mut after_space = BTreeSet::new();
    let mut is_after_space = true;
    for piece in comment.pieces() {
        let start = piece.range().to_usize().start;
        let is_tag = piece.kind() == PieceKind::Mark && piece.text().starts_with("{@");
        if is_tag && (is_after_space || block_ends.contains(&start)) {
            after_space.insert(start);
        }
        is_after_space = piece.kind().is_frame()
            || matches!(piece.kind(), PieceKind::Whitespace | PieceKind::LineBreak)
            || piece.text().ends_with(is_blank);
    }
    after_space
}

/// Whether the page has a new line after an element or a tag, wherever the lines of the comment end.
fn is_block(node: DocNode<'_>) -> bool {
    let name = name(node).to_ascii_lowercase();
    match node.kind() {
        NodeKind::InlineTag => name == "snippet",
        // The other elements of a line in Markdown get no line of their own.
        NodeKind::HtmlInline => is_line_break(node.text()),
        NodeKind::HtmlStartTag => matches!(
            name.as_str(),
            "p" | "br"
                | "li"
                | "dt"
                | "dd"
                | "ul"
                | "ol"
                | "dl"
                | "blockquote"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
        ),
        NodeKind::HtmlEndTag => matches!(
            name.as_str(),
            "ul" | "ol"
                | "dl"
                | "blockquote"
                | "pre"
                | "table"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
        ),
        _ => false,
    }
}

/// Whether the white space before a tag can be some that the page does not have: that before the label of
/// a link or a `@see`, or in an attribute. A `{@return}` has text of its own before what is in it.
fn is_at_start_of_other(tag: DocNode<'_>) -> bool {
    let mut around = std::iter::successors(tag.parent(), |node| node.parent());
    is_in_attribute(tag)
        || is_first_in_label(tag)
        || around.any(|node| node.kind() == NodeKind::InlineTag && name(node) != "return")
}

/// Whether a tag is the first thing after the reference of a `@see`. The page can have a reference that is
/// not found with nothing after it.
fn is_first_in_label(tag: DocNode<'_>) -> bool {
    // In Markdown the label is a description with paragraphs.
    let mut around = std::iter::successors(tag.parent(), |node| node.parent())
        .skip_while(|node| matches!(node.kind(), NodeKind::Paragraph | NodeKind::Description));
    let see = around.next().filter(|around| name(*around) == "see");
    let Some((see, reference)) = see.and_then(|see| Some((see, see.children().next()?))) else {
        return false;
    };
    let end = reference.range().end();
    let mut between = see
        .pieces()
        .skip_while(|piece| piece.range().start() < end)
        .take_while(|piece| piece.range().start() < tag.range().start());
    reference.kind() == NodeKind::Reference
        && between.all(|piece| {
            piece.kind().is_frame()
                || piece.kind() == PieceKind::LineBreak
                || piece.text().trim_matches(is_blank).is_empty()
        })
}

fn tag_start(tag: DocNode<'_>, is_after_space: bool) -> Option<TagStart> {
    let mut pieces = tag
        .pieces()
        .skip_while(|piece| piece.kind() != PieceKind::Name);
    let space_start = pieces.next()?.range().to_usize().end;
    let mut line_breaks = 0;
    let mut blanks = 0;
    let text = pieces.find(|piece| {
        line_breaks += usize::from(piece.kind() == PieceKind::LineBreak);
        blanks += match piece.kind() {
            PieceKind::Whitespace => piece.text().len(),
            _ => 0,
        };
        !piece.kind().is_frame()
            && !matches!(piece.kind(), PieceKind::Whitespace | PieceKind::LineBreak)
    })?;
    let range = text.range().to_usize();
    let has_space = range.start > space_start;
    let has_text = range.end < tag.range().to_usize().end;
    // What has nothing but white space in it can be empty to the documentation tool without that.
    let shows = !is_after_space || !has_text;
    match (name(tag), shows) {
        _ if !has_space => None,
        ("code", false) if line_breaks == 1 => Some(TagStart::Joined {
            space: space_start..range.start,
        }),
        ("literal", true) if line_breaks == 0 && blanks == 1 && text_is_after_space(tag) => {
            Some(TagStart::Bound { text: range.start })
        }
        ("literal", true) => Some(TagStart::Copied),
        _ => None,
    }
}

/// Whether the character after the name of a tag is a space, and not a tab.
fn text_is_after_space(tag: DocNode<'_>) -> bool {
    tag.text()
        .strip_prefix("{@literal")
        .is_some_and(|text| text.starts_with(' '))
}
