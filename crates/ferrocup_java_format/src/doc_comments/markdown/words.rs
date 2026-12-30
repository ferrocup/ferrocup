//! The words of a paragraph of a Markdown comment.

use std::ops::Range;

use ferrocup_java_doc::{DocNode, NodeKind, PieceKind};
use ferrocup_java_version::JavaVersion;

use super::super::structure::{InlineKind, name};
use super::super::tag_starts::TagStart;
use super::super::{Glue, Word, WordText, slice};
use super::lines::CommentLines;
use super::readings::is_alone_on_line;
use super::summary::{Summary, starts_with_mark};
use crate::tokens::ends_in_text;

/// Words up to the end of a paragraph, or up to a place in it where the line has to end.
#[derive(Debug, Default)]
pub(super) struct Segment {
    pub(super) words: Vec<Word>,
    /// Whether two spaces are there, which end the line on the page.
    pub(super) has_break: bool,
}

/// What is copied as a part of a word.
#[derive(Debug)]
struct CopiedPart {
    range: Range<usize>,
    /// Whether its later lines keep the white space that they start with, as those of an inline tag do.
    /// The marks of a quote are text there.
    is_exact: bool,
    is_html: bool,
    after: After,
}

/// What may be on the line on which something that is copied ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum After {
    Words,
    /// Nothing, because the page can have a block there. The JDK reads no Markdown on that line, so what is on
    /// the next one stays there.
    LineEnd,
    /// The same for a snippet, which also goes on starting a line.
    SnippetEnd,
}

/// What the nodes of a part of a paragraph say about the words in it. Each list is in the order of the file.
#[derive(Debug, Default)]
struct Marks {
    copied: Vec<CopiedPart>,
    /// The ends of the lines that end on the page.
    breaks: Vec<Range<usize>>,
    /// Where the words start that stay on the line of the word before them.
    bound: Vec<usize>,
}

/// The word that is read.
#[derive(Debug, Default)]
struct Open {
    lines: Vec<Range<usize>>,
    /// For one of several lines, whether those keep the white space that they start with.
    is_exact: Option<bool>,
    /// Whether nothing but HTML tags is in it.
    is_html: bool,
    /// Whether its last part is a `<br>`.
    is_line_end: bool,
}

/// The words in a part of a node, in some quotes, or `None` when they cannot be laid out.
///
/// In what can be the summary, no line comes to start with a mark, and one that does goes on starting there. In a
/// quote each line starts with one.
pub(super) fn of(
    lines: &CommentLines<'_>,
    node: DocNode<'_>,
    range: Range<usize>,
    quotes: usize,
    version: JavaVersion,
    summary: &Summary,
) -> Option<Vec<Segment>> {
    let Marks {
        copied,
        breaks,
        bound,
    } = marks(lines, node, &range, quotes, version, summary)?;
    let mut copied = copied.into_iter().peekable();
    let has_break = !breaks.is_empty();
    let mut breaks = breaks.into_iter().peekable();
    let mut reader = Reader {
        lines,
        quotes,
        segments: vec![Segment::default()],
        word: Open::default(),
        next_line: NextLine::WhenFull,
        summary,
        is_html_alone: false,
        after_break: Vec::new(),
        bound,
    };
    // The end of what is read, and whether nothing but the marks of quotes is before this on its line.
    let mut done = range.start;
    let mut starts_line = false;
    let mut pieces = node.pieces().peekable();
    while let Some(piece) = pieces.next() {
        let at = piece.range().to_usize();
        if at.start < done || piece.kind().is_frame() {
            continue;
        }
        if at.start >= range.end {
            break;
        }
        if let Some(part) = copied.next_if(|part| part.range.start <= at.start) {
            done = part.range.end;
            if part.after == After::SnippetEnd {
                reader.end_word();
                if starts_line {
                    reader.next_line = NextLine::Always;
                }
            }
            if starts_line && quotes > 0 && at.start < summary.end {
                reader.end_word();
                reader.next_line = NextLine::Always;
            }
            starts_line = false;
            reader.copied(&part)?;
            if part.after != After::Words {
                while pieces
                    .next_if(|next| {
                        let is_in = next.range().to_usize().start < done;
                        is_in || next.kind() == PieceKind::Whitespace
                    })
                    .is_some()
                {}
                let next = pieces
                    .peek()
                    .filter(|next| next.range().to_usize().start < range.end);
                if next.is_some_and(|next| next.kind() != PieceKind::LineBreak) {
                    return None;
                }
                reader.end_word();
                reader.next_line = NextLine::Always;
            }
            continue;
        }
        if let Some(end) = breaks.next_if(|end| end.start <= at.start) {
            done = end.end;
            starts_line = true;
            reader.hard_break(&end)?;
            continue;
        }
        match piece.kind() {
            PieceKind::LineBreak => {
                reader.end_word();
                starts_line = true;
            }
            PieceKind::Whitespace => reader.end_word(),
            PieceKind::Mark
                if starts_line && quotes > 0 && without_quotes(piece.text()).is_empty() => {}
            _ => {
                let is_kept = quotes > 0 || starts_with_mark(piece.text());
                if starts_line && is_kept && at.start < summary.end {
                    reader.end_word();
                    reader.next_line = NextLine::Always;
                }
                starts_line = false;
                reader.text(at);
            }
        }
    }
    reader.end_word();
    // After a line that ends on the page, the JDK ends the next ones there as well that end in a mark.
    reader.after_break.pop();
    if has_break && reader.after_break.iter().any(|ends_in_mark| *ends_in_mark) {
        return None;
    }
    reader.segments.retain(|segment| !segment.words.is_empty());
    Some(reader.segments)
}

