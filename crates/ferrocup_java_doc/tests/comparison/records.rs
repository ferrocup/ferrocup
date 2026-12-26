//! Ferrocup's tree in the JDK's terms: the nodes that the JDK of a version gives for it.

use ferrocup_java_doc::{DocComment, DocElement, DocNode, DocPiece, NodeKind, PieceKind};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::answers::Record;

/// The records of a comment, or none when nothing is in it.
pub(crate) fn records(comment: &DocComment, version: JavaVersion) -> Vec<Record<'static>> {
    let mut writer = Writer {
        version: version.number(),
        text: match comment.root().pieces().next().map(DocPiece::kind) {
            Some(PieceKind::LineMarker) => "MARKDOWN",
            _ => "TEXT",
        },
        records: Vec::new(),
    };
    for child in comment.root().children() {
        match child.kind() {
            NodeKind::BlockTag => writer.block_tag(child),
            _ => writer.content(child, 1),
        }
    }
    let mut start = writer.records.first().and_then(|first| first.start);
    if writer.text == "MARKDOWN" {
        // The marker of an item before a tag is in the comment, and in none of its nodes.
        let mut pieces = comment.root().pieces();
        let marker = pieces.find(|piece| piece.kind() == PieceKind::Mark);
        let marker = marker.map(|marker| offsets(marker.range()).0);
        start = start.map(|start| marker.map_or(start, |marker| marker.min(start)));
    }
    let last = writer.records.iter().rfind(|record| record.depth == 1);
    let end = last.and_then(|last| last.end);
    if start.is_some() {
        writer.records.insert(
            0,
            Record {
                depth: 0,
                start,
                end,
                kind: "DOC_COMMENT",
            },
        );
    }
    writer.records
}

struct Writer {
    version: u8,
    /// What the JDK calls the text of a description.
    text: &'static str,
    records: Vec<Record<'static>>,
}

impl Writer {
    fn add(&mut self, depth: usize, start: usize, end: usize, kind: &'static str) {
        self.records.push(Record {
            depth,
            start: Some(start),
            end: Some(end),
            kind,
        });
    }

    fn node(&mut self, node: DocNode<'_>, depth: usize, kind: &'static str) {
        let (start, end) = offsets(node.range());
        self.add(depth, start, end, kind);
    }

    /// The nodes of a description, or a node that stands where one would.
    fn content(&mut self, node: DocNode<'_>, depth: usize) {
        if node.kind() == NodeKind::Description {
            self.children(node, depth);
        } else {
            self.child(node, depth);
        }
    }

    /// The nodes in a node, and each run of text between them.
    fn children(&mut self, node: DocNode<'_>, depth: usize) {
        let mut text = None;
        self.runs(node, depth, &mut text);
        if let Some((start, end)) = text {
            self.add(depth, start, end, self.text);
        }
    }

    /// The nodes in a node, and each run of text before one of them. `text` is the run so far.
    fn runs(&mut self, node: DocNode<'_>, depth: usize, text: &mut Option<(usize, usize)>) {
        for element in node.children_with_pieces() {
            match element {
                DocElement::Piece(piece) => {
                    let (start, end) = offsets(piece.range());
                    *text = Some((text.map_or(start, |(start, _)| start), end));
                }
                // What is Markdown is text to the JDK.
                DocElement::Node(node)
                    if self.text == "MARKDOWN"
                        && !matches!(
                            node.kind(),
                            NodeKind::InlineTag | NodeKind::Escape | NodeKind::Erroneous
                        ) =>
                {
                    self.runs(node, depth, text);
                }
                DocElement::Node(node) => {
                    if let Some((start, end)) = text.take() {
                        self.add(depth, start, end, self.text);
                    }
                    self.child(node, depth);
                }
            }
        }
    }

    fn child(&mut self, node: DocNode<'_>, depth: usize) {
        match node.kind() {
            NodeKind::InlineTag => self.inline_tag(node, depth),
            NodeKind::Reference => self.node(node, depth, "REFERENCE"),
            NodeKind::Attribute => {
                let (start, _) = offsets(node.range());
                self.add(depth, start, start + trimmed(node), "ATTRIBUTE");
                self.value(node, depth + 1);
            }
            NodeKind::HtmlStartTag => {
                self.node(node, depth, "START_ELEMENT");
                for attribute in node.children() {
                    self.child(attribute, depth + 1);
                }
            }
            NodeKind::HtmlEndTag => self.node(node, depth, "END_ELEMENT"),
            NodeKind::HtmlComment => self.node(node, depth, "COMMENT"),
            NodeKind::HtmlDoctype => self.node(node, depth, "DOC_TYPE"),
            NodeKind::Entity => self.node(node, depth, "ENTITY"),
            NodeKind::Escape => self.node(node, depth, "ESCAPE"),
            NodeKind::Erroneous => {
                let (start, _) = offsets(node.range());
                self.add(depth, start, start + trimmed(node), "ERRONEOUS");
            }
            NodeKind::Description => self.children(node, depth),
            NodeKind::Snippet => self.snippet(node, depth),
            kind => panic!("{kind:?} in a node"),
        }
    }

