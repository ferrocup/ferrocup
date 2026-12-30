//! The layout of a Markdown documentation comment, whose lines start with `///`.
//!
//! The parser gives the blocks of the comment. The words of a paragraph are filled. Any other block that
//! has text is copied line by line, and moved with the quotes and the items that it is in. Each of those
//! has something at the start of the lines in it: the mark of a quote, the marker of an item, or as many
//! columns as that marker takes.

mod content;
mod lines;
mod readings;
mod summary;
mod words;

use std::ops::Range;

use ferrocup_java_doc::{DocComment, DocNode, NodeKind, PieceKind};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

pub(super) use content::{content, is_line_break};
use lines::CommentLines;
use words::Segment;

use self::summary::Summary;
use super::fill::{Lines, Starts};
use super::structure::{has_unusual_space, name, place_in_order, sorted, stops, translated};
use super::{Glue, Word, WordText, slice};
use crate::tokens::{trim_end, trim_start};

/// The columns that make a line code.
const CODE_INDENT: usize = 4;

/// How far the later lines of a block tag go in (§7.1.3).
const TAG_INDENT: usize = 2;

/// The layout of a comment whose lines start with `///`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MarkdownLayout {
    blocks: Vec<Block>,
}

/// Lines that belong together.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Block {
    /// What each empty line before it has after the `///`.
    empty: Vec<String>,
    /// What its first line starts with, and what each later one does.
    first: String,
    later: String,
    body: Body,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Body {
    /// Words that are filled. With `has_break`, two spaces end the last line, which ends it on the page
    /// too.
    Filled { words: Vec<Word>, has_break: bool },
    /// Lines that are copied, each with the columns before its text.
    Copied(Vec<(usize, Range<usize>)>),
}

impl MarkdownLayout {
    /// The lines of the comment when it starts at `column`.
    pub(super) fn lines(&self, source: &SourceText, column: u64, line_width: u64) -> Vec<String> {
        // The `///` and the space after it take four columns.
        let width = usize::try_from(line_width.saturating_sub(column + 4)).unwrap_or(usize::MAX);
        let mut lines = Lines::default();
        for block in &self.blocks {
            let empty = block.empty.iter();
            lines
                .done
                .extend(empty.map(|empty| trim_end(empty).to_owned()));
            match &block.body {
                Body::Filled { words, has_break } => {
                    let starts = Starts {
                        first: &block.first,
                        later: &block.later,
                        copied: "",
                    };
                    lines.fill(source, words, starts, width);
                    if *has_break && let Some(line) = lines.done.last_mut() {
                        line.push_str("  ");
                    }
                }
                Body::Copied(copied) => {
                    let mut start = &block.first;
                    for (columns, line) in copied {
                        let text = slice(source, line.clone());
                        let line = format!("{start}{}{text}", " ".repeat(*columns));
                        lines.done.push(trim_end(&line).to_owned());
                        start = &block.later;
                    }
                }
            }
        }
        if lines.done.is_empty() {
            return vec!["///".to_owned()];
        }
        let lines = lines.done.iter().map(|line| match line.as_str() {
            "" => "///".to_owned(),
            line => format!("/// {line}"),
        });
        lines.collect()
    }
}

/// The layout of a comment by the rules alone, or `None` for one that cannot be laid out.
pub(super) fn lay_out(
    comment: &DocComment,
    version: JavaVersion,
    sorts_tags: bool,
) -> Option<MarkdownLayout> {
    let source = comment.source();
    // White space before the marker of a line is layout. All that is after it is at the start of a line.
    let text = translated(source, comment.range())?;
    let text = text.split(['\r', '\n']).flat_map(|line| {
        let line = trim_start(line);
        ["\n", line.strip_prefix("///").unwrap_or(line)]
    });
    let text: String = text.collect();
    let lines = CommentLines::of(comment);
    if has_columns_unlike_bytes(&text)
        || has_unusual_space(&text, version)
        || comment
            .problems()
            .iter()
            .any(|problem| stops(problem.kind, slice(source, problem.range.to_usize())))
        || readings::has_unfollowed(comment, &lines)
    {
        return None;
    }
    let summary = Summary::of(comment, &lines);
    let mut builder = Builder {
        lines,
        version,
        parts: vec![Part::default()],
        containers: Vec::new(),
        tag: None,
        text_end: 0,
        summary,
    };
    let mut done = 0;
    for node in comment.nodes() {
        let range = node.range().to_usize();
        if range.start >= done {
            done = builder.node(node, &range)?;
        }
    }
    builder.end_tag();
    Some(finish(builder.parts, sorts_tags))
}

