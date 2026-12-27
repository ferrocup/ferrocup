//! What the layout of a documentation comment has to keep, and the allowance for it.
//!
//! The style's list of what the layout may change is under "Formatting documentation comments" in
//! `docs/design/format-style.md`. Two comments are the same here when they differ in nothing but that:
//! each is made into one text, from the places that its tree gives in the file, and the two texts are
//! compared.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::iter::successors;
use std::ops::Range;

use ferrocup_java_doc::{
    DocComment, DocElement, DocNode, DocPiece, NodeKind, PieceKind, parse_traditional,
};
use ferrocup_java_lexer::{UnitValue, units};
use ferrocup_java_syntax::{SyntaxKind, SyntaxToken};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::entries::Entry;

/// Lets the documentation comments that say the same count as the same.
///
/// Two of them do when their content is equal, or their text, which is how one that was only moved
/// compares. So each comment gets the text of the first that is the same as it, in either file. Only a
/// comment that may be laid out has a content.
pub(crate) fn allow<'t>(before: &mut [Entry<'t>], after: &mut [Entry<'t>]) {
    let mut groups = Groups::default();
    let mut comments = Vec::new();
    for entry in before.iter_mut().chain(after) {
        // Where formatting is off, the text itself is compared.
        let is_documentation = matches!(
            entry.kind,
            SyntaxKind::DocComment | SyntaxKind::DocLineComment
        );
        if is_documentation && !entry.is_off {
            let group = groups.of(format!("text {}", entry.text));
            if let Some(content) = &entry.content {
                let same = groups.of(format!("content {content}"));
                groups.join(group, same);
            }
            entry.written = Some(entry.text.clone());
            comments.push((entry, group));
        }
    }
    let mut texts = HashMap::new();
    for (entry, group) in comments {
        let text = texts.entry(groups.first(group));
        entry.text = text.or_insert_with(|| entry.text.clone()).clone();
    }
}

/// Groups of keys, which can be joined.
#[derive(Debug, Default)]
struct Groups {
    numbers: HashMap<String, usize>,
    /// For each group, one that it was joined to, or itself.
    joined: Vec<usize>,
}

impl Groups {
    fn of(&mut self, key: String) -> usize {
        let next = self.joined.len();
        let group = *self.numbers.entry(key).or_insert(next);
        if group == next {
            self.joined.push(next);
        }
        group
    }

    /// The group that stands for all that a group was joined to.
    fn first(&mut self, mut group: usize) -> usize {
        while let Some(&joined) = self.joined.get(group).filter(|joined| **joined != group) {
            // What was passed is nearer to the end the next time.
            let further = self.joined.get(joined).copied().unwrap_or(joined);
            if let Some(joined) = self.joined.get_mut(group) {
                *joined = further;
            }
            group = joined;
        }
        group
    }

    fn join(&mut self, one: usize, other: usize) {
        let (one, other) = (self.first(one), self.first(other));
        if let Some(joined) = self.joined.get_mut(one.max(other)) {
            *joined = one.min(other);
        }
    }
}

/// What a documentation comment says, or `None` for one that the style never lays out. With
/// `sorts_tags`, it is what the comment says once its block tags are in the order of the style.
///
/// An empty line between two paragraphs says the same as a `<p>` in the file, and not in the result, where
/// the style writes the `<p>`.
pub(crate) fn content(token: SyntaxToken<'_>, sorts_tags: bool, is_result: bool) -> Option<String> {
    let is_laid_out = token.kind() == SyntaxKind::DocComment && !token.text().starts_with("/***");
    if !is_laid_out {
        return None;
    }
    let version = token.tree().version();
    let comment = parse_traditional(token.tree().text(), token.range(), version).ok()?;
    if comment.nodes().any(has_unread_parts)
        || has_tag_inside_a_line(&comment)
        || depends_on_lines(&text_of(token), version)
    {
        return None;
    }
    let places = Places::of(&comment, version)?;
    let mut text = Text {
        is_result,
        ..Text::default()
    };
    text.read(&comment, &places);
    // The description, and then each block tag.
    let mut parts = text.parts;
    parts.push(Part {
        start: text.part_start,
        tag: text.part_tag,
        content: text.content,
    });
    // The words could be the same and be read as something else.
    for node in comment.nodes().filter(|node| !may_change(*node)) {
        let start = node.range().to_usize().start;
        if let Some(part) = parts.iter_mut().rfind(|part| part.start <= start) {
            let _ = write!(part.content, "\n{:?} {}", node.kind(), name(node));
        }
    }
    for problem in comment.problems() {
        let start = problem.range.to_usize().start;
        if let Some(part) = parts.iter_mut().rfind(|part| part.start <= start) {
            let _ = write!(part.content, "\n{:?}", problem.kind);
        }
    }
    if sorts_tags {
        sort(&mut parts);
    }
    let mut content: String = parts.into_iter().map(|part| part.content).collect();
    let _ = write!(content, "\n{}", deprecated(token));
    Some(content)
}

