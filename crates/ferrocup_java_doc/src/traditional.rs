//! The parser of the traditional form, a comment written between `/**` and `*/`.
//!
//! Each rule was found by running the JDK of every version. `tools/doc-comments/comments` has a comment
//! for each case, with the answers of the JDKs, and the tests compare with those.
//!
//! The parser goes over the content once, left to right, and writes down the steps that build the
//! tree. Where a tag or an element turns out not to be one, it drops the steps since its start.

use std::collections::BTreeSet;
use std::fmt;
use std::mem;
use std::sync::Arc;

use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

use crate::commonmark;
use crate::content::{Content, Item, is_blank, is_space};
use crate::markdown::Lines;
use crate::readings::{BlockTag, InlineTag, Reading, Readings};
use crate::reference::{self, Event, LoneName, ReferenceError, Referent};
use crate::{BuildError, DocBuilder, DocComment, DocProblem, DocProblemKind, NodeKind, PieceKind};

/// How deep inline tags nest in one comment. The `{@` of a tag that is deeper is erroneous, and what is
/// after it is read as the text around it is.
pub const NESTING_LIMIT: usize = 32;

/// How many steps, for each character of a comment, the parser takes for elements that turn out to
/// be none. What is in the value of an attribute is not read as it is outside one, so a comment can
/// be written that makes the parser read to its end from each `<`. After this many the `<` of every
/// start tag is erroneous at once, also of one that is well formed, so that work stays linear. That
/// is no comment that a person writes: reading all of a comment is one step or a few for each
/// character.
const MOST_WASTED: u64 = 64;

/// Why a comment has no tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocError {
    /// The range is not that of a comment from its `/**` to its `*/`. The caller made a mistake.
    NotAComment(TextRange),
    /// The parser described a wrong tree. It is a mistake in Ferrocup, whatever the text.
    Broken(BuildError),
}

impl fmt::Display for DocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAComment(range) => write!(f, "{range:?} is not a documentation comment"),
            Self::Broken(error) => write!(f, "the parser described a wrong tree: {error}"),
        }
    }
}

impl std::error::Error for DocError {}

/// Reads the traditional documentation comment at `comment` in the text of a file, as the JDK of
/// `version` reads it.
///
/// The range is that of one comment token, from its `/**` to its `*/`. Whatever is between the two,
/// the comment has a tree. What is wrong there is in the list of [problems](DocComment::problems).
///
/// # Errors
///
/// Gives the range back when it is not that of such a comment.
pub fn parse_traditional(
    text: &Arc<SourceText>,
    comment: TextRange,
    version: JavaVersion,
) -> Result<DocComment, DocError> {
    let (tree, _) = parse(text, comment, version)?;
    Ok(tree)
}

/// The tree, and how many steps the parser took.
fn parse(
    text: &Arc<SourceText>,
    comment: TextRange,
    version: JavaVersion,
) -> Result<(DocComment, u64), DocError> {
    let readings = Readings::new(version);
    let content =
        Content::traditional(text, comment, readings).ok_or(DocError::NotAComment(comment))?;
    build(
        text,
        comment,
        &content,
        Parser::new(&content.items, readings),
    )
}

/// Has the parser read the content, and builds the tree that it describes. Gives the steps that the parser
/// took too.
pub(crate) fn build(
    text: &Arc<SourceText>,
    comment: TextRange,
    content: &Content,
    mut parser: Parser<'_>,
) -> Result<(DocComment, u64), DocError> {
    parser.comment();
    let Parser {
        mut events,
        mut problems,
        mut steps,
        lines,
        readings,
        ..
    } = parser;
    if lines.is_some() {
        let (read, more) = commonmark::read(&content.items, readings, events, &mut problems);
        events = read;
        steps += more;
    }
    problems.sort_by_key(|problem| (problem.range.start(), problem.range.end()));

    let mut builder = DocBuilder::new(Arc::clone(text), comment);
    builder.start_node(NodeKind::Comment);
    for &(kind, range) in &content.open {
        builder.piece(kind, range);
    }
    for event in events {
        match event {
            Event::Start(kind) => builder.start_node(kind),
            Event::Finish => builder.finish_node(),
            Event::Piece(kind, start, end) => {
                let items = content.items.get(start..end).unwrap_or_default();
                add_pieces(&mut builder, kind, items, &content.line_markers);
            }
        }
    }
    if let Some(close) = content.close {
        builder.piece(PieceKind::Close, close);
    }
    builder.finish_node();
    for problem in problems {
        builder.problem(problem);
    }
    let tree = builder.finish().map_err(DocError::Broken)?;
    Ok((tree, steps))
}

/// Adds a run of content to the tree: a piece for each word, each run of white space, each line
/// terminator, and each part of what is before the content of a line.
fn add_pieces(
    builder: &mut DocBuilder,
    kind: PieceKind,
    items: &[Item],
    line_markers: &[TextRange],
) {
    let mut add = |kind, start: Offset, end: Offset| {
        // The two are in order, as the items are.
        if start < end
            && let Some(range) = TextRange::new(start, end)
        {
            builder.piece(kind, range);
        }
    };
    let same = |a: &Item, b: &Item| {
        a.value != '\n' && b.value != '\n' && is_blank(a.value) == is_blank(b.value)
    };
    for run in items.chunk_by(same) {
        let (Some(first), Some(last)) = (run.first(), run.last()) else {
            continue;
        };
        if first.value == '\n' {
            add(PieceKind::LineBreak, first.start, first.margin);
            let mut margin = first.margin;
            let marker = line_markers.partition_point(|marker| marker.start() < margin);
            if let Some(marker) = line_markers.get(marker) {
                add(PieceKind::Margin, margin, marker.start());
                add(PieceKind::LineMarker, marker.start(), marker.end());
                margin = marker.end();
            }
            add(PieceKind::Margin, margin, first.end);
        } else if is_blank(first.value) {
            add(PieceKind::Whitespace, first.start, last.end);
        } else {
            add(kind, first.start, last.end);
        }
    }
}

/// What a run of inline content is in, which says how it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Within {
    /// The description of the comment or of a block tag. It ends before the next block tag.
    Block,
    /// The label or the description of an inline tag. It ends at the `}` of the tag.
    Label {
        /// Whether an inline tag can be in it.
        tags: bool,
    },
    /// The value of an attribute, which ends at its quote. HTML is not read in it.
    Quoted(char),
    /// The value of an attribute without quotes.
    Unquoted,
}