/// Whether a tab is there, which can be several columns, or a form feed or a vertical tab. Those two are text
/// to Markdown, but the JDK leaves a vertical tab out where it ends a link definition. A tab at the end of a
/// line goes, however the comment is laid out.
fn has_columns_unlike_bytes(text: &str) -> bool {
    let mut lines = text.split(['\r', '\n']);
    text.contains(['\u{B}', '\u{C}']) || lines.any(|line| trim_end(line).contains('\t'))
}

/// The description, or a block tag.
#[derive(Debug, Default)]
struct Part {
    place: Option<u8>,
    blocks: Vec<Block>,
    /// Whether an empty line is after its last block, by the rules.
    has_empty_after: bool,
}

/// Puts the parts together, with an empty line before the first tag.
fn finish(parts: Vec<Part>, sorts_tags: bool) -> MarkdownLayout {
    let mut parts = parts.into_iter();
    let description = parts.next().unwrap_or_default();
    let mut tags: Vec<Part> = parts.collect();
    if sorts_tags {
        tags = sorted(tags.into_iter().map(|tag| (tag.place, tag)).collect());
    }
    let mut has_empty_line = !description.blocks.is_empty();
    let mut blocks = description.blocks;
    for mut tag in tags {
        if let Some(first) = tag.blocks.first_mut() {
            first.empty = vec![String::new(); usize::from(has_empty_line)];
        }
        has_empty_line = tag.has_empty_after;
        blocks.append(&mut tag.blocks);
    }
    MarkdownLayout { blocks }
}

/// What has something at the start of the lines that are in it.
#[derive(Debug)]
struct Container {
    kind: ContainerKind,
    /// Where it ends in the file.
    end: usize,
    /// What its first line has, until that is written.
    first: Option<String>,
    later: String,
    /// For an item, the column in the file where its text starts, after the marks of quotes.
    column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ContainerKind {
    /// The description of a block tag.
    Tag,
    Quote,
    List,
    Item,
}

/// The words that a block tag has before its description, while they are not written.
#[derive(Debug)]
struct TagWords {
    words: Vec<Word>,
    line: usize,
    /// Where the description ends.
    end: usize,
}

/// How a block is copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Copied {
    /// Its lines start where it does.
    Lines,
    /// Its lines keep their columns after where it starts.
    Columns,
    /// The same for code that is four columns in.
    IndentedCode,
    /// The same for HTML, whose text can show all of its columns.
    Html,
}

#[derive(Debug)]
struct Builder<'t> {
    lines: CommentLines<'t>,
    version: JavaVersion,
    /// The description, and then each block tag.
    parts: Vec<Part>,
    containers: Vec<Container>,
    tag: Option<TagWords>,
    /// Where the text before what is next ends in the file.
    text_end: usize,
    summary: Summary,
}

