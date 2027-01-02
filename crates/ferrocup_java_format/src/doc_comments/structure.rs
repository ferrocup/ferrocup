//! What a documentation comment is made of, as its layout sees it: words, block tags, and the HTML
//! elements that have a place of their own.

use std::ops::Range;

use ferrocup_java_doc::{DocComment, DocNode, DocPiece, DocProblemKind, NodeKind, PieceKind};
use ferrocup_java_lexer::{UnitValue, units};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, TextRange, text_width};

use super::slice;
use super::tag_starts::{TagStart, TagStarts};
use crate::tokens::trim_end;

/// A part of the comment, in its order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub(super) kind: PartKind,
    /// Its lines, as places in the file. Only a word that is copied, and a [`PartKind::Block`] or a
    /// [`PartKind::Comment`], can have more than one.
    pub(super) lines: Vec<Range<usize>>,
    /// The columns that it takes, if it has one line.
    pub(super) width: usize,
    /// Whether white space is before it.
    pub(super) is_spaced: bool,
    /// Whether an empty line is before it.
    pub(super) is_apart: bool,
    pub(super) line_start: LineStart,
}

/// Whether a part can start a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LineStart {
    Any,
    /// It is a word that starts with `@`, which would start a block tag there.
    AtSign,
    /// It is in an inline tag, and stays on the line of the word before it: the text of a tag beside
    /// its name, or what is between a `{@` and an `@` that could end the tag.
    AfterName,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PartKind {
    /// Text without white space, or with white space that is copied.
    Word,
    /// The `@` and the name of a block tag.
    Tag,
    /// `<p>`. A plain one has no attributes.
    Paragraph {
        is_plain: bool,
    },
    /// `</p>`.
    ParagraphEnd,
    /// `</li>`, `</dt>` or `</dd>`.
    ItemEnd,
    /// `<br>`. A plain one has no attributes.
    Break {
        is_plain: bool,
    },
    /// `<ul>`, `<ol>` or `<dl>`.
    ListStart,
    ListEnd,
    /// `<li>`, `<dt>` or `<dd>`.
    Item,
    QuoteStart,
    QuoteEnd,
    HeadingStart,
    HeadingEnd,
    /// Preformatted text, a table or a snippet, which is copied.
    Block,
    /// An HTML comment, which is copied.
    Comment,
}

/// The parts of a comment.
#[derive(Debug)]
pub(super) struct Structure {
    pub(super) parts: Vec<Part>,
    pub(super) has_margin: bool,
}

/// An element whose text is copied, while its end is looked for.
#[derive(Debug)]
struct Open<'t> {
    name: String,
    start: usize,
    /// The node that it is in, which its end has to be in too.
    around: Option<DocNode<'t>>,
    /// How many of them are open. `<code>` does not nest.
    depth: usize,
}

/// What the nodes of a comment say about the places in it. Each list is in the order of the file.
#[derive(Debug, Default)]
struct Marks {
    /// The parts that are no words.
    places: Vec<(Range<usize>, PartKind)>,
    /// What is copied as a part of the words around it.
    copied: Vec<Range<usize>>,
    /// What an empty line does not part.
    joined: Vec<Range<usize>>,
    /// Where the words start that stay on the line of the word before them.
    bound: Vec<usize>,
    /// From the `{@` of a tag to the last `@` in it, where no line may end.
    unbroken: Vec<Range<usize>>,
}

impl Structure {
    /// The parts of a comment, or `None` when it cannot be laid out: something in it is wrong in a way
    /// that joining its lines could change, or a place in it has a meaning that a layout could lose.
    pub(super) fn of(comment: &DocComment, version: JavaVersion) -> Option<Self> {
        let source = comment.source();
        let text = translated(source, comment.range())?;
        if has_unusual_space(&text, version)
            || version < JavaVersion::JAVA_16 && has_at_sign_in_value(&text)
            || comment
                .problems()
                .iter()
                .any(|problem| stops(problem.kind, slice(source, problem.range.to_usize())))
        {
            return None;
        }
        // The comment is laid out on a line of its own, where this white space is no content.
        let has_margin = version >= JavaVersion::JAVA_25;
        let marks = Reader::read(comment, version)?;
        Scan {
            text: source.as_str(),
            lines: lines(comment),
            marks,
            has_margin,
        }
        .parts()
        .map(|parts| Self { parts, has_margin })
    }
}

