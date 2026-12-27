//! The parser of Markdown documentation comments.
//!
//! The JDK does not read Markdown's structure to find a tag. It looks at how each line starts, to know
//! which lines are code, and pairs backticks. The rules here are what it was seen to do, and
//! `tools/doc-comments/comments` has a comment for each.

use std::collections::BTreeMap;
use std::mem;
use std::ops::Range;
use std::sync::Arc;

use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, TextRange};

use crate::content::{Content, is_blank};
use crate::readings::Readings;
use crate::traditional::{Parser, Within, build};
use crate::{DocComment, DocError};

/// Parses a Markdown documentation comment, whose `///` comments are at `lines` in `text`, as the JDK of
/// `version` reads it, or as that of Java 24 when `version` is older.
///
/// Any comment has a tree. What is wrong there is in the list of [problems](DocComment::problems).
///
/// # Errors
///
/// Gives the range from the first line to the last one back when they are not the lines of one comment,
/// in order.
pub fn parse_markdown(
    text: &Arc<SourceText>,
    lines: &[TextRange],
    version: JavaVersion,
) -> Result<DocComment, DocError> {
    let (tree, _) = parse(text, lines, version)?;
    Ok(tree)
}

/// The tree, and how many steps the parser took.
fn parse(
    text: &Arc<SourceText>,
    lines: &[TextRange],
    version: JavaVersion,
) -> Result<(DocComment, u64), DocError> {
    let start = lines.first().copied().unwrap_or_default();
    let end = lines.last().copied().unwrap_or_default();
    let comment = TextRange::new(start.start(), end.end()).unwrap_or(start);
    let content = Content::markdown(text, lines).ok_or(DocError::NotAComment(comment))?;
    let mut parser = Parser::new(&content.items, Readings::new(version.max(OLDEST)));
    parser.lines = Some(Lines::default());
    build(text, comment, &content, parser)
}

/// JDK 23 loses text, such as all of an indented code block that ends the comment. So a comment is read
/// as from the next version on.
const OLDEST: JavaVersion = JavaVersion::JAVA_24;

/// The columns of white space that make a line code, and those of a tab.
const INDENTED: usize = 4;

/// What the parser knows of the lines before the one it is in.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lines {
    /// Whether a line that is indented would go on with a paragraph.
    is_in_a_paragraph: bool,
    /// Whether the paragraph is one of a quote.
    is_quote: bool,
    /// Whether a run of backticks that starts no code span ended the paragraph for what comes next.
    is_cut: bool,
    /// The column at which the content starts of each item of a list that is open.
    columns: Vec<usize>,
    /// Where there are only markers and white space, on a line that is no break because of what comes
    /// after them.
    no_break: Range<usize>,
    /// The last lines that were searched for the end of a code span, for each way to read them.
    searched: [Option<Searched>; 3],
    /// How the last search ended for a run on this line, when no paragraph is open and the next line is
    /// code.
    ended: Option<Ended>,
}

/// How the lines are read that are searched for the end of a code span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reading {
    /// As those of a paragraph.
    Paragraph,
    /// As those of a paragraph of a quote, which other lines of the quote go on with.
    Quote,
    /// As lines after which no paragraph is open. Those up to the first that is not indented as far as
    /// this column are code.
    Code(usize),
}

impl Reading {
    /// The place of the lines that were read like this in [`Lines::searched`].
    fn slot(self) -> usize {
        match self {
            Self::Paragraph => 0,
            Self::Quote => 1,
            Self::Code(_) => 2,
        }
    }
}

/// How a search ended that found no end for a code span, when no paragraph is open and the next line is
/// code.
///
/// The JDK starts the next search with this, though it looks from the same place. After a run of three
/// there are three searches: for three backticks, for two and for one. So how it reads the code depends
/// on how many searches there were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ended {
    /// At a line that ends a paragraph and starts none, or at the fence that a span ends at. The next
    /// one ends before a line that is code.
    Closed,
    /// In code, or at the start of it. The next one goes on past that.
    Code,
    /// In a paragraph. The next one starts in that.
    Text,
    /// At an item to the left of the code. So do all that come after it.
    Item,
    /// At a quote. The next one goes on in that.
    Quote,
    /// At a fence. The next one takes all lines for those of the block.
    Fence,
    /// In a fenced code block.
    InFence,
}

/// Lines that a code span can run over.
#[derive(Clone, Debug)]
struct Searched {
    /// Where the search started, and where the text ends that it covers.
    start: usize,
    end: usize,
    /// Where the runs of backticks in them start, by their length.
    runs: BTreeMap<usize, Vec<usize>>,
    /// The runs that are a fence, each with the line that it is on. That ends the search for a run of
    /// any other length.
    fences: Vec<(usize, Stop)>,
    /// The lines of text after the first line, each with where the line before it ends. One ends the
    /// search when it starts no paragraph and none is open.
    texts: Vec<(usize, Stop)>,
    /// The line that ends them, if one does.
    stop: Option<Stop>,
    /// Where the lines of code end that are after the first line, if another line follows them.
    code_end: Option<usize>,
}