/// Puts the block tags that the guide orders in that order (§7.1.3), all of them where the first stood.
/// The parts before that one stay, and the other tags after it follow the ones that are ordered.
pub(crate) fn sort(parts: &mut Vec<Part>) {
    let kinds: [&[&str]; 4] = [
        &["@param"],
        &["@return"],
        &["@throws", "@exception"],
        &["@deprecated"],
    ];
    let is_ordered = |part: &Part| kinds.concat().contains(&part.tag.as_str());
    let Some(first) = parts.iter().position(is_ordered) else {
        return;
    };
    let mut others = parts.split_off(first);
    for kind in kinds {
        parts.extend(others.extract_if(.., |part| kind.contains(&part.tag.as_str())));
    }
    parts.append(&mut others);
}

/// Whether a node is wrong and more than words is in it, which the tree does not show: an element, a
/// string, an inline tag or an empty line. An inline tag that is wrong is kept as it is written.
fn has_unread_parts(node: DocNode<'_>) -> bool {
    let text = node.text();
    if node.kind() != NodeKind::Erroneous || text.starts_with("{@") {
        return false;
    }
    let mut characters = text.chars().skip(1);
    // Two ends of lines with nothing but white space between them. The stars are in the margins.
    let mut is_after_break = false;
    let has_empty_line = node.pieces().any(|piece| {
        let is_break = piece.kind() == PieceKind::LineBreak;
        let is_empty = is_break && is_after_break;
        let is_blank =
            piece.kind() == PieceKind::Margin || piece.text().trim_matches(BLANKS).is_empty();
        is_after_break = is_break || is_after_break && is_blank;
        is_empty
    });
    characters.any(|character| matches!(character, '<' | '"'))
        || ["{@", "@@", "@*", "@/"]
            .iter()
            .any(|mark| text.contains(mark))
        || has_empty_line
}

/// Whether a block tag is on a line that something else starts. A JDK can read one there, and the style
/// lets no line start with a tag that did not before.
fn has_tag_inside_a_line(comment: &DocComment) -> bool {
    let mut line_starts = HashSet::new();
    let mut is_line_empty = true;
    for piece in comment.pieces() {
        if piece.kind().is_frame() || piece.kind() == PieceKind::LineBreak {
            is_line_empty = true;
        } else if !piece.text().trim_matches(BLANKS).is_empty() {
            if is_line_empty {
                line_starts.insert(piece.range().start());
            }
            is_line_empty = false;
        }
    }
    let mut tags = comment.nodes().filter(|node| is_block_tag(*node));
    tags.any(|tag| !line_starts.contains(&tag.range().start()))
}

/// Whether a node is a block tag, also one that is wrong.
fn is_block_tag(node: DocNode<'_>) -> bool {
    let is_in_comment = node.parent().map(DocNode::kind) == Some(NodeKind::Comment);
    match node.kind() {
        NodeKind::BlockTag => true,
        NodeKind::Erroneous => is_in_comment && node.text().starts_with('@'),
        _ => false,
    }
}