impl Structure {
    /// Puts the block tags in the order of the style, each with all that is in it.
    pub(super) fn sort_tags(&mut self, source: &SourceText) {
        let mut parts = std::mem::take(&mut self.parts).into_iter().peekable();
        while let Some(part) = parts.next_if(|part| part.kind != PartKind::Tag) {
            self.parts.push(part);
        }
        let mut tags = Vec::new();
        while let Some(tag) = parts.next() {
            let name = tag.lines.first().map(|line| slice(source, line.clone()));
            let place = place_in_order(name.unwrap_or_default());
            let mut parts_of_tag = vec![tag];
            while let Some(part) = parts.next_if(|part| part.kind != PartKind::Tag) {
                parts_of_tag.push(part);
            }
            tags.push((place, parts_of_tag));
        }
        self.parts.extend(sorted(tags).into_iter().flatten());
    }
}

/// The place of a block tag in the order of the style (§7.1.3), or `None` for any other tag.
pub(super) fn place_in_order(tag: &str) -> Option<u8> {
    match tag {
        "@param" => Some(0),
        "@return" => Some(1),
        // The two are one tag to the documentation tool.
        "@throws" | "@exception" => Some(2),
        "@deprecated" => Some(3),
        _ => None,
    }
}

/// Block tags, those that have a place in the order together, where the first of them stood. The others
/// come before and after them in their old order.
pub(super) fn sorted<T>(mut tags: Vec<(Option<u8>, T)>) -> Vec<T> {
    let is_moved = |(place, _): &(Option<u8>, T)| place.is_some();
    let first = tags.iter().position(is_moved).unwrap_or(tags.len());
    if let Some(tags) = tags.get_mut(first..) {
        // The sort is stable, and one without a place goes after all that have one.
        tags.sort_by_key(|(place, _)| place.unwrap_or(u8::MAX));
    }
    tags.into_iter().map(|(_, tag)| tag).collect()
}

/// Whether something that is wrong in a comment keeps it from being laid out.
pub(super) fn stops(kind: DocProblemKind, text: &str) -> bool {
    // An inline tag that has an end is copied, whatever is wrong in it.
    let is_copied = text.starts_with("{@") && text.ends_with('}');
    match kind {
        // One `<` or `&` stays a piece of text, and nothing is missing for a tag that takes no more.
        DocProblemKind::MalformedHtml
        | DocProblemKind::MalformedEntity
        | DocProblemKind::MissingArgument => false,
        // It is read again as something else when a string or an inline tag in it is on other lines,
        // and an HTML comment in it is no node.
        DocProblemKind::MalformedReference => {
            // The range starts with the tag that the reference is in, which is none of these.
            let after = text.strip_prefix("{@").unwrap_or(text);
            !is_copied && ["\"", "{@", "<!--"].iter().any(|mark| after.contains(mark))
        }
        DocProblemKind::UnexpectedContent | DocProblemKind::MisplacedTag => !is_copied,
        DocProblemKind::UnclosedInlineTag
        | DocProblemKind::MissingTagName
        | DocProblemKind::NestingTooDeep => true,
    }
}

/// The characters of a comment with its Unicode escapes translated, or `None` for one with an escape
/// that has to stay as it is written: one of a character that could mean something to the parsers, or
/// of white space.
///
/// Half of a line terminator can be an escape while the other half is a byte. It is written out then,
/// so it is none of these.
pub(super) fn translated(source: &SourceText, range: TextRange) -> Option<String> {
    // With no backslash before a `u` there is no escape (JLS 3.3), and the characters are those
    // that are written.
    let written = source.as_str().get(range.to_usize())?;
    if !written.contains("\\u") {
        return Some(written.to_owned());
    }
    let mut text = String::new();
    let mut units = units(source, range)?.peekable();
    let mut is_after_byte = false;
    while let Some(unit) = units.next() {
        // Half of a surrogate pair is no such character.
        let UnitValue::Character(character) = unit.value else {
            text.push(char::REPLACEMENT_CHARACTER);
            continue;
        };
        let is_half = match character {
            '\r' => units
                .peek()
                .is_some_and(|next| next.is('\n') && !next.is_escape),
            '\n' => is_after_byte && text.ends_with('\r'),
            _ => false,
        };
        let stays =
            character.is_whitespace() || character.is_ascii() && !character.is_ascii_alphanumeric();
        if unit.is_escape && stays && !is_half {
            return None;
        }
        is_after_byte = !unit.is_escape;
        text.push(character);
    }
    Some(text)
}