    /// The text of a snippet, which starts on the line after the `:`.
    fn snippet(&mut self, body: DocNode<'_>, depth: usize) {
        let mut pieces = body.pieces().peekable();
        let mut start = offsets(body.range()).0;
        for kind in [
            PieceKind::LineBreak,
            PieceKind::Margin,
            PieceKind::LineMarker,
            PieceKind::Margin,
        ] {
            if let Some(piece) = pieces.next_if(|piece| piece.kind() == kind) {
                (_, start) = offsets(piece.range());
            }
        }
        self.add(depth, start, offsets(body.range()).1, "TEXT");
    }

    /// The value of an attribute: what is after its `=`, without its quotes.
    fn value(&mut self, node: DocNode<'_>, depth: usize) {
        let mut text: Option<(usize, usize)> = None;
        let mut is_value = false;
        let mut is_quoted = false;
        for element in node.children_with_pieces() {
            match element {
                DocElement::Piece(piece) if piece.kind() == PieceKind::Mark => {
                    is_quoted |= is_value;
                    is_value = true;
                }
                DocElement::Piece(piece) => {
                    let is_space = piece.kind() != PieceKind::Text && !is_quoted;
                    if is_value && !is_space {
                        let (start, end) = offsets(piece.range());
                        text = Some((text.map_or(start, |(start, _)| start), end));
                    }
                }
                DocElement::Node(node) => {
                    if let Some((start, end)) = text.take() {
                        self.add(depth, start, end, "TEXT");
                    }
                    self.child(node, depth);
                }
            }
        }
        if let Some((start, end)) = text {
            self.add(depth, start, end, "TEXT");
        }
    }

    fn block_tag(&mut self, tag: DocNode<'_>) {
        let kind = self.block_kind(name(tag));
        let index = self.records.len();
        self.node(tag, 1, kind);
        let mut names = 0;
        let mut text: Option<(usize, usize)> = None;
        for element in tag.children_with_pieces() {
            match element {
                DocElement::Piece(piece) if piece.kind() == PieceKind::Name => {
                    names += 1;
                    if names > 1 {
                        let (start, end) = offsets(piece.range());
                        self.add(2, start, end, "IDENTIFIER");
                    }
                }
                DocElement::Piece(piece) if piece.kind() == PieceKind::Text => {
                    let (start, end) = offsets(piece.range());
                    text = Some((text.map_or(start, |(start, _)| start), end));
                }
                DocElement::Piece(_) => {}
                DocElement::Node(node) => {
                    if let Some((start, end)) = text.take() {
                        self.add(2, start, end, "TEXT");
                    }
                    self.content(node, 2);
                }
            }
        }
        if let Some((start, end)) = text {
            self.add(2, start, end, "TEXT");
        }
        // The white space after what the tag took is outside, unless a tag that is not closed has it.
        let last = self.records[index + 1..]
            .iter()
            .rfind(|record| record.depth == 2);
        let end = offsets(tag.range()).0 + trimmed(tag);
        self.records[index].end = last.and_then(|last| last.end).max(Some(end));
    }