/// Whether a JDK can read a comment in another way when its lines break elsewhere, in a way that the
/// parser does not show.
fn depends_on_lines(text: &str, version: JavaVersion) -> bool {
    if has_changing_space(text) {
        return true;
    }
    // The value of an attribute that starts with `@`, which is an error when a line ends before it.
    let is_before_value = |character: char| character.is_whitespace() || "*\"'".contains(character);
    version < JavaVersion::JAVA_16
        && text
            .match_indices('@')
            .filter_map(|(at, _)| text.get(..at))
            .any(|before| before.trim_end_matches(is_before_value).ends_with('='))
}

/// Whether a comment has white space that can come to say something else once a line starts or ends
/// beside it, or once the comment is moved.
pub(crate) fn has_changing_space(text: &str) -> bool {
    // It is read as a space by some, and as nothing by others. It may go from a line's start and end.
    let inside = text.strip_suffix("*/").unwrap_or(text);
    let mut lines = inside.split(['\r', '\n']);
    if lines.any(|line| line.trim_matches(BLANKS).contains('\u{C}')) {
        return true;
    }
    let is_taken = |character: char| {
        let is_other = matches!(
            character,
            ' ' | '\t' | '\r' | '\n' | '\u{C}' | '\u{85}' | '\u{A0}' | '\u{2007}' | '\u{202F}'
        );
        !is_other && (character.is_whitespace() || matches!(character, '\u{1C}'..='\u{1F}'))
    };
    let mut before = ' ';
    for character in text.chars() {
        let can_start_line = BLANKS.contains(&before) || "\r\n*>}".contains(before);
        if is_taken(character) && can_start_line {
            return true;
        }
        before = character;
    }
    false
}

/// Whether a node is a part of the tree that every comment has, or a marker that the style adds,
/// leaves out or writes in one way.
fn may_change(node: DocNode<'_>) -> bool {
    let is_marker = |place| matches!(place, Place::Paragraph | Place::Break | Place::End);
    matches!(node.kind(), NodeKind::Comment | NodeKind::Description)
        || place(node).is_some_and(is_marker)
}

/// The name of a tag or an element.
pub(crate) fn name(node: DocNode<'_>) -> &str {
    let mut pieces = node
        .pieces()
        .skip_while(|piece| piece.kind() == PieceKind::Mark);
    let name = pieces
        .next()
        .filter(|piece| piece.kind() == PieceKind::Name);
    name.map_or("", |name| name.text())
}

/// What has a place of its own in a comment, so that the white space beside it says nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// The `@` and the name of a block tag. White space after it is kept, but for how much.
    Tag,
    /// `<p>` without attributes.
    Paragraph,
    /// `<br>` without attributes.
    Break,
    /// `</p>`, `</li>`, `</dt>` or `</dd>`.
    End,
    /// The start of a paragraph with attributes, of an item or of a heading.
    Start,
    /// The end of a heading. White space before it is kept, but for how much.
    HeadingEnd,
    /// An HTML comment. Text that is right beside it has to stay there.
    Comment,
    /// Any other.
    Block,
}

/// Whether a node is in a tag or something else that an empty line does not part.
fn is_in_line(node: DocNode<'_>) -> bool {
    successors(node.parent(), |node| node.parent()).any(|around| {
        !matches!(
            around.kind(),
            NodeKind::Comment | NodeKind::Description | NodeKind::BlockTag
        )
    })
}