/// Whether a comment has white space that a JDK reads in one way beside a line break and in another
/// way beside a space.
pub(super) fn has_unusual_space(comment: &str, version: JavaVersion) -> bool {
    // With an annotation processor, javac does not see the tag when a tab is before its text.
    let hides_a_tag = |after: &str| {
        let text = after.trim_start_matches(is_blank);
        let is_end = text.starts_with(['\r', '\n']) || text.starts_with("*/") || text.is_empty();
        after.starts_with('\t') && !is_end
    };
    let mut after_tags = comment.split("@deprecated").skip(1);
    has_changing_space(comment) || version < JavaVersion::JAVA_21 && after_tags.any(hides_a_tag)
}

/// Whether a comment has white space that says something else once a line starts or ends beside it, or
/// once the comment is moved.
pub(crate) fn has_changing_space(comment: &str) -> bool {
    // Of ASCII, only these are white space that the rules below are about, and their bytes say so.
    let is_one = |byte: u8| !byte.is_ascii() || matches!(byte, 0x0B | 0x0C | 0x1C..=0x1F);
    if !comment.bytes().any(is_one) {
        return false;
    }
    // JDKs disagree about whether a form feed parts two words, and whether an `@` after it starts a tag.
    // One at the start or the end of a line is taken away, however the comment is laid out.
    let inside = comment.strip_suffix("*/").unwrap_or(comment);
    let mut lines = inside.split(['\r', '\n']);
    if lines.any(|line| line.trim_matches(is_blank).contains('\u{C}')) {
        return true;
    }
    // It is taken from the start of a line, also after other white space, and an `@` after it can
    // start a tag there. That is what `Character.isWhitespace` says, which is false for a space that
    // does not break.
    let is_taken = |character: char| {
        matches!(character, '\u{B}' | '\u{1C}'..='\u{1F}')
            || !matches!(character, '\u{85}' | '\u{A0}' | '\u{2007}' | '\u{202F}')
                && !character.is_ascii()
                && character.is_whitespace()
    };
    // A line can start after each of these.
    let is_before_word =
        |character| is_blank(character) || matches!(character, '*' | '\r' | '\n' | '>' | '}');
    let mut pairs = comment.chars().zip(comment.chars().skip(1));
    pairs.any(|(before, character)| is_before_word(before) && is_taken(character))
}

/// Whether a value of an attribute starts with `@`. Before Java 16 that is an error when a line has
/// ended in the element, and none when it is on one line.
fn has_at_sign_in_value(comment: &str) -> bool {
    comment.split('=').skip(1).any(|value| {
        let value = value.trim_start_matches(|character: char| {
            character.is_whitespace() || matches!(character, '*' | '"' | '\'')
        });
        value.starts_with('@')
    })
}

/// The `@` and the name of a block tag that is wrong, which the parser gives as text.
pub(super) fn first_word(node: DocNode<'_>) -> &str {
    let first = node.pieces().next().map_or("", DocPiece::text);
    first.split(char::is_whitespace).next().unwrap_or_default()
}

/// Whether something wrong has more in it than words, which the parser does not tell apart: a string,
/// an element, an inline tag or a paragraph.
fn is_more_than_words(node: DocNode<'_>) -> bool {
    let text = node.text();
    let after_mark = text.get(1..).unwrap_or_default();
    // The JDK can find nothing wrong, and read an escape at the start of a line.
    let mut escapes = ["@@", "@*", "@/"].iter();
    if after_mark.contains(['<', '"'])
        || text.contains("{@")
        || escapes.any(|escape| text.contains(escape))
    {
        return true;
    }
    let mut is_empty = false;
    for piece in node.pieces() {
        match piece.kind() {
            PieceKind::LineBreak if is_empty => return true,
            PieceKind::LineBreak => is_empty = true,
            PieceKind::Margin => {}
            _ => is_empty &= piece.text().trim_matches(is_blank).is_empty(),
        }
    }
    false
}