impl Searched {
    /// The first fence from a place on, with the line that it is on.
    fn fence_after(&self, from: usize) -> Option<(usize, Stop)> {
        let next = self.fences.partition_point(|(at, _)| *at < from);
        self.fences.get(next).copied()
    }

    /// The first line of text after a place, with where the line before it ends.
    fn text_after(&self, from: usize) -> Option<(usize, Stop)> {
        let next = self.texts.partition_point(|(end, _)| *end < from);
        self.texts.get(next).copied()
    }

    /// The first run of so many backticks from a place on.
    fn run_after(&self, length: usize, from: usize) -> Option<usize> {
        let places = self.runs.get(&length)?;
        let next = places.partition_point(|at| *at < from);
        places.get(next).copied()
    }

    /// How a search from a place on ends that finds nothing, before code that starts at `column`.
    fn ended(&self, from: usize, column: usize) -> Ended {
        match self.fence_after(from).map(|(_, stop)| stop).or(self.stop) {
            Some(stop) => match stop.kind {
                LineKind::Fence(_) => Ended::Fence,
                LineKind::Quote => Ended::Quote,
                LineKind::Item(..) if stop.column < column => Ended::Item,
                LineKind::Item(..) | LineKind::Text => Ended::Text,
                _ => Ended::Closed,
            },
            None if self.code_end.is_none() => Ended::Code,
            None => Ended::Text,
        }
    }

    /// How the JDK goes on when it was in code, whose lines start at `column` or after it, and finds a
    /// run at the end of the line before the code: as if the first line of that was read too.
    fn ended_after_code(&self, from: usize, line_end: usize, column: usize) -> Ended {
        match self.text_after(line_end + 1) {
            Some((_, stop)) if stop.column >= column => Ended::Code,
            _ => match self.ended(from, column) {
                Ended::Fence => Ended::InFence,
                ended => ended,
            },
        }
    }
}

/// A line that ends a search.
#[derive(Clone, Copy, Debug)]
struct Stop {
    kind: LineKind,
    column: usize,
    /// Where the last line before it ended, if one did.
    before: Option<usize>,
}

/// How a line starts, after its indentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineKind {
    /// Nothing but white space is on it.
    Blank,
    /// Three or more backticks or tildes, which start a code block. It has their number.
    Fence(usize),
    /// One to six `#`.
    Heading,
    /// `=` or `-` alone, which make a heading of the line before.
    Underline,
    /// Three or more `*`, `-` or `_`.
    Break,
    /// The marker of an item of a list. It has the number of its characters, with the white space after
    /// it, and the columns that these take.
    Item(usize, usize),
    /// A `>` with text after it.
    Quote,
    /// A `>` with nothing after it but more of them.
    EmptyQuote,
    /// Anything else.
    Text,
}