/// The place that a node has, or `None` for one that is a part of a line.
fn place(node: DocNode<'_>) -> Option<Place> {
    if is_in_line(node) {
        return None;
    }
    let is_start = match node.kind() {
        NodeKind::HtmlStartTag => true,
        NodeKind::HtmlEndTag => false,
        NodeKind::HtmlComment => return Some(Place::Comment),
        NodeKind::InlineTag if name(node) == "snippet" => return Some(Place::Block),
        _ => return None,
    };
    let has_attributes = node.children().next().is_some();
    let name = name(node).to_ascii_lowercase();
    let is_heading = matches!(name.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
    match name.as_str() {
        "p" if is_start && !has_attributes => Some(Place::Paragraph),
        "br" if is_start && !has_attributes => Some(Place::Break),
        "p" | "li" | "dt" | "dd" => Some(if is_start { Place::Start } else { Place::End }),
        _ if is_heading => Some(if is_start {
            Place::Start
        } else {
            Place::HeadingEnd
        }),
        "br" if is_start => Some(Place::Block),
        "ul" | "ol" | "dl" | "blockquote" => Some(Place::Block),
        _ => None,
    }
}

/// The parts of a comment that are not plain words, as ranges of the file.
#[derive(Debug, Default)]
struct Places {
    /// What has a place of its own.
    own: Vec<(Range<usize>, Place)>,
    /// What is kept as it is written, white space and line breaks included.
    exact: Vec<Range<usize>>,
    /// What an empty line does not part.
    whole: Vec<Range<usize>>,
    /// For each `{@code}` and `{@literal}`, where it starts, whether what is right before it ends a line of
    /// the page, and the white space after its name.
    spaces: Vec<(usize, bool, TagSpace)>,
    /// Where the last node ends that ends a line of the page.
    line_end: usize,
}

/// An element whose text is kept, while its end is looked for.
#[derive(Debug)]
struct Open {
    name: String,
    range: Range<usize>,
    /// The part of the comment that it is in.
    part: Option<TextRange>,
    count: usize,
}

impl Places {
    /// The places of a comment. `None` when an element whose text is kept has no end in the part that
    /// it is in, or is one that has lines of its own and is in a tag, or when a tag can have an escape that
    /// depends on its lines.
    fn of(comment: &DocComment, version: JavaVersion) -> Option<Self> {
        let mut places = Self::default();
        let mut open: Option<Open> = None;
        let mut exact_end = 0;
        for node in comment.nodes() {
            let range = node.range().to_usize();
            if range.start < exact_end {
                continue;
            }
            let is_start = node.kind() == NodeKind::HtmlStartTag;
            let part = node.parent().map(DocNode::range);
            let name = match node.kind() {
                NodeKind::HtmlStartTag | NodeKind::HtmlEndTag => name(node).to_ascii_lowercase(),
                _ => String::new(),
            };
            if let Some(element) = &mut open {
                if element.name == name {
                    match (is_start, name.as_str()) {
                        // A `<code>` is not in another one.
                        (true, "code") => {}
                        (true, _) => element.count += 1,
                        (false, _) => element.count -= 1,
                    }
                }
                element.range.end = range.end;
                if element.count == 0 {
                    if element.part != part {
                        return None;
                    }
                    if name != "code" {
                        places.own.push((element.range.clone(), Place::Block));
                    }
                    places.exact.push(element.range.clone());
                    open = None;
                }
            } else if is_start && matches!(name.as_str(), "pre" | "table" | "code") {
                if name != "code" && is_in_line(node) {
                    return None;
                }
                open = Some(Open {
                    name,
                    range,
                    part,
                    count: 1,
                });
            } else if has_escape_after_line(node, version) {
                return None;
            } else if places.add(node, &range, version) {
                exact_end = range.end;
            }
        }
        open.is_none().then_some(places)
    }

    /// Adds a node that is in no element whose text is kept. Gives whether its own text is.
    fn add(&mut self, node: DocNode<'_>, range: &Range<usize>, version: JavaVersion) -> bool {
        self.own
            .extend(place(node).map(|place| (range.clone(), place)));
        let is_kept = match node.kind() {
            NodeKind::HtmlComment | NodeKind::HtmlDoctype => true,
            NodeKind::InlineTag => is_exact(node, version),
            // What the JDK of the version cannot read may be a tag of a later one.
            NodeKind::Erroneous => node.text().starts_with("{@"),
            _ => false,
        };
        if is_block_tag(node) {
            let length = match name(node) {
                // In what is wrong, a piece is a word, white space or the end of a line.
                "" => {
                    let is_name = |character: char| !character.is_whitespace();
                    let first = node.pieces().next().map_or("", DocPiece::text);
                    let end = first.find(|character| !is_name(character));
                    end.unwrap_or(first.len())
                }
                name => "@".len() + name.len(),
            };
            self.own
                .push((range.start..range.start + length, Place::Tag));
        }
        if node.kind() == NodeKind::Attribute {
            let quote = node.text().find(['"', '\'']);
            self.exact
                .extend(quote.map(|quote| range.start + quote..range.end));
        }
        let is_after_line = self.line_end == range.start;
        self.spaces
            .extend(TagSpace::of(node).map(|space| (range.start, is_after_line, space)));
        if ends_line_of_page(node) {
            self.line_end = range.end;
        }
        if is_kept {
            self.exact.push(range.clone());
        }
        if !matches!(
            node.kind(),
            NodeKind::Comment | NodeKind::Description | NodeKind::BlockTag
        ) {
            self.whole.push(range.clone());
        }
        is_kept
    }
}

/// Whether the text of an inline tag that may be on other lines has what is an escape to JDK 21 and 22 on
/// each line of the tag but the first, and text on that one.
fn has_escape_after_line(node: DocNode<'_>, version: JavaVersion) -> bool {
    node.kind() == NodeKind::InlineTag
        && (JavaVersion::JAVA_21..=JavaVersion::JAVA_22).contains(&version)
        && !is_exact(node, version)
        && ["@@", "@*", "@/"]
            .iter()
            .any(|escape| node.text().contains(escape))
}

/// Whether the text of an inline tag is kept as it is written: that of code, of one that has a string,
/// and of one that the JDK of the version does not know.
pub(crate) fn is_exact(tag: DocNode<'_>, version: JavaVersion) -> bool {
    let first = match name(tag) {
        "docRoot" | "inheritDoc" | "link" | "linkplain" | "literal" => return false,
        "value" => return tag.text().contains('"'),
        "index" if tag.text().contains('"') => return true,
        "index" => JavaVersion::JAVA_9,
        "summary" => JavaVersion::JAVA_10,
        "systemProperty" => JavaVersion::JAVA_12,
        "return" => JavaVersion::JAVA_16,
        _ => return true,
    };
    version < first
}

/// The white space between the name of `{@code` or `{@literal` and its text.
///
/// The page has all of it but one space. After other white space, that does not show.
#[derive(Clone, Debug)]
pub(crate) struct TagSpace {
    pub(crate) range: Range<usize>,
    /// How many lines end in it.
    line_ends: usize,
    is_code: bool,
    has_text: bool,
    /// Whether the tag is in another one that can start with it on the page, whatever is before it in the
    /// file.
    is_in_other: bool,
}

/// Whether what comes right after a node starts a line of the page.
fn ends_line_of_page(node: DocNode<'_>) -> bool {
    let is_start = match node.kind() {
        NodeKind::HtmlStartTag => true,
        NodeKind::HtmlEndTag => false,
        NodeKind::InlineTag => return name(node) == "snippet",
        _ => return false,
    };
    match name(node).to_ascii_lowercase().as_str() {
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol" | "dl" | "blockquote" => true,
        "p" | "br" | "li" | "dt" | "dd" => is_start,
        "pre" | "table" => !is_start,
        _ => false,
    }
}

/// Whether nothing but white space is between a node and the reference of a `@see`. When the JDK does not
/// find what that names, the page has no space there.
fn is_after_reference(node: DocNode<'_>) -> bool {
    let is_blank = |piece: DocPiece<'_>| {
        piece.kind().is_frame()
            || piece.kind() == PieceKind::LineBreak
            || piece.text().trim_matches(BLANKS).is_empty()
    };
    let start = node.range().start();
    let mut before = None;
    // Markdown has a description with paragraphs in between.
    let mut around = successors(node.parent(), |around| around.parent())
        .skip_while(|around| matches!(around.kind(), NodeKind::Paragraph | NodeKind::Description));
    let around = around.next().filter(|around| name(*around) == "see");
    for item in around.into_iter().flat_map(DocNode::children_with_pieces) {
        match item {
            DocElement::Node(child) if child.kind() == NodeKind::Reference => before = Some(child),
            DocElement::Node(child) => {
                let mut pieces = child.pieces().filter(|piece| !is_blank(*piece));
                let first = pieces.next().map(|piece| piece.range().start());
                return before.is_some() && first == Some(start);
            }
            DocElement::Piece(piece) => {
                let is_name = matches!(piece.kind(), PieceKind::Mark | PieceKind::Name);
                if !is_name && !is_blank(piece) {
                    return false;
                }
            }
        }
    }
    false
}