/// A mark at the start of a line without the marks of quotes that it starts with.
pub(super) fn without_quotes(mark: &str) -> &str {
    mark.trim_start_matches('>')
}

/// The marks of a part of a node, or `None` when something is there that no paragraph can be laid out with.
fn marks(
    lines: &CommentLines<'_>,
    node: DocNode<'_>,
    range: &Range<usize>,
    quotes: usize,
    version: JavaVersion,
    summary: &Summary,
) -> Option<Marks> {
    let Marks {
        mut copied,
        mut breaks,
        mut bound,
    } = Marks::default();
    let mut done = range.start;
    for node in node.descendants().skip(1) {
        let at = node.range().to_usize();
        if at.start < done {
            continue;
        }
        if at.start >= range.end {
            break;
        }
        let is_exact = match node.kind() {
            NodeKind::HardBreak => {
                done = at.end;
                breaks.push(at);
                continue;
            }
            // The page has its lines and its spaces, which the words after it are a part of.
            NodeKind::HtmlInline if is_preformatted(node.text()) => return None,
            NodeKind::CodeSpan | NodeKind::HtmlInline | NodeKind::Autolink => false,
            // The JDK takes one that is on two lines for no reference, and ends a quote in the label.
            NodeKind::Reference if is_in_link(node) => false,
            NodeKind::Link if quotes > 0 && node.children().any(is_reference) => false,
            NodeKind::InlineTag if is_alone_on_line(node) => true,
            NodeKind::InlineTag if !has_words(node, quotes, version) => true,
            NodeKind::InlineTag => match lines.tag_starts.get(node) {
                Some(TagStart::Copied) => true,
                Some(TagStart::Bound { text }) => {
                    bound.push(*text);
                    continue;
                }
                _ => continue,
            },
            NodeKind::Erroneous if node.text().starts_with("{@") => true,
            NodeKind::Link | NodeKind::Image => {
                // The address and the title. What is before them is read as the words around it.
                let mut marks = node
                    .pieces()
                    .filter(|piece| piece.kind() == PieceKind::Mark);
                let address = marks.find(|mark| mark.text() == "](");
                copied.extend(address.map(|address| CopiedPart {
                    range: address.range().to_usize().start..at.end,
                    is_exact: false,
                    is_html: false,
                    after: After::Words,
                }));
                continue;
            }
            NodeKind::Reference
            | NodeKind::Emphasis
            | NodeKind::Strong
            | NodeKind::BackslashEscape
            | NodeKind::Entity
            | NodeKind::Description
            | NodeKind::Paragraph => continue,
            _ => return None,
        };
        // A copy of the lines of a node has no white space at their ends, where two spaces can end
        // a line on the page. The check of the result takes a `\\` that ends one in the same way.
        if node
            .descendants()
            .any(|node| node.kind() == NodeKind::HardBreak)
        {
            return None;
        }
        done = at.end;
        let mut at = at;
        if let Some(TagStart::Joined { space }) = lines.tag_starts.get(node) {
            // The mark of a quote would be text in the tag, and the summary keeps a line with a mark.
            let text = slice(lines.source(), space.end..at.end);
            let stays = quotes > 0 || at.start < summary.end && starts_with_mark(text);
            if !stays {
                copied.push(CopiedPart {
                    range: at.start..space.start,
                    is_exact: true,
                    is_html: false,
                    after: After::Words,
                });
                bound.push(space.end);
                at.start = space.end;
            }
        }
        copied.push(CopiedPart {
            range: at,
            is_exact,
            is_html: node.kind() == NodeKind::HtmlInline,
            after: match node.kind() {
                NodeKind::InlineTag if name(node) == "snippet" => After::SnippetEnd,
                _ if is_alone_on_line(node) => After::LineEnd,
                _ => After::Words,
            },
        });
    }
    copied.sort_by_key(|part| part.range.start);
    Some(Marks {
        copied,
        breaks,
        bound,
    })
}