/// How long the white space is that a line without a star starts with, up to its last form feed. It is
/// left out, as when the comment is moved.
pub(super) fn form_feeds_at_start(line: &str) -> usize {
    let blanks = line.len() - line.trim_start_matches(is_blank).len();
    let last = line.get(..blanks).and_then(|blanks| blanks.rfind('\u{C}'));
    last.map_or(0, |last| last + 1)
}

/// The content of each line, as the JDK of the version reads it.
fn lines(comment: &DocComment) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut line = 0..0;
    for piece in comment.pieces() {
        let range = piece.range().to_usize();
        match piece.kind() {
            PieceKind::Open | PieceKind::Margin => line = range.end..range.end,
            PieceKind::LineBreak | PieceKind::Close => {
                lines.push(line);
                line = range.end..range.end;
            }
            _ => line.end = range.end,
        }
    }
    lines
}

/// The name that follows the mark of a tag or an element.
pub(super) fn name(node: DocNode<'_>) -> &str {
    let mut pieces = node.pieces();
    let name = pieces.find(|piece| piece.kind() == PieceKind::Name);
    name.map_or("", |name| name.text())
}

/// Whether a node is a block tag, also one that has something wrong in it.
pub(super) fn is_block_tag(node: DocNode<'_>) -> bool {
    let parent = node.parent().map(DocNode::kind);
    node.kind() == NodeKind::BlockTag
        || node.kind() == NodeKind::Erroneous
            && parent == Some(NodeKind::Comment)
            && node.text().starts_with('@')
}

/// Whether a node is in the value of an attribute. White space beside it would part the value.
pub(super) fn is_in_attribute(node: DocNode<'_>) -> bool {
    let mut around = std::iter::successors(node.parent(), |node| node.parent());
    around.any(|node| node.kind() == NodeKind::Attribute)
}

/// Whether a node is a start tag or an end tag.
fn is_element(node: DocNode<'_>) -> bool {
    matches!(node.kind(), NodeKind::HtmlStartTag | NodeKind::HtmlEndTag)
}

/// How the text of an inline tag is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum InlineKind {
    /// As the words around it.
    Words,
    /// Copied: code, what has a string in it, and what the JDK of the version does not know.
    Copied,
    /// Copied, on lines of its own.
    Snippet,
}

impl InlineKind {
    pub(super) fn of(tag: DocNode<'_>, version: JavaVersion) -> Self {
        let since = match name(tag) {
            // One of these can take a string.
            "value" | "index" if tag.text().contains('"') => return Self::Copied,
            "docRoot" | "inheritDoc" | "link" | "linkplain" | "literal" | "value" => {
                JavaVersion::OLDEST
            }
            "index" => JavaVersion::JAVA_9,
            "summary" => JavaVersion::JAVA_10,
            "systemProperty" => JavaVersion::JAVA_12,
            "return" => JavaVersion::JAVA_16,
            "snippet" => return Self::Snippet,
            _ => return Self::Copied,
        };
        if version >= since {
            Self::Words
        } else {
            Self::Copied
        }
    }
}

/// A walk of the nodes of a comment. Its methods give `None` for a comment that cannot be laid out.
#[derive(Debug)]
struct Reader<'t> {
    version: JavaVersion,
    tag_starts: TagStarts,
    marks: Marks,
    /// What is before this was read with the node it is in.
    done: usize,
    /// Where the last inline tag ends whose text is laid out.
    words_end: usize,
    open: Option<Open<'t>>,
}

impl<'t> Reader<'t> {
    fn read(comment: &'t DocComment, version: JavaVersion) -> Option<Marks> {
        let mut reader = Self {
            version,
            tag_starts: TagStarts::of(comment),
            marks: Marks::default(),
            done: 0,
            words_end: 0,
            open: None,
        };
        for node in comment.nodes() {
            let range = node.range().to_usize();
            if range.start >= reader.done {
                reader.node(node, range)?;
            }
        }
        reader.open.is_none().then_some(reader.marks)
    }