impl<'t> Builder<'t> {
    /// Adds a node. Gives the place up to which it was read, or `None` for a comment that cannot be laid
    /// out.
    fn node(&mut self, node: DocNode<'t>, range: &Range<usize>) -> Option<usize> {
        while self
            .containers
            .pop_if(|container| container.end <= range.start)
            .is_some()
        {}
        match node.kind() {
            NodeKind::Comment | NodeKind::Description => return Some(range.start),
            NodeKind::BlockTag => return self.block_tag(node, range),
            NodeKind::BlockQuote => {
                self.before_block(range.start)?;
                self.open(ContainerKind::Quote, range.end, Some("> ".to_owned()), "> ");
                return Some(range.start);
            }
            NodeKind::List => {
                self.open(ContainerKind::List, range.end, None, "");
                return Some(range.start);
            }
            NodeKind::ListItem => {
                self.item(node, range)?;
                return Some(range.start);
            }
            NodeKind::Paragraph => self.paragraph(node, range)?,
            NodeKind::Heading => {
                let is_underlined = !node.text().starts_with('#');
                if !is_underlined && node.text().contains(['\n', '\r']) {
                    return None;
                }
                self.copied(node, range, Copied::Lines, !is_underlined)?;
            }
            NodeKind::CodeBlock if starts_with_mark(node) => {
                self.copied(node, range, Copied::Columns, true)?;
            }
            NodeKind::CodeBlock => self.copied(node, range, Copied::IndentedCode, false)?,
            NodeKind::HtmlBlock => self.copied(node, range, Copied::Html, false)?,
            NodeKind::Table => self.copied(node, range, Copied::Lines, true)?,
            NodeKind::ThematicBreak => self.copied(node, range, Copied::Lines, false)?,
            NodeKind::LinkDefinition => self.copied(node, range, Copied::Columns, false)?,
            // It is wrong, or no block.
            _ => return None,
        }
        self.text_end = range.end;
        Some(range.end)
    }

    fn is_in(&self, kind: ContainerKind) -> bool {
        let mut containers = self.containers.iter();
        containers.any(|container| container.kind == kind)
    }

    fn open(&mut self, kind: ContainerKind, end: usize, first: Option<String>, later: &str) {
        self.containers.push(Container {
            kind,
            end,
            first,
            later: later.to_owned(),
            column: 0,
        });
    }

    /// Goes into an item, whose text starts at `start`.
    fn open_item(&mut self, end: usize, first: Option<String>, later: &str, start: usize) {
        let column = self.lines.column_of(start, self.quotes());
        self.open(ContainerKind::Item, end, first, later);
        if let Some(item) = self.containers.last_mut() {
            item.column = column;
        }
    }

    /// How many quotes are around what is next.
    fn quotes(&self) -> usize {
        let kinds = self.containers.iter().map(|container| container.kind);
        kinds.filter(|kind| *kind == ContainerKind::Quote).count()
    }

    /// Reads a block tag up to its description.
    fn block_tag(&mut self, node: DocNode<'t>, range: &Range<usize>) -> Option<usize> {
        self.end_tag();
        let mut children = node.children();
        let description = children.find(|child| child.kind() == NodeKind::Description);
        let description = description.map(|child| child.range().to_usize());
        let end = description.as_ref().map_or(range.end, |range| range.start);
        let segments = words::of(
            &self.lines,
            node,
            range.start..end,
            0,
            self.version,
            &self.summary,
        )?;
        let [Segment { words, .. }] = <[Segment; 1]>::try_from(segments).ok()?;
        let last = words.last().and_then(|word| match &word.text {
            WordText::Source(lines) | WordText::Moved(lines) => lines.last(),
            WordText::Marker(_) => None,
        })?;
        self.text_end = last.end;
        self.tag = Some(TagWords {
            line: self.lines.index_of(last.end),
            words,
            end: description.map_or(range.end, |range| range.end),
        });
        self.parts.push(Part {
            place: place_in_order(&format!("@{}", name(node))),
            ..Part::default()
        });
        self.open(ContainerKind::Tag, range.end, None, &" ".repeat(TAG_INDENT));
        Some(end)
    }

    /// Writes the words of a block tag that no paragraph goes on with.
    fn end_tag(&mut self) {
        if let Some(tag) = self.tag.take() {
            let later = " ".repeat(TAG_INDENT);
            self.push(
                Vec::new(),
                String::new(),
                later,
                filled(tag.words, false),
                false,
            );
        }
    }