impl TagSpace {
    /// That of a node, or `None` for one that is no such tag.
    pub(crate) fn of(node: DocNode<'_>) -> Option<Self> {
        let tag_name = name(node);
        if node.kind() != NodeKind::InlineTag || !["code", "literal"].contains(&tag_name) {
            return None;
        }
        let tag = node.range().to_usize();
        let start = tag.start + "{@".len() + tag_name.len();
        let mut line_ends = 0;
        let mut pieces = node
            .pieces()
            .skip_while(|piece| piece.range().to_usize().start < start);
        let text = pieces.find(|piece| {
            let is_line_break = piece.kind() == PieceKind::LineBreak;
            line_ends += usize::from(is_line_break);
            // Half of a line end can be an escape. One that is an escape as a whole stays, as text does.
            let is_line_end = is_line_break && piece.text().contains(['\r', '\n']);
            let is_blank = piece.text().trim_matches(BLANKS).is_empty();
            !piece.kind().is_frame() && !is_line_end && !is_blank
        })?;
        let text = text.range().to_usize();
        let mut around = successors(node.parent(), |node| node.parent());
        Some(Self {
            range: start..text.start,
            line_ends,
            is_code: tag_name == "code",
            has_text: text.end < tag.end,
            is_in_other: around.any(|node| match node.kind() {
                NodeKind::Attribute => true,
                // The page has a word before what is in it.
                NodeKind::InlineTag => name(node) != "return",
                _ => false,
            }) || is_after_reference(node),
        })
    }