    fn node(&mut self, node: DocNode<'t>, range: Range<usize>) -> Option<()> {
        match node.kind() {
            NodeKind::Comment | NodeKind::Description | NodeKind::Entity => {}
            // An element that is not closed ends with the tag that it is in.
            NodeKind::BlockTag => {
                let name = node
                    .pieces()
                    .find(|piece| piece.kind() == PieceKind::Name)?;
                let end = name.range().to_usize().end;
                self.marks.places.push((range.start..end, PartKind::Tag));
                return self.open.is_none().then_some(());
            }
            // What the JDK of the version cannot read may be a tag of a later one.
            NodeKind::Erroneous if node.text().starts_with("{@") => self.copied(range),
            NodeKind::Erroneous if is_more_than_words(node) => return None,
            NodeKind::Erroneous | NodeKind::Reference => {
                if is_block_tag(node) {
                    let end = range.start + first_word(node).len();
                    self.marks.places.push((range.start..end, PartKind::Tag));
                    self.open.is_none().then_some(())?;
                }
                self.marks.joined.push(range);
            }
            NodeKind::InlineTag => return self.inline_tag(node, range),
            NodeKind::HtmlComment if range.start < self.words_end => self.copied(range),
            NodeKind::HtmlComment if self.open.is_some() => {}
            NodeKind::HtmlComment => self.marks.places.push((range, PartKind::Comment)),
            NodeKind::HtmlDoctype => self.copied(range),
            NodeKind::Attribute => {
                // Any value without quotation marks has no white space.
                let value = node.text().find(['"', '\'']).filter(|quote| {
                    let value = node.text().get(*quote..).unwrap_or_default();
                    value.contains(char::is_whitespace)
                });
                let copied = value.map(|value| range.start + value..range.end);
                self.marks.copied.extend(copied);
            }
            NodeKind::HtmlStartTag | NodeKind::HtmlEndTag => return self.element(node, range),
            // A snippet, an escape, and what Markdown alone has, which no traditional comment does.
            _ => return None,
        }
        Some(())
    }

    /// Has a node copied as a part of the words around it. In an element that is copied it is already.
    fn copied(&mut self, range: Range<usize>) {
        self.done = range.end;
        if self.open.is_none() {
            self.marks.copied.push(range);
        }
    }

    fn inline_tag(&mut self, node: DocNode<'t>, range: Range<usize>) -> Option<()> {
        if let Some(element) = &self.open {
            let is_same = |node| name(node).eq_ignore_ascii_case(&element.name);
            let mut nodes = node.descendants().skip(1);
            // The page would have it in the tag and in the element.
            if nodes.any(|node| is_element(node) && is_same(node)) {
                return None;
            }
            self.done = range.end;
            return Some(());
        }
        let is_in_words = range.start < self.words_end;
        let start = self.tag_starts.get(node).cloned();
        match InlineKind::of(node, self.version) {
            InlineKind::Copied => {
                if let Some(TagStart::Joined { space }) = start {
                    self.marks.copied.push(range.start..space.start);
                    self.marks.bound.push(space.end);
                    self.copied(space.end..range.end);
                } else {
                    self.copied(range);
                }
            }
            InlineKind::Snippet if is_in_words || is_in_attribute(node) => return None,
            InlineKind::Snippet => {
                self.done = range.end;
                self.marks.places.push((range, PartKind::Block));
            }
            InlineKind::Words => {
                // Before Java 21, an `@` can end the tag when a line ends between the `{@` and it,
                // also in the middle of a line. Not every such line end does, and none is made. An
                // `@` of a `{@` in the tag does not end it.
                if self.version < JavaVersion::JAVA_21 {
                    let text = node.text();
                    let mut at_signs = text.rmatch_indices('@').map(|(at, _)| at);
                    if let Some(at) = at_signs
                        .find(|&at| !text.get(..at).is_some_and(|before| before.ends_with('{')))
                    {
                        let unbroken = range.start..range.start + at;
                        self.marks.unbroken.push(unbroken);
                    }
                }
                // JDK 21 and 22 read an escape anywhere in the tag once a line has ended in it.
                let mut escapes = ["@@", "@*", "@/"].iter();
                if self.version < JavaVersion::JAVA_23
                    && escapes.any(|escape| node.text().contains(escape))
                {
                    return None;
                }
                match start {
                    Some(TagStart::Copied) => {
                        self.copied(range);
                        return Some(());
                    }
                    Some(TagStart::Bound { text }) => self.marks.bound.push(text),
                    _ => {}
                }
                if !is_in_words {
                    self.words_end = range.end;
                    self.marks.joined.push(range);
                }
            }
        }
        Some(())
    }