    fn block_kind(&self, name: &str) -> &'static str {
        match name {
            "author" => "AUTHOR",
            "deprecated" => "DEPRECATED",
            "exception" => "EXCEPTION",
            "hidden" if self.version >= 9 => "HIDDEN",
            "param" => "PARAM",
            "provides" if self.version >= 9 => "PROVIDES",
            "return" => "RETURN",
            "see" => "SEE",
            "serial" => "SERIAL",
            "serialData" => "SERIAL_DATA",
            "serialField" => "SERIAL_FIELD",
            "since" => "SINCE",
            "spec" if self.version >= 20 => "SPEC",
            "throws" => "THROWS",
            "uses" if self.version >= 9 => "USES",
            "version" => "VERSION",
            _ => "UNKNOWN_BLOCK_TAG",
        }
    }

    fn inline_tag(&mut self, tag: DocNode<'_>, depth: usize) {
        let kind = match name(tag) {
            "code" => "CODE",
            "docRoot" => "DOC_ROOT",
            "index" if self.version >= 9 => "INDEX",
            "inheritDoc" => "INHERIT_DOC",
            "link" => "LINK",
            "linkplain" => "LINK_PLAIN",
            "literal" => "LITERAL",
            "return" if self.version >= 16 => "RETURN",
            "snippet" if self.version >= 18 => "SNIPPET",
            "summary" if self.version >= 10 => "SUMMARY",
            "systemProperty" if self.version >= 12 => "SYSTEM_PROPERTY",
            "value" => "VALUE",
            _ => "UNKNOWN_INLINE_TAG",
        };
        self.node(tag, depth, kind);
        match kind {
            "CODE" | "LITERAL" | "UNKNOWN_INLINE_TAG" => self.raw_text(tag, depth + 1, kind),
            "SYSTEM_PROPERTY" => {}
            _ => {
                let mut text: Option<(usize, usize)> = None;
                for element in tag.children_with_pieces() {
                    match element {
                        DocElement::Piece(piece) if piece.kind() == PieceKind::Text => {
                            let (start, end) = offsets(piece.range());
                            text = Some((text.map_or(start, |(start, _)| start), end));
                        }
                        DocElement::Piece(_) => {}
                        DocElement::Node(node) => {
                            if let Some((start, end)) = text.take() {
                                self.add(depth + 1, start, end, "TEXT");
                            }
                            self.content(node, depth + 1);
                        }
                    }
                }
                if let Some((start, end)) = text {
                    self.add(depth + 1, start, end, "TEXT");
                }
                // The JDK gives an erroneous node also when a tag is not closed and nothing is in it.
                let is_closed = tag.pieces().any(|piece| piece.text() == "}");
                if !is_closed
                    && !tag
                        .children()
                        .any(|node| node.kind() == NodeKind::Erroneous)
                {
                    let (_, end) = offsets(tag.range());
                    self.add(depth + 1, end, end, "ERRONEOUS");
                }
            }
        }
    }

    /// The text of a tag that is not read further, which the JDK gives also when it is empty.
    fn raw_text(&mut self, tag: DocNode<'_>, depth: usize, kind: &str) {
        let pieces: Vec<_> = tag.descendants().flat_map(DocNode::pieces).collect();
        // After the `{@` and the name, up to the `}`.
        let text = pieces.get(2..pieces.len() - 1).expect("a tag has a name");
        let (end, _) = offsets(pieces[pieces.len() - 1].range());
        let mut start = end;
        let skips_all = kind == "UNKNOWN_INLINE_TAG" || self.version <= SKIPS_ALL_SPACE;
        for (index, piece) in text.iter().enumerate() {
            let (from, to) = offsets(piece.range());
            let is_space = piece.kind() != PieceKind::Text;
            if skips_all && is_space {
                continue;
            }
            let skips_one = index == 0 && piece.text().starts_with(' ');
            start = if skips_one { from + 1 } else { from };
            if start < to {
                break;
            }
        }
        self.add(depth, start, end, "TEXT");
    }
}

/// The newest JDK that leaves out all the white space before the text of `{@code}` and `{@literal}`.
/// Those after it leave out one space.
const SKIPS_ALL_SPACE: u8 = 8;

/// The name of a tag.
fn name(tag: DocNode<'_>) -> &str {
    let mut pieces = tag.pieces();
    let name = pieces.find(|piece| piece.kind() == PieceKind::Name);
    name.expect("a tag has a name").text()
}

/// How long a node is without the white space at its end.
fn trimmed(node: DocNode<'_>) -> usize {
    let (start, _) = offsets(node.range());
    let last = node
        .descendants()
        .flat_map(DocNode::pieces)
        .filter(|piece| {
            !matches!(
                piece.kind(),
                PieceKind::Whitespace
                    | PieceKind::LineBreak
                    | PieceKind::Margin
                    | PieceKind::LineMarker
            )
        })
        .map(|piece| offsets(piece.range()).1)
        .max();
    last.expect("a node is not white space alone") - start
}

/// Whether what both sides are compared without is white space, or the frame of the comment. Text that
/// Ferrocup reads as that would be missed by nothing else.
pub(crate) fn check_frame(comment: &DocComment) -> Result<(), String> {
    let first = comment.root().pieces().next().map(DocPiece::kind);
    let is_markdown = first == Some(PieceKind::LineMarker);
    for piece in comment.pieces() {
        let text = piece.text();
        let is_right = match piece.kind() {
            PieceKind::Margin | PieceKind::Whitespace | PieceKind::LineBreak => {
                let is_star = |c| c == '*' && !is_markdown && piece.kind() == PieceKind::Margin;
                let mut text = translated(text).chars().collect::<Vec<_>>();
                text.retain(|c| !c.is_whitespace() && !is_star(*c));
                text.is_empty()
            }
            PieceKind::LineMarker => text == "///",
            _ => true,
        };
        if !is_right {
            return Err(format!("{text:?} is {:?}", piece.kind()));
        }
    }
    Ok(())
}

/// The text with each Unicode escape translated (JLS 3.3).
pub(crate) fn translated(text: &str) -> String {
    let mut translated = String::new();
    let mut rest = text;
    while let Some(next) = rest.chars().next() {
        let after = rest
            .strip_prefix("\\u")
            .map(|after| after.trim_start_matches('u'));
        let digits = after.and_then(|after| after.split_at_checked(4));
        let value = digits.and_then(|(digits, _)| u32::from_str_radix(digits, 16).ok());
        let value = value.and_then(char::from_u32);
        if let (Some(value), Some((_, after))) = (value, digits) {
            translated.push(value);
            rest = after;
        } else {
            translated.push(next);
            rest = &rest[next.len_utf8()..];
            // A backslash after another one starts no escape.
            if next == '\\'
                && let Some(after) = rest.strip_prefix('\\')
            {
                translated.push('\\');
                rest = after;
            }
        }
    }
    translated
}

pub(crate) fn offsets(range: TextRange) -> (usize, usize) {
    (range.start().to_usize(), range.end().to_usize())
}