/// The names of the HTML tags whose text shows its white space.
pub(super) const PREFORMATTED: [&str; 4] = ["pre", "textarea", "xmp", "listing"];

/// Whether an HTML tag starts text whose white space shows.
fn is_preformatted(tag: &str) -> bool {
    let name = tag.trim_start_matches('<').to_ascii_lowercase();
    let name = name.split(|character: char| !character.is_ascii_alphanumeric());
    name.into_iter()
        .next()
        .is_some_and(|name| PREFORMATTED.contains(&name))
}

fn is_reference(node: DocNode<'_>) -> bool {
    node.kind() == NodeKind::Reference
}

fn is_in_link(node: DocNode<'_>) -> bool {
    node.parent()
        .is_some_and(|node| matches!(node.kind(), NodeKind::Link | NodeKind::Image))
}

/// Whether the text of an inline tag is laid out as the words around it. One with more in it than one
/// paragraph is copied, and so is one in a quote, because a mark of the quote would be text in it.
fn has_words(tag: DocNode<'_>, quotes: usize, version: JavaVersion) -> bool {
    let is_other = |node: DocNode<'_>| {
        matches!(
            node.kind(),
            NodeKind::Heading
                | NodeKind::BlockQuote
                | NodeKind::List
                | NodeKind::CodeBlock
                | NodeKind::HtmlBlock
                | NodeKind::ThematicBreak
                | NodeKind::Table
                | NodeKind::LinkDefinition
                | NodeKind::HardBreak
        )
    };
    let paragraphs = tag
        .descendants()
        .filter(|node| node.kind() == NodeKind::Paragraph);
    InlineKind::of(tag, version) == InlineKind::Words
        && paragraphs.count() < 2
        && !tag.descendants().any(is_other)
        && quotes == 0
}

/// Whether the next word starts a line.
#[derive(Clone, Copy, Debug, PartialEq)]
enum NextLine {
    /// Where it does not fit on the last one.
    WhenFull,
    /// After a `<br>`, but not a word that could start a block.
    UnlessBound,
    Always,
}

#[derive(Debug)]
struct Reader<'t, 'l> {
    lines: &'l CommentLines<'t>,
    summary: &'l Summary,
    quotes: usize,
    segments: Vec<Segment>,
    word: Open,
    next_line: NextLine,
    /// Whether the last word is the first one and nothing but HTML. Alone on its line, it would be a block.
    is_html_alone: bool,
    /// For each word after the first end of a line that is marked, whether it ends in a mark.
    after_break: Vec<bool>,
    /// Where the words start that stay on the line of the word before them.
    bound: Vec<usize>,
}

impl Reader<'_, '_> {
    /// Goes on with the word at a range, which is on one line.
    fn text(&mut self, range: Range<usize>) {
        self.word.is_html = false;
        self.word.is_line_end = false;
        match self.word.lines.last_mut() {
            Some(line) => line.end = range.end,
            None => self.word.lines.push(range),
        }
    }

    fn copied(&mut self, part: &CopiedPart) -> Option<()> {
        let is_html = part.is_html && (self.word.lines.is_empty() || self.word.is_html);
        let parts: Vec<_> = if part.is_exact {
            self.lines.parts(&part.range)
        } else {
            let texts = self.lines.texts(&part.range, self.quotes).into_iter();
            texts.map(|(_, line)| line).collect()
        };
        if parts.len() > 1 {
            // The later lines of one word are all moved, or none is.
            if self
                .word
                .is_exact
                .is_some_and(|is_exact| is_exact != part.is_exact)
            {
                return None;
            }
            self.word.is_exact = Some(part.is_exact);
        }
        let mut parts = parts.into_iter();
        self.text(parts.next()?);
        self.word.lines.extend(parts);
        self.word.is_html = is_html;
        let tag = slice(self.lines.source(), part.range.clone()).to_ascii_lowercase();
        let after_name = tag.strip_prefix("<br").filter(|_| part.is_html);
        self.word.is_line_end = after_name.is_some_and(|after| {
            !after.starts_with(|next: char| next.is_ascii_alphanumeric() || next == '-')
        });
        // What is right after it is on the next line, but for the first word, which a line that is only
        // HTML would make a block.
        if self.word.is_line_end && !(self.word.is_html && self.is_first()) {
            self.end_word();
        }
        Some(())
    }