    fn element(&mut self, node: DocNode<'t>, range: Range<usize>) -> Option<()> {
        let name = name(node).to_ascii_lowercase();
        let is_end = node.kind() == NodeKind::HtmlEndTag;
        if self.open.is_some() {
            return self.element_in_open(node, &name, is_end, &range);
        }
        let is_in_words = range.start < self.words_end;
        let is_closed = node.text().ends_with("/>");
        match name.as_str() {
            // The text of these is no text of the page, or its white space shows.
            "script" | "style" | "textarea" | "xmp" | "listing" | "plaintext" | "svg" | "math" => {
                return None;
            }
            "pre" | "table" if is_in_words => return None,
            "pre" | "table" | "code" if is_end || is_closed => return None,
            "pre" | "table" | "code" => {
                self.done = range.end;
                self.open = Some(Open {
                    name,
                    start: range.start,
                    around: node.parent(),
                    depth: 1,
                });
                return Some(());
            }
            _ => {}
        }
        let is_plain = node.children().next().is_none();
        match part_kind(&name, is_end, is_plain).filter(|_| !is_in_words) {
            Some(_) if node.text().contains(['\n', '\r']) => return None,
            Some(kind) => {
                self.done = range.end;
                self.marks.places.push((range, kind));
            }
            None => self.marks.joined.push(range),
        }
        Some(())
    }

    /// Reads a tag in an element that is copied, which it can end.
    fn element_in_open(
        &mut self,
        node: DocNode<'t>,
        name: &str,
        is_end: bool,
        range: &Range<usize>,
    ) -> Option<()> {
        self.done = range.end;
        let element = self.open.as_mut().filter(|element| element.name == name);
        let Some(element) = element else {
            return Some(());
        };
        if !is_end {
            element.depth += usize::from(name != "code");
        } else if element.depth > 1 {
            element.depth -= 1;
        } else if element.around != node.parent() {
            return None;
        } else {
            let all = element.start..range.end;
            self.open = None;
            if name == "code" {
                self.marks.copied.push(all);
            } else {
                self.marks.places.push((all, PartKind::Block));
            }
        }
        Some(())
    }
}

/// The part that an element is, if it has a place of its own.
fn part_kind(name: &str, is_end: bool, is_plain: bool) -> Option<PartKind> {
    Some(match (name, is_end) {
        ("p", false) => PartKind::Paragraph { is_plain },
        ("p", true) => PartKind::ParagraphEnd,
        ("li" | "dt" | "dd", true) => PartKind::ItemEnd,
        ("br", false) => PartKind::Break { is_plain },
        ("ul" | "ol" | "dl", false) => PartKind::ListStart,
        ("ul" | "ol" | "dl", true) => PartKind::ListEnd,
        ("li" | "dt" | "dd", false) => PartKind::Item,
        ("blockquote", false) => PartKind::QuoteStart,
        ("blockquote", true) => PartKind::QuoteEnd,
        ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", false) => PartKind::HeadingStart,
        ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", true) => PartKind::HeadingEnd,
        _ => return None,
    })
}

/// A walk of the text of a comment.
#[derive(Debug)]
struct Scan<'t> {
    text: &'t str,
    lines: Vec<Range<usize>>,
    marks: Marks,
    has_margin: bool,
}