/// What a search looks for.
#[derive(Clone, Copy, Debug)]
enum Goal {
    CommentEnd,
    CdataEnd,
    GreaterThan,
}

/// The start of a node, to go back to when it turns out not to be one.
#[derive(Clone, Copy, Debug)]
struct Mark {
    at: usize,
    events: usize,
    problems: usize,
}

/// What reading a tag in braces came to: `None` when its `}` is next, whether a line ended last when
/// a label is, or what is wrong.
type ReadTag = Result<Option<bool>, DocProblemKind>;

pub(crate) struct Parser<'a> {
    pub(crate) items: &'a [Item],
    pub(crate) at: usize,
    pub(crate) readings: Readings,
    events: Vec<Event>,
    problems: Vec<DocProblem>,
    /// Each `<` that was found to start no HTML, with how deep it was in inline tags. A value of an
    /// attribute is read again when the element around it is not one, and this keeps that from doubling
    /// with each level.
    not_html: BTreeSet<(usize, usize)>,
    /// The steps taken for a `<` that started no HTML.
    wasted: u64,
    /// For each goal, where the last search started and what it found.
    found: [Option<(usize, Option<usize>)>; 3],
    /// Whether a string was just left at an `@` that starts another tag.
    is_at_a_tag: bool,
    /// The end of the last thing in a value of an attribute after which an `@` is not the first of its
    /// line, until a line ends again. Text is none, as the JDK has it. In a tag, the same for
    /// what it takes. It may also be a later place, when no line ends between the two.
    pub(crate) on_this_line: usize,
    pub(crate) steps: u64,
    /// What is known of the lines, when the comment is a Markdown one.
    pub(crate) lines: Option<Lines>,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(items: &'a [Item], readings: Readings) -> Self {
        Self {
            items,
            at: 0,
            readings,
            events: Vec::new(),
            problems: Vec::new(),
            not_html: BTreeSet::new(),
            wasted: 0,
            found: [None; 3],
            is_at_a_tag: false,
            on_this_line: 0,
            steps: 0,
            lines: None,
        }
    }

    // Looking at the content.

    pub(crate) fn value(&self, at: usize) -> Option<char> {
        self.items.get(at).map(|item| item.value)
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.value(self.at)
    }

    fn is_at(&self, text: &str) -> bool {
        let here = self.items.get(self.at..).unwrap_or_default();
        text.len() <= here.len() && here.iter().zip(text.chars()).all(|(i, c)| i.value == c)
    }

    /// How many characters from `at` on are wanted.
    pub(crate) fn count(&mut self, at: usize, wanted: impl Fn(char) -> bool) -> usize {
        let rest = self.items.get(at..).unwrap_or_default();
        let count = rest.iter().take_while(|item| wanted(item.value)).count();
        self.steps += count as u64 + 1;
        count
    }

    fn string(&self, start: usize, end: usize) -> String {
        let items = self.items.get(start..end).unwrap_or_default();
        items.iter().map(|item| item.value).collect()
    }

    /// The end of the content between `start` and `end` without the white space at its end.
    fn trimmed(&mut self, start: usize, end: usize) -> usize {
        let items = self.items.get(start..end).unwrap_or_default();
        let space = items.iter().rev().take_while(|item| is_space(item.value));
        let count = space.count();
        self.steps += count as u64 + 1;
        end - count
    }

    fn find(&mut self, goal: Goal, from: usize) -> Option<usize> {
        let (slot, wanted) = match goal {
            Goal::CommentEnd => (0, "-->"),
            Goal::CdataEnd => (1, "]]>"),
            Goal::GreaterThan => (2, ">"),
        };
        if let Some(Some((start, found))) = self.found.get(slot).copied()
            && start <= from
            && found.is_none_or(|found| found >= from)
        {
            return found;
        }
        let rest = self.items.get(from..).unwrap_or_default();
        let mut windows = rest.windows(wanted.len());
        let index = windows.position(|window| {
            let mut pairs = window.iter().zip(wanted.chars());
            pairs.all(|(item, character)| item.value == character)
        });
        self.steps += index.unwrap_or(rest.len()) as u64 + 1;
        let found = index.map(|index| from + index);
        if let Some(slot) = self.found.get_mut(slot) {
            *slot = Some((from, found));
        }
        found
    }

    // Writing down the tree.

    /// Takes everything up to `end`. White space in it becomes pieces of its own.
    fn take(&mut self, kind: PieceKind, end: usize) {
        let start = self.at;
        self.at = end;
        if start >= end {
            return;
        }
        if kind == PieceKind::Text
            && let Some(Event::Piece(PieceKind::Text, _, last)) = self.events.last_mut()
            && *last == start
        {
            *last = end;
        } else {
            self.events.push(Event::Piece(kind, start, end));
        }
    }

    pub(crate) fn take_text(&mut self, length: usize) {
        self.take(PieceKind::Text, self.at + length);
    }

    pub(crate) fn take_mark(&mut self, length: usize) {
        self.take(PieceKind::Mark, self.at + length);
    }

    /// Takes white space, and says whether a line ended in it.
    pub(crate) fn take_space(&mut self) -> bool {
        let count = self.count(self.at, is_space);
        let space = self.items.get(self.at..self.at + count);
        let ends_line = space.is_some_and(|space| space.iter().any(|item| item.value == '\n'));
        self.take_text(count);
        ends_line
    }

    fn start(&mut self, kind: NodeKind) -> Mark {
        let mark = Mark {
            at: self.at,
            events: self.events.len(),
            problems: self.problems.len(),
        };
        self.events.push(Event::Start(kind));
        mark
    }

    /// Finishes the node that is open. A node with nothing in it is dropped.
    fn finish(&mut self) {
        if let Some(Event::Start(_)) = self.events.last() {
            self.events.pop();
        } else {
            self.events.push(Event::Finish);
        }
    }

    fn go_back(&mut self, mark: Mark) {
        self.at = mark.at;
        self.events.truncate(mark.events);
        self.problems.truncate(mark.problems);
    }

    /// Lists a problem with the content between `start` and `end`, which is not empty.
    fn report(&mut self, kind: DocProblemKind, start: usize, end: usize) {
        let first = self.items.get(start);
        let last = end.checked_sub(1).and_then(|last| self.items.get(last));
        if let (Some(first), Some(last)) = (first, last)
            && let Some(range) = TextRange::new(first.start, last.end)
        {
            self.problems.push(DocProblem { kind, range });
        }
    }

    /// Drops what was read since `mark`, and makes everything from there to `end` erroneous.
    fn fail(&mut self, mark: Mark, end: usize, kind: DocProblemKind) {
        self.go_back(mark);
        self.start(NodeKind::Erroneous);
        self.take(PieceKind::Text, end);
        self.finish();
        let end = self.trimmed(mark.at, end);
        self.report(kind, mark.at, end);
    }

    // The comment and its block tags.

    fn comment(&mut self) {
        self.take_space_before_content();
        self.start(NodeKind::Description);
        self.description(true);
        // Only a block tag ends the description before the content ends.
        while self.peek().is_some() {
            self.take_list_markers();
            self.block_tag();
        }
    }

    /// Reads the description of the comment or of a block tag, whose node is open, and finishes it.
    /// The white space at its end is outside.
    fn description(&mut self, line_start: bool) {
        self.content(Within::Block, line_start, 0);
        let end = self.at;
        if let Some(&Event::Piece(PieceKind::Text, start, _)) = self.events.last() {
            let trimmed = self.trimmed(start, end);
            self.events.pop();
            self.at = start;
            self.take(PieceKind::Text, trimmed);
        }
        self.finish();
        self.take(PieceKind::Text, end);
    }

    fn block_tag(&mut self) {
        let mark = self.start(NodeKind::BlockTag);
        self.take_mark(1);
        let name = self.tag_name();
        let ends_at_a_tag = self.peek() == Some('@');
        // Where an `@` starts another tag, though only what the tag took is before it.
        let mut line_start = !self.readings.has(Reading::NameEndsLineStart);
        let read = match name.as_deref() {
            None => Err(DocProblemKind::MissingTagName),
            Some(name) => self.block_argument(name, &mut line_start),
        };
        match read {
            Ok(has_description) => {
                if has_description {
                    self.start(NodeKind::Description);
                    self.description(line_start);
                }
                self.finish();
            }
            Err(kind) => {
                // Whatever is left of the tag is read, only to find where it ends.
                line_start |= mem::take(&mut self.is_at_a_tag) || self.starts_line(self.at);
                // At every version a tag starts right after the name of a misplaced one.
                if kind != DocProblemKind::MisplacedTag || !ends_at_a_tag {
                    self.content(Within::Block, line_start, 0);
                }
                // In a Markdown comment the marker of an item is part of it too.
                self.take_list_markers();
                let end = self.at;
                let trimmed = self.trimmed(mark.at, end);
                self.fail(mark, trimmed, kind);
                self.take(PieceKind::Text, end);
            }
        }
    }

    /// Reads what a block tag takes before its description, and the white space after it. Says whether
    /// it takes a description at all.
    fn block_argument(
        &mut self,
        name: &str,
        line_start: &mut bool,
    ) -> Result<bool, DocProblemKind> {
        let tag = self.readings.block_tag(name);
        if tag == BlockTag::Description {
            *line_start |= self.take_space_before_content();
            return Ok(true);
        }
        *line_start |= self.take_space();
        match tag {
            BlockTag::Description => {}
            BlockTag::Misplaced => return Err(DocProblemKind::MisplacedTag),
            BlockTag::Param => {
                self.has_argument(*line_start)?;
                if self.peek() == Some('<') {
                    self.take_mark(1);
                    self.identifier()?;
                    if self.peek() != Some('>') {
                        return Err(DocProblemKind::UnexpectedContent);
                    }
                    self.take_mark(1);
                } else {
                    self.identifier()?;
                }
            }
            BlockTag::Type => {
                self.type_reference(line_start)?;
            }
            BlockTag::SerialField => {
                self.has_argument(*line_start)?;
                self.identifier()?;
                *line_start |= self.take_space();
                self.type_reference(line_start)?;
            }
            BlockTag::Spec => {
                self.has_argument(*line_start)?;
                let end = self.word_end();
                if end == self.at {
                    return Err(DocProblemKind::MissingArgument);
                }
                self.take(PieceKind::Text, end);
                *line_start = self.take_space();
                // The title is not left out. It may start with an escape.
                let escapes = self.readings.has(Reading::Escapes);
                if !(escapes && self.is_escape(*line_start)) {
                    self.has_argument(*line_start)?;
                }
                return Ok(true);
            }
            BlockTag::See => {
                self.has_argument(*line_start)?;
                match self.peek() {
                    Some('<') => return Ok(true),
                    Some('"') => {
                        let end = self.quote_end(*line_start);
                        self.take(PieceKind::Text, end.unwrap_or_else(|stop| stop));
                        end.map_err(|_| DocProblemKind::UnexpectedContent)?;
                        self.take_space();
                        // Another tag may start right after the string.
                        *line_start = true;
                        return match self.peek() {
                            None | Some('@') => Ok(false),
                            Some(_) => Err(DocProblemKind::UnexpectedContent),
                        };
                    }
                    first => {
                        *line_start = false;
                        self.reference(LoneName::Type)?;
                        // The JDK of every version refuses a reference here that starts with a
                        // character from outside the Basic Multilingual Plane, though not one that
                        // has it further on.
                        if !first.is_none_or(is_in_plane) {
                            return Err(DocProblemKind::MalformedReference);
                        }
                    }
                }
            }
        }
        // A reference may have ended with a line.
        let ends_line = if matches!(tag, BlockTag::Type | BlockTag::See) {
            self.take_space_before_content()
        } else {
            self.take_space()
        };
        *line_start |= ends_line || self.starts_line(self.at);
        Ok(true)
    }

    /// Says that a tag needs something, when the content ends here or another tag starts.
    fn has_argument(&self, line_start: bool) -> Result<(), DocProblemKind> {
        match self.peek() {
            None => Err(DocProblemKind::MissingArgument),
            Some('@') if line_start => Err(DocProblemKind::MissingArgument),
            Some(_) => Ok(()),
        }
    }

    fn type_reference(&mut self, line_start: &mut bool) -> Result<(), DocProblemKind> {
        self.has_argument(*line_start)?;
        *line_start = false;
        let referent = self.reference(LoneName::Type)?;
        if referent != Referent::Type && self.readings.has(Reading::TypesOnly) {
            return Err(DocProblemKind::MalformedReference);
        }
        Ok(())
    }

    // Names, words and references.

    /// Takes the name of a tag, if one is here.
    fn tag_name(&mut self) -> Option<String> {
        self.peek().filter(|&first| is_letter(first))?;
        let dashes = self.readings.has(Reading::DashInNames);
        let length = self.count(self.at, |character| {
            is_letter_or_digit(character)
                || matches!(character, '_' | '.')
                || (dashes && matches!(character, '-' | ':'))
        });
        let name = self.string(self.at, self.at + length);
        self.take(PieceKind::Name, self.at + length);
        Some(name)
    }

    /// Takes a name of Java (JLS 3.8). Unlike a name in a reference, it has no character from outside
    /// the Basic Multilingual Plane, at every version: the JDK ends it before one.
    fn identifier(&mut self) -> Result<(), DocProblemKind> {
        let readings = self.readings;
        let starts = |character| is_in_plane(character) && readings.starts_name(character);
        if !self.peek().is_some_and(starts) {
            return Err(DocProblemKind::UnexpectedContent);
        }
        let length = self.count(self.at, |character| {
            is_in_plane(character) && readings.continues_name(character)
        });
        self.take(PieceKind::Name, self.at + length);
        Ok(())
    }

    /// Where the word ends that starts here: at white space, or at the `}` of the tag around it.
    fn word_end(&mut self) -> usize {
        let mut end = self.at;
        let mut braces = 0_usize;
        let mut counts = self.readings.has(Reading::BracesInWords);
        while let Some(character) = self.value(end) {
            counts |= character == '{' && self.value(end + 1) == Some('@');
            match character {
                '{' => braces += 1,
                '}' if braces <= usize::from(!counts) => break,
                '}' => braces -= 1,
                _ if is_space(character) => break,
                _ => {}
            }
            end += 1;
        }
        self.steps += (end - self.at) as u64;
        end
    }

    /// Where the string ends that starts here with a quote, or where the search for its end stops:
    /// at the end of the content, or at an `@` after the end of a line.
    fn quote_end(&mut self, mut line_start: bool) -> Result<usize, usize> {
        line_start &= !self.readings.has(Reading::NameEndsLineStart);
        let mut end = self.at + 1;
        while let Some(character) = self.value(end) {
            self.steps += 1;
            match character {
                '"' => return Ok(end + 1),
                '\n' => line_start = true,
                '@' if line_start => {
                    self.is_at_a_tag = true;
                    return Err(end);
                }
                _ => {}
            }
            end += 1;
        }
        Err(end)
    }

    /// Takes a reference. When it cannot be read, all that was meant as one is passed over.
    fn reference(&mut self, lone_name: LoneName) -> Result<Referent, DocProblemKind> {
        let mut end = self.at;
        // White space is part of a reference between brackets.
        let mut brackets = 0_i64;
        let mut line_start = false;
        while let Some(character) = self.value(end) {
            match character {
                '(' | '<' => brackets += 1,
                ')' | '>' => brackets -= 1,
                '}' => break,
                '@' if line_start => break,
                _ if is_space(character) && brackets == 0 => break,
                _ => {}
            }
            line_start = character == '\n' || (line_start && is_blank(character));
            end += 1;
        }
        self.steps += (end - self.at) as u64;
        let read = reference::read(
            self.items,
            self.at,
            end,
            lone_name,
            self.readings,
            &mut self.events,
        );
        self.at = end;
        match read {
            Ok(_) if brackets > 0 => Err(DocProblemKind::MalformedReference),
            Ok(referent) => Ok(referent),
            Err(ReferenceError::Malformed) => Err(DocProblemKind::MalformedReference),
            Err(ReferenceError::TooDeep) => Err(DocProblemKind::NestingTooDeep),
        }
    }

    // Inline content.

    /// Reads inline content, and says whether its end was found: the `}` of a tag, or the end of a
    /// value. It is left there. `line_start` says whether an `@` here is the first of its line.
    fn content(&mut self, within: Within, mut line_start: bool, depth: usize) -> bool {
        if self.lines.is_some() {
            return self.markdown(within, line_start, depth);
        }
        let html = matches!(within, Within::Block | Within::Label { .. });
        let escapes = self.readings.has(Reading::Escapes);
        // Text on a line does not keep an `@` after it from ending a label or a value.
        let passes_text = within != Within::Block && self.ends_at_a_tag(within);
        let is_label = matches!(within, Within::Label { .. });
        let mut braces = 0_usize;
        while let Some(character) = self.peek() {
            self.steps += 1;
            let was_line_start = line_start;
            line_start = character == '\n'
                || (line_start && is_blank(character))
                || (line_start
                    && passes_text
                    && character != '{'
                    && !(is_label && character == '}'));
            match (character, within) {
                (_, Within::Quoted(quote)) if character == quote => return true,
                (_, Within::Unquoted) if is_space(character) || character == '>' => return true,
                ('"' | '\'' | '=' | '<' | '`', Within::Unquoted) => return false,
                ('}', Within::Label { .. }) => {
                    if braces == 0 {
                        return true;
                    }
                    braces -= 1;
                    self.take_text(1);
                }
                ('@', _) if html && escapes && self.is_escape(was_line_start) => {
                    self.escape(2);
                }
                ('@', _) if was_line_start && self.ends_at_a_tag(within) => return false,
                ('{', _) if self.value(self.at + 1) == Some('@') => {
                    let before = self.on_this_line;
                    braces += self.open_brace(within, depth, &mut line_start);
                    self.on_this_line = if line_start { before } else { self.at };
                }
                ('{', _) => {
                    braces += 1;
                    self.take_text(1);
                    self.on_this_line = self.at;
                }
                ('<', _) if html => {
                    line_start = self.html(depth);
                }
                ('>', Within::Block) if !self.readings.has(Reading::LoneGreaterThan) => {
                    let mark = self.start(NodeKind::Erroneous);
                    self.fail(mark, self.at + 1, DocProblemKind::MalformedHtml);
                }
                ('&', _) => {
                    self.entity();
                    self.on_this_line = self.at;
                    line_start = false;
                }
                _ => self.take_text(1),
            }
        }
        within == Within::Block
    }

    /// Whether only white space is before a place on its line.
    pub(crate) fn starts_line(&mut self, at: usize) -> bool {
        let before = self.items.get(..at).unwrap_or_default();
        let blanks = before.iter().rev();
        let count = blanks.take_while(|item| is_blank(item.value)).count();
        self.steps += count as u64 + 1;
        let last = before.len().checked_sub(count + 1);
        last.is_none_or(|last| self.value(last) == Some('\n'))
    }

    /// Whether a line ends between `on_this_line` and here. That place moves on to the end of the
    /// line, or to here when there is none, so that nothing is looked at twice: an element asks this
    /// for each of its attributes.
    fn has_line_end(&mut self) -> bool {
        let passed = self.items.get(self.on_this_line..self.at);
        let passed = passed.unwrap_or_default();
        let line_end = passed.iter().position(|item| item.value == '\n');
        let looked_at = line_end.unwrap_or(passed.len());
        self.steps += looked_at as u64 + 1;
        self.on_this_line += looked_at;
        line_end.is_some()
    }

    /// Whether an `@` at the start of a line ends the content that it is in.
    fn ends_at_a_tag(&self, within: Within) -> bool {
        match within {
            Within::Block => true,
            Within::Label { .. } => !self.readings.has(Reading::AtSignInLabels),
            Within::Quoted(_) => !self.readings.has(Reading::AtSignInValues),
            // It ended with the line.
            Within::Unquoted => false,
        }
    }

    /// Whether the `@` here starts an escape: `@@` or `@*` at the start of a line, and `@/` after an
    /// asterisk.
    pub(crate) fn is_escape(&self, line_start: bool) -> bool {
        match self.value(self.at + 1) {
            Some('@' | '*') => line_start,
            Some('/') => self.at.checked_sub(1).and_then(|at| self.value(at)) == Some('*'),
            _ => false,
        }
    }

    pub(crate) fn escape(&mut self, length: usize) {
        self.start(NodeKind::Escape);
        self.take_mark(length);
        self.finish();
    }

    /// Reads from a `{` with an `@` after it, and gives the number of braces it leaves open in the
    /// text around it. `line_start` becomes whether an `@` after it is the first of its line.
    pub(crate) fn open_brace(
        &mut self,
        within: Within,
        depth: usize,
        line_start: &mut bool,
    ) -> usize {
        let escapes = if matches!(within, Within::Label { .. }) {
            Reading::EscapedTagInLabels
        } else {
            Reading::Escapes
        };
        if self.value(self.at + 2) == Some('@') && self.readings.has(escapes) {
            self.take_text(1);
            self.escape(2);
            return 1;
        }
        if within == (Within::Label { tags: false }) {
            self.take_text(2);
            return 1;
        }
        if depth == NESTING_LIMIT {
            let mark = self.start(NodeKind::Erroneous);
            self.fail(mark, mark.at + 2, DocProblemKind::NestingTooDeep);
            return 1;
        }
        *line_start = self.inline_tag(within, depth + 1);
        0
    }

    fn entity(&mut self) {
        let mark = self.start(NodeKind::Entity);
        self.take_mark(1);
        let length = if self.peek() == Some('#') {
            self.take_mark(1);
            if matches!(self.peek(), Some('x' | 'X')) {
                self.take_mark(1);
                self.count(self.at, |character| character.is_ascii_hexdigit())
            } else {
                self.count(self.at, |character| character.is_ascii_digit())
            }
        } else if self.peek().is_some_and(is_letter) {
            self.count(self.at, |c| is_letter_or_digit(c) || c == '_')
        } else {
            0
        };
        self.take(PieceKind::Name, self.at + length);
        if length > 0 && self.peek() == Some(';') {
            self.take_mark(1);
            self.finish();
        } else {
            self.fail(mark, self.at, DocProblemKind::MalformedEntity);
        }
    }

    // Inline tags.

    /// Reads an inline tag. Says whether an `@` after it is the first of its line, which it is for the
    /// JDK also when only the `}` of the tag is before it, unless that ends a label.
    fn inline_tag(&mut self, within: Within, depth: usize) -> bool {
        let mark = self.start(NodeKind::InlineTag);
        self.take_mark(2);
        let Some(name) = self.tag_name() else {
            self.fail(mark, mark.at + 2, DocProblemKind::MissingTagName);
            return false;
        };
        let tag = self.readings.inline_tag(&name);
        // Of what these take, only a word, a reference and the body of a snippet are text to the JDK.
        let passes_text = matches!(
            tag,
            InlineTag::Index | InlineTag::Snippet | InlineTag::SystemProperty | InlineTag::Value
        );
        self.on_this_line = self.at;
        let read = match tag {
            InlineTag::Raw { .. } => self.raw_tag(),
            InlineTag::Misplaced => Err(self.whole_tag(DocProblemKind::MisplacedTag)),
            InlineTag::Nothing => {
                self.take_space();
                if self.peek() == Some('}') {
                    Ok(None)
                } else {
                    Err(self.whole_tag(DocProblemKind::UnexpectedContent))
                }
            }
            InlineTag::InheritDoc => self.inherit_doc(),
            InlineTag::Link => self.link(),
            InlineTag::Value => self.value_tag(),
            InlineTag::Index => self.index(),
            InlineTag::SystemProperty => self.system_property(),
            InlineTag::Description => Ok(Some(self.take_space())),
            InlineTag::Snippet => self.snippet(),
        };
        match read {
            Ok(None) => {
                self.take_mark(1);
                self.finish();
                // A link has a label for the JDK also when nothing is in the tag.
                tag != InlineTag::Link
                    && (self.starts_line(self.at - 1) || (passes_text && self.has_line_end()))
            }
            Ok(Some(line_start)) => {
                // `{@return}` had inline tags in it from its start, a version before the others.
                let tags = name == "return" || self.readings.has(Reading::TagsInLabels);
                self.label(mark.at, line_start, tags, depth)
            }
            Err(problem) => {
                let end = self.at;
                let kind = if end == self.items.len() && problem != DocProblemKind::MisplacedTag {
                    DocProblemKind::UnclosedInlineTag
                } else {
                    problem
                };
                // White space goes with the tag, unless the content or the tag around it ends there.
                let ends_here = match self.peek() {
                    None => true,
                    Some('@') => {
                        let line_start = self.starts_line(end);
                        let escapes = self.readings.has(Reading::Escapes);
                        line_start
                            && self.ends_at_a_tag(within)
                            && !(escapes && self.is_escape(line_start))
                    }
                    Some(_) => false,
                };
                let end = if ends_here {
                    self.trimmed(mark.at, end)
                } else {
                    end
                };
                self.fail(mark, end, kind);
                // The same holds for one character that the tag cannot have.
                mem::take(&mut self.is_at_a_tag)
                    || self.starts_line(self.at)
                    || (problem != DocProblemKind::MalformedReference
                        && self.starts_line(self.at - 1))
                    || (passes_text && self.has_line_end())
            }
        }
    }

    /// Reads the label or the description of the inline tag at `tag`, takes its `}` and finishes
    /// it. Says whether an `@` ended it instead.
    fn label(&mut self, tag: usize, line_start: bool, tags: bool, depth: usize) -> bool {
        let mark = self.start(NodeKind::Description);
        let is_closed = self.content(Within::Label { tags }, line_start, depth);
        if is_closed {
            self.finish();
            self.take_mark(1);
        } else {
            let end = self.at;
            let trimmed = self.trimmed(mark.at, end);
            // Everything after what the tag took is erroneous, and the tag stays.
            if trimmed > mark.at {
                self.fail(mark, trimmed, DocProblemKind::UnclosedInlineTag);
            } else {
                self.go_back(mark);
                self.report(DocProblemKind::UnclosedInlineTag, tag, tag + 2);
            }
            self.take(PieceKind::Text, end);
        }
        self.finish();
        !is_closed
    }

    /// Where the text ends that is not read further: at its `}`, or where the search for one stops.
    fn raw_end(&mut self, stops_at_tags: bool) -> Result<usize, usize> {
        let mut end = self.at;
        let mut braces = 0_usize;
        let mut line_start = false;
        while let Some(character) = self.value(end) {
            self.steps += 1;
            match character {
                '{' => braces += 1,
                '}' if braces == 0 => return Ok(end),
                '}' => braces -= 1,
                '@' if line_start && stops_at_tags => return Err(end),
                _ => {}
            }
            line_start = character == '\n' || (line_start && is_blank(character));
            end += 1;
        }
        Err(end)
    }

    fn raw_tag(&mut self) -> ReadTag {
        let end = self.raw_end(!self.readings.has(Reading::AtSignInRawText));
        self.take(PieceKind::Text, end.unwrap_or_else(|stop| stop));
        end.map(|_| None)
            .map_err(|_| DocProblemKind::UnclosedInlineTag)
    }

    /// Passes over the rest of a tag that is erroneous as a whole.
    fn whole_tag(&mut self, kind: DocProblemKind) -> DocProblemKind {
        // The white space before was read, so a line may have ended there.
        let start = self.trimmed(0, self.at);
        self.at = start;
        match self.raw_end(!self.readings.has(Reading::AtSignInRawText)) {
            Ok(end) => {
                self.at = end + 1;
                kind
            }
            Err(end) => {
                self.at = end;
                DocProblemKind::UnclosedInlineTag
            }
        }
    }

    /// Says that a tag must end here. The character that is here instead is passed over.
    fn must_close(&mut self) -> ReadTag {
        match self.peek() {
            Some('}') => Ok(None),
            Some(_) => {
                self.at += 1;
                Err(DocProblemKind::UnexpectedContent)
            }
            None => Err(DocProblemKind::UnclosedInlineTag),
        }
    }

    fn inherit_doc(&mut self) -> ReadTag {
        let mut line_start = self.take_space();
        if self.peek() == Some('}') {
            return Ok(None);
        }
        if !self.readings.has(Reading::InheritFrom) {
            return Err(self.whole_tag(DocProblemKind::UnexpectedContent));
        }
        self.type_reference(&mut line_start)?;
        self.take_space();
        if self.peek() == Some('}') {
            Ok(None)
        } else {
            Err(self.whole_tag(DocProblemKind::UnexpectedContent))
        }
    }

    fn link(&mut self) -> ReadTag {
        let line_start = self.take_space();
        if self.peek() == Some('}') {
            return Ok(None);
        }
        self.has_argument(line_start)?;
        self.reference(LoneName::Type)?;
        Ok(Some(self.take_space()))
    }

    fn value_tag(&mut self) -> ReadTag {
        let mut line_start = self.take_space();
        if self.readings.has(Reading::ValueFormat) && matches!(self.peek(), Some('"' | '%')) {
            self.word_or_string(line_start)?;
            line_start = self.take_space();
        }
        if self.peek() == Some('}') {
            return Ok(None);
        }
        self.has_argument(line_start)?;
        self.on_this_line = self.at;
        let lone_name = if self.readings.has(Reading::LoneMembers) {
            LoneName::Member
        } else {
            LoneName::Type
        };
        // An anchor has no value.
        if self.reference(lone_name)? == Referent::Anchor {
            return Err(DocProblemKind::MalformedReference);
        }
        self.on_this_line = self.at;
        self.take_space();
        self.must_close()
    }

    /// Takes a word, or a string in quotation marks.
    fn word_or_string(&mut self, line_start: bool) -> Result<(), DocProblemKind> {
        let is_quoted = self.peek() == Some('"');
        if self.readings.has(Reading::NameEndsLineStart) {
            self.on_this_line = self.at;
        }
        let end = if is_quoted {
            self.quote_end(line_start)
        } else {
            Ok(self.word_end())
        };
        self.take(PieceKind::Text, end.unwrap_or_else(|stop| stop));
        if !is_quoted {
            self.on_this_line = self.at;
        }
        end.map(|_| ())
            .map_err(|_| DocProblemKind::UnexpectedContent)
    }

    fn index(&mut self) -> ReadTag {
        let line_start = self.take_space();
        self.has_argument(line_start)?;
        let start = self.at;
        self.word_or_string(line_start)?;
        if self.at == start {
            return Err(DocProblemKind::MissingArgument);
        }
        if self.peek().is_none() {
            return Err(DocProblemKind::UnclosedInlineTag);
        }
        self.take_space();
        if self.peek() == Some('}') {
            return Ok(None);
        }
        Ok(Some(self.has_line_end()))
    }

    fn system_property(&mut self) -> ReadTag {
        self.take_space();
        if matches!(self.peek(), None | Some('}')) {
            return Err(DocProblemKind::MissingArgument);
        }
        // Any character may be the first.
        let part = |c| is_letter_or_digit(c) || matches!(c, '_' | '.');
        let length = 1 + self.count(self.at + 1, part);
        self.take(PieceKind::Text, self.at + length);
        self.take_space();
        self.must_close()
    }

    fn snippet(&mut self) -> ReadTag {
        loop {
            self.take_space();
            match self.peek() {
                Some('}') => return Ok(None),
                Some(':') => break,
                Some(first) if is_letter(first) => self.snippet_attribute()?,
                Some(_) => return Err(DocProblemKind::UnexpectedContent),
                None => return Err(DocProblemKind::UnclosedInlineTag),
            }
        }
        self.take_mark(1);
        self.on_this_line = self.at;
        let blanks = self.count(self.at, is_blank);
        self.take_text(blanks);
        if self.peek() != Some('\n') {
            return Err(DocProblemKind::UnexpectedContent);
        }
        self.start(NodeKind::Snippet);
        let end = self.raw_end(false);
        self.take(PieceKind::Text, end.unwrap_or_else(|stop| stop));
        self.finish();
        self.on_this_line = self.at;
        end.map(|_| None)
            .map_err(|_| DocProblemKind::UnclosedInlineTag)
    }

    fn snippet_attribute(&mut self) -> Result<(), DocProblemKind> {
        self.start(NodeKind::Attribute);
        let is_quoted = self.attribute_name_and_sign();
        match is_quoted {
            None => {}
            Some(Some(quote)) => {
                self.take_mark(1);
                let length = self.count(self.at, |character| character != quote);
                self.take_text(length);
                if self.peek().is_none() {
                    return Err(DocProblemKind::UnclosedInlineTag);
                }
                self.take_mark(1);
            }
            Some(None) => {
                let length = self.count(self.at, |character| {
                    !is_space(character)
                        && !matches!(character, '}' | ':' | '"' | '\'' | '`' | '=' | '<' | '>')
                });
                self.take_text(length);
                if matches!(self.peek(), Some('"' | '\'' | '`' | '=' | '<' | '>')) {
                    return Err(DocProblemKind::UnexpectedContent);
                }
            }
        }
        self.finish();
        Ok(())
    }

    // HTML.

    /// Reads from a `<`. When it starts nothing, it is erroneous, and what is after it is content. Says
    /// whether an `@` after it is the first of its line, as `inline_tag` does.
    fn html(&mut self, depth: usize) -> bool {
        let mark = self.start(NodeKind::Erroneous);
        let may_waste = MOST_WASTED * self.items.len() as u64;
        if !self.not_html.contains(&(mark.at, depth)) {
            let (steps, wasted) = (self.steps, self.wasted);
            self.go_back(mark);
            self.on_this_line = mark.at;
            let read = match self.value(mark.at + 1) {
                Some('!') => self.declaration(),
                Some('/') => self.end_tag(),
                Some(first) if is_letter(first) && self.wasted <= may_waste => {
                    self.start_tag(depth)
                }
                _ => false,
            };
            if read {
                return self.has_line_end();
            }
            self.not_html.insert((mark.at, depth));
            // What was wasted inside is part of the steps since then.
            self.wasted = self.wasted.max(wasted + (self.steps - steps));
        }
        self.go_back(mark);
        let end = if self.is_at("<!") && self.readings.has(Reading::Cdata) {
            self.not_a_declaration()
        } else {
            mark.at + 1
        };
        self.fail(mark, end, DocProblemKind::MalformedHtml);
        false
    }

    /// Where a `<!` that starts nothing ends, from the version that reads CDATA.
    fn not_a_declaration(&mut self) -> usize {
        let start = self.at;
        if self.value(start + 2) == Some('-') || self.starts_doctype() {
            return start + 1;
        }
        let cdata = "[CDATA[".chars().enumerate();
        let same = cdata.take_while(|&(index, c)| self.value(start + 2 + index) == Some(c));
        let same = same.count();
        if same == "[CDATA[".len() {
            // There is no `]]>`.
            self.trimmed(start, self.items.len())
        } else {
            start + 2 + same
        }
    }

    /// Whether a `<!doctype` is here.
    fn starts_doctype(&mut self) -> bool {
        let length = self.count(self.at + 2, |c| is_letter_or_digit(c) || c == '_');
        let word = self.string(self.at + 2, self.at + 2 + length);
        self.readings.has(Reading::Doctype) && word.eq_ignore_ascii_case("doctype")
    }

    fn declaration(&mut self) -> bool {
        if self.is_at("<!--") {
            return self.closed(NodeKind::HtmlComment, 4, Goal::CommentEnd, 3);
        }
        if self.readings.has(Reading::Cdata) && self.is_at("<![CDATA[") {
            let end = self.find(Goal::CdataEnd, self.at + 9);
            if let Some(end) = end {
                self.take(PieceKind::Text, end + 3);
            }
            return end.is_some();
        }
        // The character after the word is passed over, also when it is a `>`.
        self.starts_doctype() && self.closed(NodeKind::HtmlDoctype, 10, Goal::GreaterThan, 1)
    }

    /// Takes a node that is not read further, with a mark of `open` characters at its start and one
    /// of `close` at its end.
    fn closed(&mut self, kind: NodeKind, open: usize, goal: Goal, close: usize) -> bool {
        let Some(end) = self.find(goal, self.at + open) else {
            return false;
        };
        self.start(kind);
        if kind == NodeKind::HtmlDoctype {
            self.take_mark(2);
            self.take(PieceKind::Name, self.at + 7);
        } else {
            self.take_mark(open);
        }
        self.take(PieceKind::Text, end);
        self.take_mark(close);
        self.finish();
        true
    }

    fn element_name(&mut self) -> bool {
        if !self.peek().is_some_and(is_letter) {
            return false;
        }
        let length = self.count(self.at, |c| is_letter_or_digit(c) || c == '_');
        self.take(PieceKind::Name, self.at + length);
        true
    }

    fn end_tag(&mut self) -> bool {
        self.start(NodeKind::HtmlEndTag);
        self.take_mark(2);
        if !self.element_name() {
            return false;
        }
        self.take_space();
        let closes = self.peek() == Some('>');
        if closes {
            self.take_mark(1);
            self.finish();
        }
        closes
    }

    fn start_tag(&mut self, depth: usize) -> bool {
        self.start(NodeKind::HtmlStartTag);
        self.take_mark(1);
        if !self.element_name() {
            return false;
        }
        self.take_space();
        while self.peek().is_some_and(is_letter) {
            if !self.attribute(depth) {
                return false;
            }
            self.take_space();
        }
        if self.peek() == Some('/') {
            self.take_mark(1);
        }
        let closes = self.peek() == Some('>');
        if closes {
            self.take_mark(1);
            self.finish();
        }
        closes
    }

    /// Takes the name of an attribute, and its `=` with the white space around it if it has one.
    /// Gives the quote that its value starts with.
    #[expect(
        clippy::option_option,
        reason = "an attribute has no value, or one without a quote, or one with it"
    )]
    fn attribute_name_and_sign(&mut self) -> Option<Option<char>> {
        let dashes = self.readings.has(Reading::DashInNames);
        let length = self.count(self.at, |character| {
            is_letter_or_digit(character) || character == '_' || (dashes && character == '-')
        });
        self.take(PieceKind::Name, self.at + length);
        let space = self.count(self.at, is_space);
        if self.value(self.at + space) != Some('=') {
            return None;
        }
        self.take_text(space);
        self.take_mark(1);
        let space = self.count(self.at, is_space);
        let quote = self.value(self.at + space);
        // White space belongs to the attribute only when a value follows it.
        if !matches!(quote, None | Some('>' | '}' | ':')) {
            self.take_text(space);
        }
        Some(quote.filter(|quote| matches!(quote, '"' | '\'')))
    }

    fn attribute(&mut self, depth: usize) -> bool {
        self.start(NodeKind::Attribute);
        let read = match self.attribute_name_and_sign() {
            None => true,
            Some(Some(quote)) => {
                let mut line_start = false;
                if self.readings.has(Reading::QuoteEndsLineStart) {
                    self.on_this_line = self.at;
                } else {
                    line_start = self.has_line_end();
                }
                self.take_mark(1);
                let read = self.content(Within::Quoted(quote), line_start, depth);
                if read {
                    self.take_mark(1);
                }
                read
            }
            Some(None) => self.content(Within::Unquoted, false, depth),
        };
        self.finish();
        read
    }
}