    /// Whether the page can be another one without this. A tag without a text can be empty then.
    fn may_show(&self, is_after_space: bool) -> bool {
        !is_after_space || self.is_in_other || !self.has_text
    }

    /// Whether one space says the same as this in code: its text is on the next line, and white space is
    /// before the tag.
    pub(crate) fn may_be_one_space(&self, is_after_space: bool) -> bool {
        self.is_code && self.line_ends == 1 && !self.may_show(is_after_space)
    }

    /// What shows of this before a text that is laid out as words, if anything does.
    pub(crate) fn shown<'t>(&self, source: &'t str, is_after_space: bool) -> Option<&'t str> {
        if self.is_code || !self.may_show(is_after_space) {
            return None;
        }
        Some(match self.line_ends {
            0 => source.get(self.range.clone()).unwrap_or_default(),
            1 => "\n",
            _ => "\n\n",
        })
    }
}

/// The white space of a line, as the JDK reads a comment.
pub(crate) const BLANKS: [char; 3] = [' ', '\t', '\u{C}'];

/// The text at the start of a line without a star, but for white space up to a form feed. That goes when
/// the comment is moved.
fn after_form_feeds(text: &str) -> &str {
    let rest = text.trim_start_matches(BLANKS);
    let blanks = text.strip_suffix(rest).unwrap_or_default();
    let last = blanks.rfind('\u{C}').map_or(0, |last| last + 1);
    text.get(last..).unwrap_or(rest)
}

/// What text beside an HTML comment is marked with.
const BESIDE: &str = "\n<beside>\n";

/// The last thing that was read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Last {
    #[default]
    Nothing,
    Word,
    /// The name of a block tag, after which an empty line starts no paragraph.
    Tag,
    /// What starts something that the next words are in.
    Start,
    Comment,
    Block,
}

/// The description of a comment, or one block tag of it.
#[derive(Debug, Default)]
pub(crate) struct Part {
    /// Where it starts in the file. The description starts with the file.
    pub(crate) start: usize,
    /// The `@` and the name of the tag.
    pub(crate) tag: String,
    pub(crate) content: String,
}

/// The text that stands for a comment.
#[derive(Debug, Default)]
struct Text {
    /// Whether the comment is one of the result.
    is_result: bool,
    /// The parts before the one that is read.
    parts: Vec<Part>,
    part_start: usize,
    part_tag: String,
    /// The text of the part that is read.
    content: String,
    last: Last,
    has_space: bool,
    line_breaks: usize,
    /// An end tag that says nothing when nothing is next that would come to be in what it ended.
    end: Option<String>,
    /// The same, while an HTML comment after it is read.
    end_before_comment: Option<String>,
}