impl Scan<'_> {
    /// Cuts the comment into its parts.
    fn parts(mut self) -> Option<Vec<Part>> {
        self.marks
            .joined
            .sort_by_key(|range| (range.start, range.end));
        let mut parts = Vec::new();
        let mut places = self.marks.places.iter().peekable();
        let mut copied = self.marks.copied.iter().peekable();
        let mut joined = self.marks.joined.iter().peekable();
        let mut bound = self.marks.bound.iter().peekable();
        let mut unbroken = self.marks.unbroken.iter().peekable();
        // Where the stretches without a line end that were passed come to an end.
        let mut unbroken_end = 0;
        // Where the joined places end that were passed.
        let mut joined_end = 0;
        let mut line_breaks = 0;
        let mut is_spaced = false;
        let mut index = 0;
        let mut at = self.lines.first()?.start;
        while let Some(line) = self.lines.get(index) {
            if at >= line.end {
                while let Some(range) = joined.next_if(|range| range.start < line.end) {
                    joined_end = joined_end.max(range.end);
                }
                line_breaks += usize::from(joined_end <= line.end);
                is_spaced = true;
                index += 1;
                at = self.lines.get(index).map_or(at, |line| line.start);
                continue;
            }
            let rest = self.text.get(at..line.end)?;
            let first = rest.chars().next()?;
            if is_blank(first) {
                is_spaced = true;
                at += first.len_utf8();
                continue;
            }
            let start = at;
            let first_line = index;
            let kind = if let Some((range, kind)) = places.next_if(|(range, _)| range.start == at) {
                // The layout starts a line with each block tag, which this one did not.
                let before = self.text.get(line.start..start)?;
                if *kind == PartKind::Tag && !before.trim_matches(is_blank).is_empty() {
                    return None;
                }
                at = range.end;
                *kind
            } else {
                loop {
                    if let Some(range) = copied.next_if(|range| range.start <= at) {
                        at = at.max(range.end);
                        // It can end on a later line.
                        index = self.line_of(at, index);
                        continue;
                    }
                    let end = self.lines.get(index)?.end;
                    let next = self.text.get(at..end)?.chars().next();
                    let is_place = places.peek().is_some_and(|(range, _)| range.start <= at);
                    match next.filter(|next| !is_blank(*next) && !is_place) {
                        Some(next) => at += next.len_utf8(),
                        None => break,
                    }
                }
                PartKind::Word
            };
            if at == start {
                return None;
            }
            index = self.line_of(at, index);
            while bound.next_if(|bound| **bound < start).is_some() {}
            while let Some(range) = unbroken.next_if(|range| range.start < start) {
                unbroken_end = unbroken_end.max(range.end);
            }
            let is_bound = bound.next_if_eq(&&start).is_some();
            let line_start = if is_bound || start <= unbroken_end {
                LineStart::AfterName
            } else if kind == PartKind::Word && first == '@' {
                LineStart::AtSign
            } else {
                LineStart::Any
            };
            parts.push(Part {
                kind,
                width: text_width(self.text.get(start..at)?),
                lines: self.lines_of(start..at, first_line..index + 1)?,
                is_spaced: std::mem::take(&mut is_spaced),
                is_apart: std::mem::take(&mut line_breaks) > 1,
                line_start,
            });
        }
        places.next().is_none().then_some(parts)
    }

    /// The line that a place is on, which is not before the line at `index`.
    fn line_of(&self, at: usize, index: usize) -> usize {
        let later = self.lines.iter().enumerate().skip(index);
        let mut later = later.skip_while(|(_, line)| line.end < at);
        later.next().map_or(index, |(index, _)| index)
    }

    /// The lines of a part, or `None` when one of them would end the comment behind its star.
    fn lines_of(&self, range: Range<usize>, lines: Range<usize>) -> Option<Vec<Range<usize>>> {
        let lines = self.lines.get(lines)?.iter().enumerate();
        lines
            .map(|(index, line)| {
                let mut start = if index == 0 { range.start } else { line.start };
                let end = line.end.min(range.end);
                if index > 0 && !self.text.get(..start)?.ends_with('*') {
                    start += form_feeds_at_start(self.text.get(start..end)?);
                }
                let line = start..end;
                let text = trim_end(self.text.get(line.clone())?);
                // One without a star gets one. The spaces before its text are looked past, because
                // moving the comment can add them.
                let has_star = self.text.get(..start)?.ends_with('*');
                let is_end = index > 0
                    && !self.has_margin
                    && !has_star
                    && text.trim_start_matches(is_blank).starts_with('/');
                (!is_end).then_some(if line.end < range.end {
                    start..start + text.len()
                } else {
                    line
                })
            })
            .collect()
    }
}

/// Whether a character is white space inside a line, as the JDK reads a comment.
pub(super) fn is_blank(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\u{C}')
}