/// Whether a character is in the Basic Multilingual Plane.
fn is_in_plane(character: char) -> bool {
    character <= '\u{FFFF}'
}

/// Whether a tag, an element, an attribute or an entity may start with a character. The JDK was seen
/// to take no letter from outside the Basic Multilingual Plane.
fn is_letter(character: char) -> bool {
    is_in_plane(character) && character.is_alphabetic()
}

fn is_letter_or_digit(character: char) -> bool {
    is_in_plane(character) && character.is_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Content that is repeated, and what is before and after it.
    const REPEATED: &[(&str, &str, &str)] = &[
        ("", "a ", ""),
        ("", " ", "a"),
        ("", "\n * ", "a"),
        ("", "*", ""),
        ("", "{", ""),
        ("", "}", ""),
        ("", "@", ""),
        ("", "\n@", ""),
        ("", "\n@a", ""),
        ("", "\n@param <", ""),
        ("", "\n@see \"", ""),
        ("", "\n@see A(", ""),
        ("", "\n@see A<", ""),
        ("@see ", "A<", ""),
        ("@see A(", "B, ", "C)"),
        ("@see ", "a.", "b"),
        ("@see ", "a", "/b"),
        ("@see \"", "a ", ""),
        ("", "{@", ""),
        ("", "{@@", ""),
        ("", "{@a ", ""),
        ("", "{@code ", ""),
        ("", "{@code a} ", ""),
        ("", "{@link ", ""),
        ("", "{@link A ", ""),
        ("", "{@link A(", ""),
        ("", "{@link A} ", ""),
        ("", "{@value #a ", ""),
        ("", "{@value \"", ""),
        ("", "{@value\n\"", ""),
        ("", "{@index a", ""),
        ("", "{@index \"", ""),
        ("", "{@index a ", ""),
        ("{@index ", "{a}", ""),
        ("", "{@docRoot ", ""),
        ("", "{@docRoot  ", "}"),
        ("", "{@inheritDoc A ", ""),
        ("", "{@return ", ""),
        ("", "{@return a}\n", ""),
        ("", "{@return\n", "@a"),
        ("", "{@summary\n@", ""),
        ("", "{@systemProperty ", ""),
        ("", "{@systemProperty a\n", ""),
        ("", "{@snippet ", ""),
        ("", "{@snippet a='", ""),
        ("", "{@snippet :\n", ""),
        ("{@snippet ", "a=b ", ""),
        ("", "&", ""),
        ("", "&a", ""),
        ("", "&#x1", ""),
        ("", "<", ""),
        ("", "<!", ""),
        ("", "<!--", ""),
        ("", "<!---->", ""),
        ("", "<!doctype ", ""),
        ("", "<!doctype", ""),
        ("", "<![CDATA[", ""),
        ("", "<![CDATA", ""),
        ("", "<a", ""),
        ("", "<a ", ""),
        ("", "<a> ", ""),
        ("", "</a ", ""),
        ("<a ", "b ", ""),
        ("<a ", "b", ""),
        ("<a ", "b=c ", ""),
        ("<a ", "b=\"c\" ", ">"),
        ("<a\n", "b='c' ", ">"),
        ("<a ", "b='{@value\n}' ", ">"),
        ("", "<a b=", ""),
        ("", "<a b=\"", ""),
        ("", "<a b='", "\""),
        ("", "<a b='<a b=\"", ""),
        ("", "<a b=\"{@return ", ""),
        ("", "<a b={@return ", ""),
        ("", "<a b={@return <a c=\"{@link A ", ""),
        ("", "<a b=\"{@code ", ""),
        ("", "<a b=\"{@foo ", "}"),
        ("", "<a b=\"{@index a ", "}"),
        ("", "<a b=\"{@return <!-- ", ""),
        ("", "<a b=\"{@return c} ", ""),
        ("", "<a b={@return c} ", ""),
        ("", "<a b='\n@", ""),
        ("", "<a b=\"<!--{@code -->", ""),
        ("", "<a b=\"<!--{@foo -->", ""),
        ("", "<a b=\"<!--{@return -->", ""),
        ("", "{<a b=\"<!--{@return -->", ""),
        ("", "<!--{@code --><a b=\"}", ""),
        ("", "<!--{@code --><a b=\"}", "\" !"),
        ("", "{@link A <a b=\"{@code ", ""),
        ("", "{@link A <a b=\"{@index \"", ""),
        ("", "\\u000a", ""),
        ("", "\\u007b@return ", ""),
    ];

    fn steps(content: &str, version: JavaVersion) -> u64 {
        let text = format!("/**{content}*/");
        let end = Offset::from_usize(text.len()).expect("a test is small");
        let range = TextRange::new(Offset::new(0), end).expect("it starts before it ends");
        let text = Arc::new(SourceText::from_string(text).expect("a test is a text"));
        let (_, steps) = parse(&text, range, version).expect("a comment has a tree");
        steps
    }

    #[test]
    fn twice_the_content_takes_twice_the_steps() {
        for version in [
            JavaVersion::JAVA_8,
            JavaVersion::JAVA_17,
            JavaVersion::NEWEST,
        ] {
            for (before, part, after) in REPEATED {
                let of =
                    |times| steps(&(before.to_string() + &part.repeat(times) + after), version);
                let (once, twice) = (of(750), of(1_500));
                assert!(
                    twice <= once * 5 / 2,
                    "{part:?} at {version:?} takes {once} steps, and {twice} for twice as many"
                );
            }
        }
    }
}