impl Parser<'_> {
    /// Reads the text and the tags of a Markdown comment, as `content` does for a traditional one.
    pub(crate) fn markdown(&mut self, within: Within, line_start: bool, depth: usize) -> bool {
        let mut braces = 0_usize;
        // Whether a line starts here, as the content does also after the name of a tag, and whether an
        // `@` here would start a tag.
        let mut is_new_line = true;
        let mut line_start = line_start;
        if within == Within::Block {
            self.paragraph_of(LineKind::Blank);
        }
        while let Some(character) = self.peek() {
            self.steps += 1;
            if mem::take(&mut is_new_line) {
                let at = self.at;
                let is_after_a_name = !self.starts_line(self.at);
                let takes_tags = line_start && within == Within::Block && !is_after_a_name;
                match self.line(takes_tags, is_after_a_name) {
                    // Only the marker of an item can be between the start of a line and a tag.
                    Some(starts_a_tag) => {
                        line_start &= starts_a_tag && (!is_after_a_name || self.at == at);
                    }
                    None => return true,
                }
                continue;
            }
            let was_line_start = line_start;
            line_start &= is_blank(character);
            match character {
                '\n' => {
                    is_new_line = true;
                    line_start = true;
                    self.take_text(1);
                }
                '}' if matches!(within, Within::Label { .. }) => {
                    if braces == 0 {
                        return true;
                    }
                    braces -= 1;
                    self.take_text(1);
                }
                // It hides two UTF-16 code units, so one character that has a surrogate pair.
                '\\' => {
                    let is_pair = self.value(self.at + 1).is_some_and(|c| c.len_utf16() == 2);
                    let length = if is_pair { 2 } else { 3 };
                    let hidden = self.items.len().min(self.at + length) - self.at;
                    self.take_text(hidden);
                }
                '`' => self.backticks(),
                '@' if self.is_escape(was_line_start) => self.escape(2),
                '@' if was_line_start && within == Within::Block => return true,
                '{' if self.value(self.at + 1) == Some('@') => {
                    braces += self.open_brace(within, depth, &mut line_start);
                }
                '{' => {
                    braces += 1;
                    self.take_text(1);
                }
                _ => self.take_text(1),
            }
        }
        within == Within::Block
    }

    /// Reads the start of a line, and all of it when it is code. Says whether an `@` here would start a
    /// tag, or nothing when a block tag is here in an item, whose marker is not taken.
    fn line(&mut self, takes_tags: bool, is_after_a_name: bool) -> Option<bool> {
        let blanks = self.count(self.at, is_blank);
        let column = self.columns(self.at, blanks);
        let mut kind = self.line_kind(self.at + blanks, column);
        if kind == LineKind::Blank {
            self.take_text(blanks);
            self.line_of(kind, column);
            return Some(true);
        }
        let lines = self.lines.as_ref();
        let columns = lines.map_or(&[][..], |lines| &lines.columns);
        // They are in order.
        let open = columns.partition_point(|&base| base <= column);
        let base = open.checked_sub(1).and_then(|last| columns.get(last));
        let goes_on = lines.is_some_and(|lines| lines.is_in_a_paragraph);
        let is_tag = lines.is_some_and(|lines| lines.is_cut)
            && takes_tags
            && self.value(self.at + blanks) == Some('@');
        if !goes_on && !is_tag && column >= base.map_or(0, |base| *base) + INDENTED {
            self.close_items(column);
            let line = self.count(self.at, |c| c != '\n');
            self.take_text(line);
            return Some(false);
        }
        self.take_text(blanks);
        if is_after_a_name && kind == LineKind::Text {
            self.paragraph_of(kind);
        } else {
            self.line_of(kind, column);
        }
        if takes_tags && self.is_tag_in_an_item(column) {
            return None;
        }
        if let LineKind::Item(length, columns) = kind {
            let is_text = self.has_wide_tab(self.at, length, column);
            self.take_text(length);
            // The JDK looks for one more item at most, and counts its columns from its marker.
            kind = match self.line_kind(self.at, 0) {
                _ if is_text => LineKind::Text,
                kind => kind,
            };
            self.paragraph_of(kind);
            self.open_item(kind, column);
            if let LineKind::Item(length, inner) = kind {
                let blanks = inner - self.count(self.at, |c| !is_blank(c));
                let is_empty = matches!(self.value(self.at + length), None | Some('\n'));
                // It takes the first character of that one for text when both markers take as many
                // columns.
                let takes_one = inner == columns && !is_empty;
                self.take_text(if takes_one { length + 1 } else { length });
                // An item with nothing in it has no paragraph. The JDK sees that only when the white
                // space after its marker is at least as long as the marker before.
                let is_blank = is_empty && blanks >= columns;
                self.paragraph_of(if is_blank {
                    LineKind::Blank
                } else {
                    LineKind::Text
                });
                return Some(inner != columns);
            }
        }
        if let (LineKind::Quote, Some(length)) = (kind, self.quoted_fence()) {
            self.paragraph_of(LineKind::Fence(length));
            return Some(self.fence('>', length));
        }
        if let LineKind::Fence(length) = kind {
            let mark = self.peek().unwrap_or('`');
            return Some(self.fence(mark, length));
        }
        Some(true)
    }

    /// Whether the markers of one or two items are here, and then a block tag.
    fn is_tag_in_an_item(&mut self, column: usize) -> bool {
        let LineKind::Item(length, columns) = self.line_kind(self.at, column) else {
            return false;
        };
        let mut at = self.at + length;
        if !self.has_wide_tab(self.at, length, column)
            && let LineKind::Item(length, inner) = self.line_kind(at, 0)
            && inner != columns
        {
            at += length;
        }
        self.value(at) == Some('@') && !matches!(self.value(at + 1), Some('@' | '*'))
    }

    /// Whether a tab that takes more than one column is in the marker of an item, which is at a column.
    /// What is after it is a tag or text to the JDK, and starts nothing of Markdown.
    fn has_wide_tab(&mut self, at: usize, length: usize, column: usize) -> bool {
        self.steps += length as u64;
        let items = self.items.get(at..at + length).unwrap_or_default();
        // Up to such a tab each character takes one column.
        (column..)
            .zip(items)
            .any(|(column, item)| item.value == '\t' && column % INDENTED + 1 < INDENTED)
    }

    /// Takes the markers of the items that a block tag is in. They are in no node.
    pub(crate) fn take_list_markers(&mut self) {
        while self.lines.is_some()
            && let LineKind::Item(length, _) = self.line_kind(self.at, 0)
        {
            self.take_mark(length);
        }
    }

    /// The number of `>` here, when a fence is right after them.
    fn quoted_fence(&mut self) -> Option<usize> {
        let marks = self.count(self.at, |c| c == '>');
        let kind = self.line_kind(self.at + marks, 0);
        (marks > 0 && matches!(kind, LineKind::Fence(_))).then_some(marks)
    }

    /// Takes a fenced code block, whose opening fence is here, with the fence that closes it. Says
    /// whether an `@` after it would start a tag.
    ///
    /// One whose fence is right after a `>` is not closed by a fence, but by a line with fewer of these.
    fn fence(&mut self, mark: char, length: usize) -> bool {
        let columns = self.lines.as_ref().and_then(|lines| lines.columns.last());
        let base = columns.copied().unwrap_or_default();
        let mut end = self.at;
        loop {
            end += self.count(end, |c| c != '\n');
            if self.value(end).is_none() {
                self.take_text(end - self.at);
                return false;
            }
            let blanks = self.count(end + 1, is_blank);
            let column = self.columns(end + 1, blanks);
            let start = end + 1 + blanks;
            let count = self.count(start, |c| c == mark);
            let closes = (count >= length) != (mark == '>');
            end = if mark == '>' { start } else { start + count };
            // It ends with the item that it is in too. How the line starts that is after the item does
            // not matter.
            let is_outside = column < base && !matches!(self.value(end), None | Some('\n'));
            if closes || is_outside {
                self.take_text(end - self.at);
                self.close_items(column);
                return true;
            }
        }
    }

    /// Takes a code span, or a run of backticks that starts none.
    fn backticks(&mut self) {
        let length = self.count(self.at, |c| c == '`');
        let end = self.span_end(self.at + length, length);
        self.take_text(end.map_or(length, |end| end - self.at));
    }

    /// Closes the items of lists that a line at a column is not in.
    fn close_items(&mut self, column: usize) {
        if let Some(lines) = &mut self.lines {
            while lines.columns.pop_if(|base| *base > column).is_some() {}
        }
    }

    /// Notes how a line starts.
    fn line_of(&mut self, kind: LineKind, column: usize) {
        let goes_on = kind == LineKind::Blank
            || (kind == LineKind::Text
                && self.lines.as_ref().is_some_and(|it| it.is_in_a_paragraph));
        if !goes_on {
            self.close_items(column);
        }
        self.paragraph_of(kind);
        self.open_item(kind, column);
    }

    /// Opens an item of a list, on a line at a column, when that is what it has.
    fn open_item(&mut self, kind: LineKind, column: usize) {
        if let LineKind::Item(_, columns) = kind {
            // One that starts further to the right cannot be reached any more.
            self.close_items(column + columns - 1);
            if let Some(lines) = &mut self.lines {
                lines.columns.push(column + columns);
            }
        }
    }

    /// Notes whether a line starts or goes on with a paragraph.
    fn paragraph_of(&mut self, kind: LineKind) {
        if let Some(lines) = &mut self.lines {
            lines.is_quote = match kind {
                LineKind::Quote => true,
                LineKind::Text => lines.is_quote && lines.is_in_a_paragraph,
                _ => false,
            };
            lines.is_cut = false;
            lines.ended = None;
            lines.is_in_a_paragraph =
                matches!(kind, LineKind::Text | LineKind::Quote | LineKind::Item(..));
        }
    }

    /// The columns that `count` characters from `at` on take at the start of a line.
    fn columns(&self, at: usize, count: usize) -> usize {
        self.columns_from(0, at, count)
    }

    /// The column after `count` characters, the first of which is at `at` and at a column.
    fn columns_from(&self, column: usize, at: usize, count: usize) -> usize {
        let items = self.items.get(at..at + count).unwrap_or_default();
        items.iter().fold(column, |column, item| match item.value {
            '\t' => (column / INDENTED + 1) * INDENTED,
            _ => column + 1,
        })
    }

    /// How the text of a line starts that is at `at`, and at a column.
    fn line_kind(&mut self, at: usize, column: usize) -> LineKind {
        match self.value(at) {
            None | Some('\n') => LineKind::Blank,
            Some('>') => {
                let marks = self.count(at, |c| c == '>');
                let blanks = self.count(at + marks, is_blank);
                match self.value(at + marks + blanks) {
                    None | Some('\n') => LineKind::EmptyQuote,
                    Some(_) => LineKind::Quote,
                }
            }
            Some('#') => {
                let count = self.count(at, |c| c == '#');
                let after = self.value(at + count);
                if count <= 6 && after.is_none_or(|c| is_blank(c) || c == '\n') {
                    LineKind::Heading
                } else {
                    LineKind::Text
                }
            }
            Some(mark @ ('`' | '~')) => {
                let count = self.count(at, |c| c == mark);
                if count < 3 {
                    return LineKind::Text;
                }
                let rest = self.count(at + count, |c| c != '\n' && (c != '`' || mark == '~'));
                match self.value(at + count + rest) {
                    None | Some('\n') => LineKind::Fence(count),
                    Some(_) => LineKind::Text,
                }
            }
            Some(first) => {
                if matches!(first, '-' | '=') {
                    let count = self.count(at, |c| c == first);
                    let blanks = self.count(at + count, is_blank);
                    if matches!(self.value(at + count + blanks), None | Some('\n')) {
                        return LineKind::Underline;
                    }
                }
                if matches!(first, '-' | '*' | '_') && self.is_break(at, first) {
                    return LineKind::Break;
                }
                self.item(at, column, first)
            }
        }
    }

    /// Whether three or more of a mark are here and nothing else.
    fn is_break(&mut self, at: usize, mark: char) -> bool {
        if self
            .lines
            .as_ref()
            .is_some_and(|lines| lines.no_break.contains(&at))
        {
            return false;
        }
        let count = self.count(at, |c| c == mark || is_blank(c));
        let line = self.items.get(at..at + count).unwrap_or_default();
        let marks = line.iter().filter(|item| item.value == mark).count();
        let ends = matches!(self.value(at + count), None | Some('\n'));
        if let Some(lines) = &mut self.lines
            && !ends
        {
            lines.no_break = at..at + count;
        }
        ends && marks >= 3
    }

    /// The marker of an item, if one is here with white space after it. There may be nothing else.
    fn item(&mut self, at: usize, column: usize, first: char) -> LineKind {
        let digits = self.count(at, |c| c.is_ascii_digit());
        let mark = match first {
            '-' | '+' | '*' => 1,
            _ if (1..=9).contains(&digits)
                && matches!(self.value(at + digits), Some('.' | ')')) =>
            {
                digits + 1
            }
            _ => return LineKind::Text,
        };
        let blanks = self.count(at + mark, |c| matches!(c, ' ' | '\t'));
        if blanks == 0 {
            return LineKind::Text;
        }
        let end = self.columns_from(column, at, mark + blanks);
        LineKind::Item(mark + blanks, end - column)
    }

    /// The end of the code span whose text starts at `from`, after a run of backticks. One of them is
    /// left out after the other until some that are left start a code span.
    fn span_end(&mut self, from: usize, length: usize) -> Option<usize> {
        let lines = self.lines.as_ref()?;
        let goes_on = lines.is_in_a_paragraph && lines.ended.is_none();
        let base = lines.columns.last().copied().unwrap_or_default();
        let reading = match (goes_on, lines.is_quote) {
            (false, _) => Reading::Code(base + INDENTED),
            (true, true) => Reading::Quote,
            (true, false) => Reading::Paragraph,
        };
        let searched = self.searched(from, reading);
        let fence = searched.fence_after(from);
        let last = fence.map_or(usize::MAX, |(at, _)| at);
        // After a heading or a fenced code block no paragraph is open. A span goes on in the next line
        // when that starts one: it is no code, and in the same item.
        let next_text = searched.text_after(from).filter(|_| !goes_on);
        let other = next_text
            .filter(|(at, stop)| *at < last && !(base..base + INDENTED).contains(&stop.column));
        if let Some((line_end, stop)) = other
            && stop.column >= base + INDENTED
        {
            self.keep(reading, searched);
            return self.span_end_before_code(from, length, line_end, base + INDENTED);
        }
        let next = searched.run_after(length, from);
        let found = next.filter(|at| *at <= last && other.is_none_or(|(end, _)| *at < end));
        let mut shorter = None;
        let mut stop = None;
        if found.is_none() {
            stop = other.or(fence).map(|(_, stop)| stop).or(searched.stop);
            // The JDK looks for these as if the line that ended the search was read.
            for (&length, _) in searched.runs.range(..length).rev() {
                self.steps += 1;
                if let Some(at) = searched.run_after(length, from).filter(|at| *at < last) {
                    shorter = Some(at + length);
                    break;
                }
            }
        }
        // The line of text that it ends in goes on with that paragraph. A fence does not.
        let end = found.map(|at| at + length).or(shorter);
        if let (Some(end), Some((line_end, _))) = (end, next_text)
            && line_end < end
            && found != Some(last)
        {
            self.paragraph_of(LineKind::Text);
        }
        if let Some(stop) = stop {
            self.line_of(stop.kind, stop.column);
            // The JDK goes on as after the line that ended the search, which is of use to nobody. A
            // line that is indented is code then.
            if stop.before.is_some_and(|before| from <= before) {
                self.paragraph_of(LineKind::Blank);
                // An indented `@` is no code when the line that ended the search starts something.
                if let Some(lines) = &mut self.lines {
                    lines.is_cut = matches!(
                        stop.kind,
                        LineKind::Quote | LineKind::Item(..) | LineKind::Fence(_)
                    );
                }
            }
        }
        self.keep(reading, searched);
        end
    }

    /// The end of the code span as [`Self::span_end`] has it, when no paragraph is open and the next
    /// line, which is after `line_end`, is code, as are those that start at `column` or after it.
    ///
    /// How the JDK reads that line depends on how its last search ended.
    fn span_end_before_code(
        &mut self,
        from: usize,
        length: usize,
        line_end: usize,
        column: usize,
    ) -> Option<usize> {
        let lines = self.lines.as_ref()?;
        let mut ended = lines.ended.unwrap_or(Ended::Closed);
        let code = Reading::Code(column);
        let mut end = None;
        let mut left = length;
        while left > 0 && end.is_none() {
            self.steps += 1;
            let reading = match ended {
                Ended::Closed | Ended::Code => Some(code),
                Ended::Text | Ended::Item => Some(Reading::Paragraph),
                Ended::Quote => Some(Reading::Quote),
                Ended::Fence | Ended::InFence => None,
            };
            let searched = reading.map(|reading| (reading, self.searched(from, reading)));
            let run = searched.as_ref().and_then(|(_, searched)| {
                let last = searched.fence_after(from).map_or(usize::MAX, |(at, _)| at);
                let last = if ended == Ended::Closed {
                    line_end
                } else {
                    last
                };
                searched.run_after(left, from).filter(|at| *at <= last)
            });
            if let Some(at) = run {
                end = Some(at + left);
                ended = match (ended, &searched) {
                    // As in [`Self::span_end`], a span that ends at a fence opens no paragraph.
                    (_, Some((_, searched)))
                        if line_end < at
                            && searched
                                .fence_after(from)
                                .is_some_and(|(last, _)| last == at) =>
                    {
                        Ended::Closed
                    }
                    // The code goes on after a span that ends in it.
                    (_, Some((_, searched)))
                        if line_end < at
                            && searched.code_end.is_none_or(|code_end| at < code_end) =>
                    {
                        Ended::Code
                    }
                    _ if line_end < at => Ended::Text,
                    (Ended::Code, Some((_, searched))) if at + left == line_end => {
                        searched.ended_after_code(from, line_end, column)
                    }
                    _ => ended,
                };
            } else {
                ended = match (ended, &searched) {
                    (Ended::Closed, _) => Ended::Code,
                    (Ended::Item, _) => Ended::Item,
                    (_, Some((_, searched))) => searched.ended(from, column),
                    (_, None) => Ended::InFence,
                };
                left -= 1;
            }
            if let Some((reading, searched)) = searched {
                self.keep(reading, searched);
            }
        }
        let is_text = matches!(
            ended,
            Ended::Text | Ended::Item | Ended::Quote | Ended::Fence
        );
        self.paragraph_of(if is_text {
            LineKind::Text
        } else {
            LineKind::Blank
        });
        if let Some(lines) = &mut self.lines {
            let is_past = end.is_some_and(|end| line_end < end);
            lines.ended = (!is_past).then_some(ended);
        }
        end
    }

    /// The lines from a place on that a code span can run over. They are kept with [`Self::keep`], so
    /// that they are not read again for each run.
    fn searched(&mut self, from: usize, reading: Reading) -> Searched {
        let lines = self.lines.as_mut();
        let slot = lines.and_then(|lines| lines.searched.get_mut(reading.slot()));
        match slot.and_then(Option::take) {
            Some(known) if known.start <= from && from <= known.end => known,
            _ => self.search(from, reading),
        }
    }

    fn keep(&mut self, reading: Reading, searched: Searched) {
        let lines = self.lines.as_mut();
        if let Some(slot) = lines.and_then(|lines| lines.searched.get_mut(reading.slot())) {
            *slot = Some(searched);
        }
    }

    /// Looks for runs of backticks from `start` on, up to a line that no code span runs over.
    fn search(&mut self, start: usize, reading: Reading) -> Searched {
        let mut code = match reading {
            Reading::Code(column) => Some(column),
            Reading::Paragraph | Reading::Quote => None,
        };
        let mut searched = Searched {
            start,
            end: start,
            runs: BTreeMap::new(),
            fences: Vec::new(),
            texts: Vec::new(),
            stop: None,
            code_end: None,
        };
        let mut before = None;
        loop {
            let at = searched.end + self.count(searched.end, |c| c != '`' && c != '\n');
            searched.end = at;
            match self.value(at) {
                Some('`') => {
                    let length = self.count(at, |c| c == '`');
                    searched.end = at + length;
                    searched.runs.entry(length).or_default().push(at);
                }
                Some(_) => {
                    let blanks = self.count(at + 1, is_blank);
                    let column = self.columns(at + 1, blanks);
                    let text = at + 1 + blanks;
                    let mut kind = self.line_kind(text, column);
                    code = code.filter(|code| *code <= column);
                    if code.is_some() && kind != LineKind::Blank {
                        kind = LineKind::Text;
                    }
                    if code.is_none() {
                        searched.code_end.get_or_insert(at);
                    }
                    let stop = Stop {
                        kind,
                        column,
                        before,
                    };
                    before = Some(at);
                    match kind {
                        LineKind::Text => searched.texts.push((at, stop)),
                        LineKind::Quote if reading == Reading::Quote => {}
                        LineKind::Fence(length) if self.value(text) == Some('`') => {
                            searched.end = text + length;
                            searched.runs.entry(length).or_default().push(text);
                            searched.fences.push((text, stop));
                            continue;
                        }
                        _ => {
                            searched.stop = Some(stop);
                            return searched;
                        }
                    }
                    searched.end = text;
                }
                None => return searched,
            }
        }
    }

    /// Takes the white space before the content of the comment or of a tag. In a Markdown comment the
    /// indentation of its first line is part of the content when it is on a line of its own.
    pub(crate) fn take_space_before_content(&mut self) -> bool {
        if self.lines.is_none() {
            return self.take_space();
        }
        let mut ends_line = self.at == 0;
        loop {
            let blanks = self.count(self.at, is_blank);
            match self.value(self.at + blanks) {
                Some('\n') => {
                    self.take_text(blanks + 1);
                    ends_line = true;
                }
                Some(_) if ends_line => break,
                _ => {
                    self.take_text(blanks);
                    break;
                }
            }
        }
        ends_line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferrocup_text::Offset;

    /// Lines that are repeated, and what is before and after them. The number of the line takes the
    /// place of `%`, in backticks.
    const REPEATED: &[(&str, &str, &str)] = &[
        ("", "a\n", ""),
        ("", "\n", "a"),
        ("", "    a\n", ""),
        ("", "\\", ""),
        ("", "\\\n", ""),
        ("", "`", ""),
        ("", "` ", ""),
        ("", "`a", ""),
        ("", "`` ` ", ""),
        ("", "`` ` ", "```"),
        ("", "``` `` ` ", ""),
        ("", "`\n", ""),
        ("", "`` a\n", ""),
        ("-", "  \t ", "a"),
        ("", "\\````", ""),
        ("", "\\````` ` ", ""),
        ("", "\\```` a\n", ""),
        ("", "````\\ ", ""),
        ("", "%` \\``", ""),
        ("", ">~~~\n", ""),
        ("", ">~~~\na\n", ""),
        ("", "-\t", "a"),
        ("", "`` a\n", "\n`"),
        ("", "`` a\n", "```\n"),
        ("", "`` a\n\n", ""),
        ("", "> `` a\n", ""),
        ("", "> `` a\n", "`"),
        ("", "```\n", ""),
        ("", "```\n\n", ""),
        ("", "~~~\n", ""),
        ("", "~~~", ""),
        ("", "```a\n", ""),
        ("", "```a`\n", ""),
        ("", "- ```\n", ""),
        ("", "- ` a\n", ""),
        ("", "- ", ""),
        ("", "- ", "a"),
        ("", "- ", "@a"),
        ("", "* ", "- a"),
        ("", "-  - ", "a"),
        ("", "- \n", "a"),
        ("", "+ \n", "a"),
        ("", "- +  \n", "a"),
        ("", "`` a\n+ \n", ""),
        ("", "- a\n", ""),
        ("", "- @a\n", ""),
        ("", "1. ", "a"),
        ("- - 1. - 1. - 1. a", "\nb", ""),
        ("[a]: b \"", "\n2. \\\"", ""),
        ("[a]: b (", "\n2. \\)", ""),
        ("[a]: b \"", "\n\\\"\n2. x", ""),
        ("", "1", ""),
        ("", ">", ""),
        ("", "> ", "a"),
        ("", ">\n", ""),
        ("", "> a\n", ""),
        ("", "#", ""),
        ("", "# ", ""),
        ("", "# `` a\nb\n", ""),
        ("", "# %\nb\n", ""),
        ("", "# ` `` a\n    b\n", ""),
        ("# ", "% a ", "\nb\n    c"),
        ("# ", "`a` ", "\nb"),
        ("", "# `` a\n    b\nc\n", ""),
        ("", "# %\n    b\n", ""),
        ("# ", "`` a ", "\n    b\nc"),
        ("# ", "`` a ", "\n    b\n> c"),
        ("# ", "% a ", "\n    b\nc"),
        ("# `` a ``` b `\n", "    - c\n", ""),
        ("# ", "``` a ", "\n    b `` c\nd"),
        ("", "```\n``` `` a\n    b\n", ""),
        ("", "```\n``` `` a\n", ""),
        ("", "```\n``` `` a\nb\n", ""),
        ("", "=", "a"),
        ("", "_ ", "a"),
        ("", "* * *\n", ""),
        ("", "\t", "a"),
        ("", "\n@a ` ", ""),
        ("", "\n@a ```\n", ""),
        ("", "\n@param <", ""),
        ("", "\n@see A `", ""),
        ("", "{@link A `", ""),
        ("", "{@link A ```\n", ""),
        ("", "{@link A - ", ""),
        ("", "{@code `", ""),
        ("", "{@a ` ", "}"),
        ("", "{@return `\n", "`"),
        ("", "{`", ""),
        ("", "<a b=\"{@return ` ", ""),
        ("", "%\n", ""),
        ("", "%\n", "\n"),
        ("", "% a ", ""),
        ("", "%a\n", "~~~"),
        ("", "*a ", ""),
        ("", "*a", ""),
        ("", "a* ", ""),
        ("", "*a_", ""),
        ("", "**a*b_ ", ""),
        ("", "*a**b_c__ ", ""),
        ("", "*", ""),
        ("a", "*_", ""),
        ("a", "**b", ""),
        ("", "[", ""),
        ("", "]", ""),
        ("", "![", ""),
        ("", "![t][A](", ""),
        ("", "![t][A][x]", "\n\n[x]: y"),
        ("", "[a]", ""),
        ("", "[a](", ""),
        ("", "[a](b ", ""),
        ("", "[a](<b", ""),
        ("", "[a](b \"", ""),
        ("", "[a](b '", ""),
        ("", "[a][", ""),
        ("", "[a", ""),
        ("", "[a](b)", ""),
        ("", "[*a](b)*", ""),
        ("", "[A#b(", ""),
        ("", "[A<", ""),
        ("", "[a]: b\n", ""),
        ("", "[a]: b \"\n", ""),
        ("[a]: b \"", "c\n", ""),
        ("[a]: b\n", "[a] ", ""),
        ("", "[a]:\n", ""),
        ("[", "a\n", ""),
        ("", "<a ", ""),
        ("", "<a b='", ""),
        ("", "<!--", ""),
        ("", "<!A ", ""),
        ("", "<?", ""),
        ("", "<![CDATA[", ""),
        ("", "</", ""),
        ("", "<a:", ""),
        ("", "<a@b.", ""),
        ("<!--\n", "-\n", ""),
        ("", "<x>\n", ""),
        ("", "&a", ""),
        ("", "&#", ""),
        ("", "|", ""),
        ("", "a|b\n", ""),
        ("a|b\n-|-\n", "a|b\n", ""),
        ("a|b\n-|-\n", "|", ""),
        ("", "a|b\n-|-\n\n", ""),
        ("", "|-", ""),
        ("a|\n", "-|", ""),
        ("", "a  \n", ""),
        ("a", "  ", ""),
        ("", "    ", ""),
        ("", "# a #\n", ""),
        ("", "a\n===\n", ""),
        ("", "> - ", "a"),
        ("- - - ", "\n", ""),
        ("- > - > ", "\na", ""),
        ("- > - > a", "\n>", ""),
    ];

    fn read(content: &str) -> (DocComment, u64) {
        let mut text = String::new();
        let mut lines = Vec::new();
        let offset = |at| Offset::from_usize(at).expect("a test is small");
        for line in content.split('\n') {
            let start = offset(text.len());
            text.push_str("///");
            text.push_str(line);
            lines.push(TextRange::new(start, offset(text.len())).expect("it is in order"));
            text.push('\n');
        }
        let text = Arc::new(SourceText::from_string(text).expect("a test is a text"));
        parse(&text, &lines, JavaVersion::NEWEST).expect("a comment has a tree")
    }

    #[test]
    fn twice_the_content_takes_twice_the_steps() {
        for (before, part, after) in REPEATED {
            let steps = |bytes: usize| {
                let mut content = (*before).to_owned();
                let mut index = 0;
                while content.len() < bytes {
                    index += 1;
                    content.push_str(&part.replace('%', &"`".repeat(index)));
                }
                content.push_str(after);
                // The length is not quite what was asked for.
                read(&content).1 * 1_000 / content.len() as u64
            };
            let (once, twice) = (steps(6_000), steps(12_000));
            assert!(
                twice <= once * 5 / 4,
                "{part:?} takes {once} steps for 1,000 bytes, and {twice} when there are twice as many"
            );
        }
    }
}