    fn hard_break(&mut self, end: &Range<usize>) -> Option<()> {
        let is_marked = slice(self.lines.source(), end.clone()).starts_with('\\');
        if is_marked {
            self.text(end.start..end.start + 1);
        }
        self.end_word();
        let segment = self.segments.last_mut()?;
        segment.has_break = !is_marked;
        if segment.words.is_empty() {
            return None;
        }
        self.segments.push(Segment::default());
        // The first segment that comes after one has the list of the words started.
        self.after_break.push(false);
        self.next_line = NextLine::WhenFull;
        Some(())
    }

    /// Whether no word is before the one that is read.
    fn is_first(&self) -> bool {
        let mut segments = self.segments.iter();
        segments.all(|segment| segment.words.is_empty())
    }

    fn end_word(&mut self) {
        let open = std::mem::take(&mut self.word);
        let source = self.lines.source();
        let (Some(first), Some(last)) = (open.lines.first(), open.lines.last()) else {
            return;
        };
        let is_in_summary = first.start < self.summary.end;
        let stays = self.bound.binary_search(&first.start).is_ok();
        let (first, last) = (slice(source, first.clone()), slice(source, last.clone()));
        // A reference without the brackets on its line can stop the JDK with an error.
        let is_in_brackets = first.starts_with(']') || self.word_before().ends_with('[');
        let is_bound = stays
            || starts_block(first)
            || is_in_brackets
            || is_in_summary && (starts_with_mark(first) || self.quotes > 0);
        let is_first = self.is_first();
        if !self.after_break.is_empty() {
            self.after_break.push(!ends_in_text(last));
        }
        let starts_line = match self.next_line {
            NextLine::WhenFull => false,
            NextLine::UnlessBound => !is_bound,
            NextLine::Always => true,
        };
        if starts_line {
            self.segments.push(Segment::default());
        }
        let is_after_html = std::mem::replace(&mut self.is_html_alone, is_first && open.is_html);
        self.next_line = if open.is_line_end && !self.is_html_alone {
            NextLine::UnlessBound
        } else {
            NextLine::WhenFull
        };
        // A line that ends in a `\` ends on the page as well.
        let is_after_backslash = self.word_before().ends_with('\\');
        let glue = if is_bound || is_after_html || is_after_backslash {
            Glue::Bound
        } else {
            Glue::Space
        };
        let text = if open.is_exact == Some(false) {
            WordText::Moved(open.lines)
        } else {
            WordText::Source(open.lines)
        };
        if let Some(segment) = self.segments.last_mut() {
            segment.words.push(Word { text, glue });
        }
    }

    /// The last line of the word before the next one in its segment.
    fn word_before(&self) -> &str {
        let word = self
            .segments
            .last()
            .and_then(|segment| segment.words.last());
        match word.map(|word| &word.text) {
            Some(WordText::Source(lines) | WordText::Moved(lines)) => lines
                .last()
                .map_or("", |line| slice(self.lines.source(), line.clone())),
            _ => "",
        }
    }
}

/// Whether a line that starts with a word could be read as the start of something else than text: a
/// heading, a quote, an item, a fence, a line across the page, the line under a heading or under the first
/// row of a table, a block tag, or a block of HTML.
///
/// It is so for some words that would be text there too, which then only stay on the line before.
fn starts_block(word: &str) -> bool {
    let consists_of = |marks: &str| word.chars().all(|character| marks.contains(character));
    let after_digits = word.trim_start_matches(|character: char| character.is_ascii_digit());
    let is_number = after_digits.len() < word.len() && matches!(after_digits, "." | ")");
    word.starts_with(['>', '@'])
        || word.starts_with("```")
        || word.starts_with("~~~")
        || consists_of("#")
        || consists_of("-=+*_|:")
        || is_number
        || starts_html(word)
}

/// Whether a word starts with a tag, a comment or a declaration of HTML, but for a tag that no block can
/// start with.
pub(super) fn starts_html(word: &str) -> bool {
    const IN_LINES: [&str; 22] = [
        "a", "abbr", "b", "bdi", "bdo", "br", "cite", "code", "em", "i", "img", "kbd", "mark", "q",
        "s", "samp", "small", "span", "strong", "sub", "sup", "u",
    ];
    let Some(tag) = word.strip_prefix('<') else {
        return false;
    };
    let tag = tag.strip_prefix('/').unwrap_or(tag);
    let end = tag.find(|character: char| !character.is_ascii_alphanumeric() && character != '-');
    let (name, rest) = tag
        .split_at_checked(end.unwrap_or(tag.len()))
        .unwrap_or((tag, ""));
    // An address is no tag.
    let is_address = !name.is_empty() && rest.starts_with([':', '@', '.', '+']);
    !is_address && !IN_LINES.contains(&name.to_ascii_lowercase().as_str())
}