    /// Ends the words of a block tag before a block that is no paragraph. `None` when the block is on
    /// their line, where what is in it would have to be in other columns.
    fn before_block(&mut self, start: usize) -> Option<()> {
        let line = self.lines.index_of(start);
        if self.tag.as_ref().is_some_and(|tag| tag.line == line) {
            return None;
        }
        self.end_tag();
        Some(())
    }

    fn item(&mut self, node: DocNode<'t>, range: &Range<usize>) -> Option<()> {
        let marker = node.pieces().next()?;
        let marker = (marker.kind() == PieceKind::Mark).then(|| marker.range().to_usize())?;
        let content = node.children().next()?;
        let start = content.range().to_usize().start;
        let line = self.lines.index_of(range.start);
        // One that starts with nothing, with code or with another item is read in more than one way.
        let is_code = content.kind() == NodeKind::CodeBlock && !starts_with_mark(content);
        if is_code || content.kind() == NodeKind::List || self.lines.index_of(start) != line {
            return None;
        }
        let width = marker.len() + 1;
        if let Some(tag) = self.tag.as_mut().filter(|tag| tag.line == line) {
            // The columns of the tag's later lines are what has them in the item, so nothing but the one
            // item can be there.
            if content.kind() != NodeKind::Paragraph || range.end != tag.end {
                return None;
            }
            tag.words.push(word(marker, Glue::Bound));
            for container in &mut self.containers {
                container.later.clear();
            }
            let later = " ".repeat(width.max(TAG_INDENT));
            self.open_item(range.end, None, &later, start);
            return Some(());
        }
        self.end_tag();
        let first = format!("{} ", slice(self.lines.source(), marker));
        self.open_item(range.end, Some(first), &" ".repeat(width), start);
        Some(())
    }

    /// What an empty line before the next block has, what the block starts with, and what its later lines
    /// do.
    fn starts(&mut self) -> (String, String, String) {
        let (mut empty, mut first, mut later) = (String::new(), String::new(), String::new());
        let mut is_new = false;
        for container in &mut self.containers {
            let mark = container.first.take();
            is_new |= mark.is_some();
            if !is_new {
                empty.push_str(&container.later);
            }
            first.push_str(mark.as_ref().unwrap_or(&container.later));
            later.push_str(&container.later);
        }
        (empty, first, later)
    }

    fn push(
        &mut self,
        empty: Vec<String>,
        first: String,
        later: String,
        body: Body,
        has_empty_after: bool,
    ) {
        if let Some(part) = self.parts.last_mut() {
            part.has_empty_after = has_empty_after;
            part.blocks.push(Block {
                empty,
                first,
                later,
                body,
            });
        }
    }

    /// The empty lines before a block that starts at `start`: one where the file has some, or where the rules
    /// ask for one.
    ///
    /// In a list they ask for none, because one there puts space between the items on the page. In what can be
    /// the summary, and right around it, the file has all that there are.
    fn empty_lines(&self, start: usize, is_apart: bool, empty: String) -> Vec<String> {
        let line = self.lines.index_of(start);
        let part = self.parts.last().filter(|part| !part.blocks.is_empty());
        let after = part.map(|_| self.lines.index_of(self.text_end));
        let count = match part {
            None if self.parts.len() > 1 => 0,
            // Between two blocks of a quote, those lines have its mark.
            Some(_) if self.text_end <= self.summary.end && !empty.is_empty() => {
                line.saturating_sub(after.unwrap_or_default() + 1)
            }
            _ if self.text_end <= self.summary.end => self.lines.empty_between(after, line),
            _ => {
                let is_asked = is_apart || part.is_some_and(|part| part.has_empty_after);
                let is_there = after.is_some_and(|after| line > after + 1);
                usize::from(is_there || is_asked && !self.is_in(ContainerKind::List))
            }
        };
        vec![empty; count]
    }