impl Text {
    fn read(&mut self, comment: &DocComment, places: &Places) {
        let mut own = places.own.iter().peekable();
        let mut exact = places.exact.iter().peekable();
        let mut whole = places.whole.iter().peekable();
        let mut spaces = places.spaces.iter().peekable();
        // The white space after the name of a tag that is written in its own way, and where the last ends.
        let mut space = None;
        let mut space_end = 0;
        let (mut exact_end, mut whole_end) = (0, 0);
        // The place that is read, and where it ends.
        let mut at: Option<(Place, usize)> = None;
        let mut last = PieceKind::Open;
        for piece in comment.pieces() {
            // A line without a star starts here.
            let follows_break = std::mem::replace(&mut last, piece.kind()) == PieceKind::LineBreak;
            if piece.kind().is_frame() {
                continue;
            }
            let range = piece.range().to_usize();
            let is_line_break = piece.kind() == PieceKind::LineBreak;
            while let Some(whole) = whole.next_if(|whole| whole.start <= range.start) {
                whole_end = whole_end.max(whole.end);
            }
            if let Some((place, _)) = at.take_if(|(_, end)| *end <= range.start) {
                self.leave(place);
            }
            if let Some((own, place)) = own.next_if(|(own, _)| own.start <= range.start) {
                let text = comment.source().as_str().get(own.clone());
                if *place == Place::Tag {
                    self.parts.push(Part {
                        start: self.part_start,
                        tag: std::mem::take(&mut self.part_tag),
                        content: std::mem::take(&mut self.content),
                    });
                    self.part_start = own.start;
                    let tag = comment.source().as_str().get(own.clone());
                    tag.unwrap_or_default().clone_into(&mut self.part_tag);
                }
                self.enter(*place, text.unwrap_or_default());
                at = Some((*place, own.end));
            }
            if matches!(at, Some((Place::Paragraph | Place::Break | Place::End, _))) {
                continue;
            }
            if let Some((_, is_after_line, next)) =
                spaces.next_if(|(start, ..)| *start <= range.start)
            {
                space = self.space_of_tag(next, *is_after_line, comment.source().as_str());
            }
            if let Some(exact) = exact.next_if(|exact| exact.start <= range.start) {
                self.word("");
                exact_end = exact.end;
            }
            if let Some((space, text)) = space.take_if(|(space, _)| space.start <= range.start) {
                self.content.push_str(text);
                space_end = space.end;
            }
            if range.start < space_end {
                continue;
            }
            if range.start < exact_end {
                if is_line_break {
                    let end = self.content.trim_end_matches(BLANKS).len();
                    self.content.truncate(end);
                }
                let text = piece.text();
                let start = if follows_break {
                    after_form_feeds(text)
                } else {
                    text
                };
                self.content
                    .push_str(if is_line_break { "\n" } else { start });
            } else if is_line_break {
                self.has_space = true;
                self.line_breaks += usize::from(range.start >= whole_end);
            } else {
                for (index, word) in piece.text().split(BLANKS).enumerate() {
                    self.has_space |= index > 0;
                    if !word.is_empty() {
                        self.word(word);
                    }
                }
            }
        }
        if let Some((place, _)) = at {
            self.leave(place);
        }
    }