    fn paragraph(&mut self, node: DocNode<'t>, range: &Range<usize>) -> Option<()> {
        let quotes = self.quotes();
        let (empty, mut first, later) = self.starts();
        let mut empty = self.empty_lines(range.start, false, empty);
        let segments = words::of(
            &self.lines,
            node,
            range.clone(),
            quotes,
            self.version,
            &self.summary,
        )?;
        let tag = self.tag.take();
        let mut before = Vec::new();
        if let Some(tag) = tag {
            // The words of the tag go on with those of the paragraph.
            (empty, first) = (Vec::new(), String::new());
            before = tag.words;
        }
        for mut segment in segments {
            // The marker of an item stays with the first word of it.
            if before.last().is_some_and(|word| word.glue == Glue::Bound)
                && let Some(first) = segment.words.first_mut()
            {
                first.glue = Glue::Bound;
            }
            let mut words = std::mem::take(&mut before);
            words.append(&mut segment.words);
            let body = filled(words, segment.has_break);
            let start = std::mem::replace(&mut first, later.clone());
            self.push(
                std::mem::take(&mut empty),
                start,
                later.clone(),
                body,
                false,
            );
        }
        Some(())
    }

    /// Adds a block whose lines are copied. With `is_apart`, an empty line is before it and after it.
    fn copied(
        &mut self,
        node: DocNode<'t>,
        range: &Range<usize>,
        kind: Copied,
        is_apart: bool,
    ) -> Option<()> {
        self.before_block(range.start)?;
        let has_tag_of_lines = node.descendants().any(|node| {
            matches!(node.kind(), NodeKind::InlineTag | NodeKind::Erroneous)
                && node.text().contains(['\n', '\r'])
        });
        if has_tag_of_lines {
            return None;
        }
        let quotes = self.quotes();
        let column = self.lines.column_of(range.start, quotes);
        // In no quote and no item, what shows its columns keeps them, also in a tag.
        let around = self.containers.last().map(|container| container.kind);
        let keeps_columns = matches!(around, None | Some(ContainerKind::Tag))
            && matches!(kind, Copied::IndentedCode | Copied::Html);
        let added = match kind {
            Copied::IndentedCode => CODE_INDENT,
            Copied::Html if keeps_columns => column,
            // How much further in than what it is in it starts shows too.
            Copied::Html => {
                let around = self.containers.last().map_or(0, |around| around.column);
                column.saturating_sub(around)
            }
            _ => 0,
        };
        let mut lines = Vec::new();
        let texts = self.lines.texts(range, quotes);
        for (index, (columns, line)) in texts.into_iter().enumerate() {
            let columns = match kind {
                _ if line.is_empty() => 0,
                Copied::Lines => 0,
                _ if index == 0 => added + columns,
                Copied::Html => added + columns.checked_sub(column)?,
                Copied::Columns | Copied::IndentedCode => added + columns.saturating_sub(column),
            };
            lines.push((columns, line));
        }
        let (empty, mut first, mut later) = self.starts();
        let empty = self.empty_lines(range.start, is_apart, empty);
        if keeps_columns {
            first.clear();
            later.clear();
        }
        let is_apart = is_apart && !self.is_in(ContainerKind::List);
        self.push(empty, first, later, Body::Copied(lines), is_apart);
        Some(())
    }
}

/// Whether a node starts with a mark, as code between fences does.
fn starts_with_mark(node: DocNode<'_>) -> bool {
    let first = node.pieces().next();
    first.is_some_and(|piece| piece.kind() == PieceKind::Mark)
}

fn filled(words: Vec<Word>, has_break: bool) -> Body {
    Body::Filled { words, has_break }
}

/// A word that is on one line.
fn word(range: Range<usize>, glue: Glue) -> Word {
    Word {
        text: WordText::Source(vec![range]),
        glue,
    }
}