    /// The white space after the name of a tag that is next, with what is written for it, if that is not
    /// what is written for any other.
    fn space_of_tag<'t>(
        &self,
        space: &TagSpace,
        is_after_line: bool,
        source: &'t str,
    ) -> Option<(Range<usize>, &'t str)> {
        let is_after_space =
            is_after_line || self.has_space || !matches!(self.last, Last::Word | Last::Comment);
        let text = if space.may_be_one_space(is_after_space) {
            Some(" ")
        } else {
            space.shown(source, is_after_space)
        };
        text.map(|text| (space.range.clone(), text))
    }

    /// Adds the end tag of an item, before something that would be in the item without it.
    fn end_item(&mut self) {
        if let Some(end) = self.end.take_if(|end| !end.starts_with("</p")) {
            self.content.push_str(&end);
        }
    }

    /// Adds what comes before something with a place of its own.
    fn enter(&mut self, place: Place, text: &str) {
        let start = text.get(..3).unwrap_or(text).to_ascii_lowercase();
        let is_item = ["<li", "<dt", "<dd"].contains(&start.as_str());
        let is_next_to_item = matches!(place, Place::Start | Place::Block | Place::Paragraph);
        if is_next_to_item && !is_item && !start.starts_with("</") {
            self.end_item();
        }
        match place {
            // It is read as a word, and only what is after it has a place of its own.
            Place::HeadingEnd => {
                self.line_breaks = 0;
                return;
            }
            Place::End => {
                // A paragraph has ended before the end of a list or the like. An item has not, and what its
                // end tag says is not less with a `</p>` after it.
                let is_paragraph = start == "</p";
                if !is_paragraph || self.last != Last::Block && self.end.is_none() {
                    self.end = Some(text.to_ascii_lowercase());
                }
                self.line_breaks = 0;
                return;
            }
            // One before all words says nothing.
            Place::Paragraph if self.last == Last::Nothing => {
                self.end = None;
                return;
            }
            Place::Break => {
                let end = self.end.take();
                self.content.push_str(&end.unwrap_or_default());
            }
            Place::Comment => {
                self.end_before_comment = self.end.take();
                if self.last == Last::Word && !self.has_space {
                    self.content.push_str(BESIDE);
                }
            }
            _ => {}
        }
        self.part(match place {
            Place::Paragraph => "\n<p>\n",
            Place::Break => "\n<br>\n",
            _ => "\n",
        });
        self.last = Last::Start;
    }

    /// Adds what comes after something with a place of its own.
    fn leave(&mut self, place: Place) {
        self.last = match place {
            Place::Paragraph | Place::Break | Place::End => return,
            Place::Tag => Last::Tag,
            Place::Start => Last::Start,
            Place::Comment => Last::Comment,
            Place::HeadingEnd | Place::Block => Last::Block,
        };
        if place != Place::Tag {
            self.part("\n");
        }
        if place == Place::Comment {
            // The text after the comment is still text after the end tag.
            self.end = self.end_before_comment.take();
        }
    }

    /// Parts what follows from what was read.
    fn part(&mut self, text: &str) {
        self.content.push_str(text);
        self.end = None;
        self.has_space = false;
        self.line_breaks = 0;
    }

    /// Adds a word, with what is between it and what was read.
    fn word(&mut self, word: &str) {
        if self.last == Last::Word && self.line_breaks > 1 {
            self.end_item();
            self.part(if self.is_result {
                "\n<empty>\n"
            } else {
                "\n<p>\n"
            });
        }
        if let Some(end) = self.end.take() {
            self.content.push_str(&end);
        }
        match self.last {
            Last::Word | Last::Tag if self.has_space => self.content.push(' '),
            Last::Comment if !self.has_space => self.content.push_str(BESIDE),
            _ => {}
        }
        self.content.push_str(word);
        self.last = Last::Word;
        self.has_space = false;
        self.line_breaks = 0;
    }
}

/// The text of a comment with its Unicode escapes translated.
pub(crate) fn text_of(comment: SyntaxToken<'_>) -> String {
    let units = units(comment.tree().text(), comment.range());
    let characters = units.into_iter().flatten().map(|unit| match unit.value {
        UnitValue::Character(character) => character,
        UnitValue::Surrogate(_) => '?',
    });
    characters.collect()
}

/// How many lines of a comment start with `@deprecated`, which javac looks for without reading the
/// comment as documentation: after white space and stars, and with white space or nothing after it.
fn deprecated(comment: SyntaxToken<'_>) -> usize {
    let text = text_of(comment);
    let end = text.len().saturating_sub(2);
    let lines = text.get(2..end).unwrap_or_default().split(['\r', '\n']);
    let is_space = |character: char| character.is_whitespace();
    let starts = lines.filter(|line| {
        let text = line.trim_start_matches(BLANKS).trim_start_matches('*');
        let text = text.trim_start_matches(BLANKS);
        let after = text.strip_prefix("@deprecated");
        after.is_some_and(|after| after.is_empty() || after.starts_with(is_space))
    });
    starts.count()
}
