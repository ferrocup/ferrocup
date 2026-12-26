//! The blocks of a text: what each line goes on with, and what it starts (section 4 and section 5).

use std::ops::Range;
use std::{iter, mem};

use crate::NESTING_LIMIT;
use crate::NodeKind;
use crate::content::is_blank;

use super::Text;
use super::html::{self, Characters, HtmlEnd, Title};

/// The columns that make a line code, and those of a tab (section 2.2).
const INDENTED: usize = 4;

/// The lines of a block whose text has inlines, each without the white space around it.
pub(super) type Content = Vec<Range<usize>>;

/// What marks an item of a list. Items with the same are in one list (section 5.3).
type ListMark = char;

/// A block that holds others.
#[derive(Clone, Copy, Debug)]
enum Container {
    Quote {
        node: usize,
    },
    List {
        node: usize,
        mark: ListMark,
    },
    Item {
        node: usize,
        /// The columns that the lines after the first one are indented by.
        width: usize,
        is_empty: bool,
    },
}

/// The block that the last line was in, when a line may go on with it.
#[derive(Debug, Default)]
enum Leaf {
    #[default]
    None,
    Paragraph {
        node: usize,
        lines: Content,
        definitions: Definitions,
    },
    Indented {
        node: usize,
    },
    Fenced {
        node: usize,
        mark: char,
        length: usize,
    },
    Html {
        node: usize,
        end: HtmlEnd,
    },
    Table {
        node: usize,
        columns: usize,
    },
}

/// Whether link reference definitions may still be at the start of a paragraph (section 4.7).
#[derive(Clone, Copy, Debug)]
enum Definitions {
    /// A line more could make one.
    Possible,
    /// One has a title that has not ended.
    Open(OpenTitle),
    /// What is left is none.
    Taken,
}

/// A title that more lines may end.
#[derive(Clone, Copy, Debug)]
struct OpenTitle {
    /// What would end it.
    mark: char,
    /// How many lines of the paragraph it is not in.
    seen: usize,
    /// Where the title starts, if the definition is one without it.
    start: Option<usize>,
}

/// A place in a line. The columns of a tab can be taken in part.
#[derive(Clone, Copy, Debug)]
struct Cursor {
    at: usize,
    /// Where the line ends.
    end: usize,
    /// How many columns are taken, and the column that the character at `at` starts in.
    column: usize,
    at_column: usize,
}

/// The marker of an item.
#[derive(Clone, Copy, Debug)]
struct Marker {
    mark: ListMark,
    /// How many characters it has.
    length: usize,
    /// Whether it can end a paragraph: something is after it, and its number is 1.
    ends_paragraph: bool,
}

/// Finds the blocks of a text. Gives the lines of those with inlines.
pub(super) fn read(text: &mut Text<'_>) -> Vec<Content> {
    let mut blocks = Blocks {
        text,
        containers: Vec::new(),
        leaf: Leaf::None,
        contents: Vec::new(),
    };
    let mut start = 0;
    while start < blocks.text.cells.len() {
        let end = blocks.line_end(start);
        blocks.line(start, end);
        start = end + 1;
    }
    blocks.close(0);
    blocks.contents
}

struct Blocks<'a, 'b> {
    text: &'a mut Text<'b>,
    containers: Vec<Container>,
    leaf: Leaf,
    contents: Vec<Content>,
}

impl<'b> Blocks<'_, 'b> {
    // Looking at a line.

    fn line_end(&mut self, start: usize) -> usize {
        let rest = self.text.cells.get(start..).unwrap_or_default();
        let length = rest.iter().take_while(|cell| cell.value != '\n').count();
        self.text.step(length + 1);
        start + length
    }

    fn value(&self, at: usize) -> Option<char> {
        self.text.value(at)
    }

    /// The characters of a range.
    fn characters(&self, range: Range<usize>) -> Characters<'b> {
        let cells = self.text.cells.get(range).unwrap_or_default();
        let values = cells.iter().map(|cell| cell.value).collect();
        Characters::new(values, self.text.steps)
    }

    /// How many characters from `at` up to `end` are wanted.
    fn count(&mut self, at: usize, end: usize, wanted: impl Fn(char) -> bool) -> usize {
        let rest = self.text.cells.get(at..end).unwrap_or_default();
        let count = rest.iter().take_while(|cell| wanted(cell.value)).count();
        self.text.step(count + 1);
        count
    }

    fn is_blank(&mut self, at: usize, end: usize) -> bool {
        at + self.count(at, end, is_blank) >= end
    }

    /// The end of a range without the white space there.
    fn trimmed(&mut self, start: usize, end: usize) -> usize {
        let cells = self.text.cells.get(start..end).unwrap_or_default();
        let blanks = cells.iter().rev().take_while(|cell| is_blank(cell.value));
        let blanks = blanks.count();
        self.text.step(blanks + 1);
        end - blanks
    }

    fn next_column(&self, at: usize, column: usize) -> usize {
        if self.value(at) == Some('\t') {
            (column / INDENTED + 1) * INDENTED
        } else {
            column + 1
        }
    }

    /// Where the text of the line starts from the cursor on, and how far it is indented.
    fn indentation(&mut self, cursor: Cursor) -> (Cursor, usize) {
        let blanks = self.count(cursor.at, cursor.end, is_blank);
        let text = cursor.at + blanks;
        let column =
            (cursor.at..text).fold(cursor.at_column, |column, at| self.next_column(at, column));
        let column = column.max(cursor.column);
        let start = Cursor {
            at: text,
            end: cursor.end,
            column,
            at_column: column,
        };
        (start, column - cursor.column)
    }

    /// The cursor after so many columns of white space.
    fn after_columns(&self, mut cursor: Cursor, columns: usize) -> Cursor {
        cursor.column += columns;
        while cursor.at < cursor.end {
            let next = self.next_column(cursor.at, cursor.at_column);
            if next > cursor.column {
                break;
            }
            cursor.at += 1;
            cursor.at_column = next;
        }
        cursor
    }

    /// The cursor after a marker, which has no white space in it.
    fn after_marker(cursor: Cursor, length: usize) -> Cursor {
        Cursor {
            at: cursor.at + length,
            column: cursor.column + length,
            at_column: cursor.column + length,
            ..cursor
        }
    }

    // Opening and closing.

    /// Lets every open block end no earlier than `end`.
    fn extend(&mut self, end: usize) {
        for container in &self.containers {
            let (Container::Quote { node }
            | Container::List { node, .. }
            | Container::Item { node, .. }) = *container;
            if let Some(node) = self.text.nodes.get_mut(node) {
                node.end = node.end.max(end);
            }
        }
        let node = match &self.leaf {
            Leaf::None => return,
            Leaf::Paragraph { node, .. }
            | Leaf::Indented { node }
            | Leaf::Fenced { node, .. }
            | Leaf::Html { node, .. }
            | Leaf::Table { node, .. } => *node,
        };
        if let Some(node) = self.text.nodes.get_mut(node) {
            node.end = node.end.max(end);
        }
    }

    /// Closes the last block, and the containers from `count` on.
    fn close(&mut self, count: usize) {
        self.containers.truncate(count);
        if let Leaf::Paragraph {
            node, mut lines, ..
        } = mem::take(&mut self.leaf)
        {
            self.take_definitions(node, &mut lines, false);
            if !lines.is_empty() {
                self.contents.push(lines);
            }
        }
    }

    /// Makes room for a new block in the containers that the line is in. Of a list that takes only an
    /// item with its own mark.
    fn make_room(&mut self, matched: Option<usize>, mark: Option<ListMark>) {
        if let Some(matched) = matched {
            self.close(matched);
        }
        if let Some(Container::List { mark: own, .. }) = self.containers.last()
            && Some(*own) != mark
        {
            self.containers.pop();
        }
        if let Some(Container::Item { is_empty, .. }) = self.containers.last_mut() {
            *is_empty = false;
        }
    }

    // Reading a line.

    fn line(&mut self, start: usize, end: usize) {
        let cursor = Cursor {
            at: start,
            end,
            column: 0,
            at_column: 0,
        };
        let (cursor, matched) = self.containers_of(cursor);
        let is_all = matched == self.containers.len();
        if is_all && self.goes_on(cursor) {
            return;
        }
        self.start_blocks(cursor, matched, is_all);
    }

    /// Goes past what is before the content in each container that the line goes on with (Appendix,
    /// "Phase 1", step 1). Gives how many these are.
    fn containers_of(&mut self, mut cursor: Cursor) -> (Cursor, usize) {
        let mut matched = 0;
        while let Some(container) = self.containers.get(matched).copied() {
            self.text.step(1);
            let (text, indentation) = self.indentation(cursor);
            match container {
                Container::List { .. } => {}
                Container::Quote { .. } => {
                    if indentation >= INDENTED
                        || text.at == text.end
                        || self.value(text.at) != Some('>')
                    {
                        break;
                    }
                    cursor = self.take_quote_mark(text, matched + 1);
                }
                Container::Item {
                    width, is_empty, ..
                } => {
                    if text.at == text.end {
                        if is_empty {
                            break;
                        }
                        cursor = text;
                    } else if indentation >= width {
                        cursor = self.after_columns(cursor, width);
                    } else {
                        break;
                    }
                }
            }
            matched += 1;
        }
        (cursor, matched)
    }

    /// Takes a `>`, with one column of the white space after it, for the first `count` containers.
    fn take_quote_mark(&mut self, cursor: Cursor, count: usize) -> Cursor {
        self.text.mark(cursor.at..cursor.at + 1);
        for container in self.containers.iter().take(count) {
            let (Container::Quote { node }
            | Container::List { node, .. }
            | Container::Item { node, .. }) = *container;
            if let Some(node) = self.text.nodes.get_mut(node) {
                node.end = node.end.max(cursor.at + 1);
            }
        }
        let after = Self::after_marker(cursor, 1);
        if after.at < after.end && self.value(after.at).is_some_and(is_blank) {
            self.after_columns(after, 1)
        } else {
            after
        }
    }

    /// Goes on with the last block, when that decides alone whether a line is in it.
    fn goes_on(&mut self, cursor: Cursor) -> bool {
        let Cursor { at, end, .. } = cursor;
        let (text, indentation) = self.indentation(cursor);
        let is_blank_line = text.at == end;
        match self.leaf {
            Leaf::Fenced { mark, length, .. } => {
                let count = self.count(text.at, end, |c| c == mark);
                let closes = indentation < INDENTED
                    && count >= length
                    && self.is_blank(text.at + count, end);
                if closes {
                    self.text.mark(text.at..text.at + count);
                    self.extend(text.at + count);
                    self.leaf = Leaf::None;
                } else if !is_blank_line {
                    self.extend(end);
                }
                true
            }
            Leaf::Html {
                end: HtmlEnd::BlankLine,
                ..
            } if is_blank_line => false,
            Leaf::Html { end: how, .. } => {
                if !is_blank_line {
                    self.extend(end);
                }
                let line = self.characters(at..end);
                if how.is_on(&line) {
                    self.leaf = Leaf::None;
                }
                true
            }
            Leaf::Indented { .. } if is_blank_line => true,
            Leaf::Indented { .. } if indentation >= INDENTED => {
                self.extend(end);
                true
            }
            Leaf::Table { .. } => {
                // The JDK's parser takes such a line for a row whatever it could start.
                let line = self.characters(text.at..end);
                let is_row = line.all().contains(&'|') && !is_pipe_alone(line.all());
                if is_row {
                    self.row(text.at, end);
                }
                is_row
            }
            _ => false,
        }
    }

    /// Opens the blocks that a line starts (Appendix, "Phase 1", steps 2 and 3).
    fn start_blocks(&mut self, mut cursor: Cursor, matched: usize, is_all: bool) {
        // Nothing is closed before a block opens, since the line may go on with a paragraph without the
        // marks of its containers.
        let mut unmatched = Some(matched);
        loop {
            let (text, indentation) = self.indentation(cursor);
            let (at, end) = (text.at, text.end);
            if at == end {
                if unmatched.is_some() {
                    self.close(matched);
                }
                return;
            }
            let is_text = unmatched.is_some() && matches!(self.leaf, Leaf::Paragraph { .. });
            if indentation >= INDENTED {
                if is_text {
                    // The JDK's parser takes the line under the header of a table also here.
                    if is_all && self.start_table(at, end) {
                        return;
                    }
                    break;
                }
                self.make_room(unmatched, None);
                let start = self.after_columns(cursor, INDENTED).at;
                self.leaf = Leaf::Indented {
                    node: self.text.node(NodeKind::CodeBlock, start, end),
                };
                self.extend(end);
                return;
            }
            if self.value(at) == Some('>') && self.can_nest() {
                self.make_room(unmatched.take(), None);
                let node = self.text.node(NodeKind::BlockQuote, at, at + 1);
                self.containers.push(Container::Quote { node });
                cursor = self.take_quote_mark(text, self.containers.len());
                continue;
            }
            let goes_on = is_text && is_all;
            if self.start_leaf(at, end, unmatched, is_text, goes_on) {
                return;
            }
            let Some(marker) = self.marker(at, end) else {
                break;
            };
            if goes_on && !marker.ends_paragraph {
                // Definitions are no paragraph, so the marker needs to end none after them.
                self.settle();
            }
            let is_text = matches!(self.leaf, Leaf::Paragraph { .. });
            if (goes_on && is_text && !marker.ends_paragraph) || !self.can_nest() {
                break;
            }
            self.make_room(unmatched.take(), Some(marker.mark));
            cursor = self.item(cursor, text, marker);
        }
        self.text_line(cursor, unmatched);
    }

    /// Whether another block may hold blocks here. One more than the limit allows is opened, and is
    /// erroneous.
    fn can_nest(&self) -> bool {
        let is_level = |container: &&Container| !matches!(container, Container::List { .. });
        self.containers.iter().filter(is_level).count() <= NESTING_LIMIT
    }

    /// Goes on with a paragraph or a table, or starts a paragraph.
    fn text_line(&mut self, cursor: Cursor, unmatched: Option<usize>) {
        let (Cursor { at, end, .. }, _) = self.indentation(cursor);
        let last = self.trimmed(at, end);
        if unmatched.is_some() {
            if let Leaf::Paragraph { lines, .. } = &mut self.leaf {
                lines.push(at..last);
                return self.extend(last);
            }
            // The JDK's parser lets a table go on so too, also without the marks of its containers.
            if let Leaf::Table { .. } = self.leaf {
                let line = self.characters(at..end);
                if !is_pipe_alone(line.all()) {
                    return self.row(at, end);
                }
            }
        }
        self.make_room(unmatched, None);
        self.leaf = Leaf::Paragraph {
            node: self.text.node(NodeKind::Paragraph, at, last),
            lines: one_line(at..last),
            definitions: Definitions::Possible,
        };
        self.extend(last);
    }

    // Blocks that hold no others.

    /// Starts a block whose start is on this line. `is_text` says that the line would go on with a
    /// paragraph, and `goes_on` that it would with the marks of all its containers.
    fn start_leaf(
        &mut self,
        at: usize,
        end: usize,
        unmatched: Option<usize>,
        is_text: bool,
        goes_on: bool,
    ) -> bool {
        let Some(first) = self.value(at) else {
            return false;
        };
        if goes_on && self.start_table(at, end) {
            return true;
        }
        match first {
            '#' => self.heading(at, end, unmatched),
            '`' | '~' => self.fence(at, end, unmatched),
            '<' => {
                let line = self.characters(at..end);
                let is_row = unmatched.is_some() && matches!(self.leaf, Leaf::Table { .. });
                let Some(how) = html::block(&line, !is_text && !is_row) else {
                    return false;
                };
                self.make_room(unmatched, None);
                let node = self.text.node(NodeKind::HtmlBlock, at, end);
                self.leaf = Leaf::Html { node, end: how };
                self.extend(end);
                if how.is_on(&line) {
                    self.leaf = Leaf::None;
                }
                true
            }
            '=' | '-' if goes_on && self.underline(at, end) => true,
            '*' | '-' | '_' => {
                let line = self.characters(at..end);
                let line = line.all();
                let marks = line.iter().filter(|c| **c == first).count();
                let is_break =
                    marks >= 3 && line.iter().all(|c| *c == first || matches!(*c, ' ' | '\t'));
                if is_break {
                    let last = self.trimmed(at, end);
                    self.make_room(unmatched, None);
                    self.text.node(NodeKind::ThematicBreak, at, last);
                    self.text.mark(at..last);
                    self.extend(last);
                }
                is_break
            }
            _ => false,
        }
    }

    /// Section 4.2.
    fn heading(&mut self, at: usize, end: usize, unmatched: Option<usize>) -> bool {
        let marks = self.count(at, end, |c| c == '#');
        let after = at + marks;
        if marks > 6 || (after < end && !self.value(after).is_some_and(is_blank)) {
            return false;
        }
        let last = self.trimmed(at, end);
        self.make_room(unmatched, None);
        self.text.node(NodeKind::Heading, at, last);
        self.text.mark(at..after);
        self.extend(last);

        let start = after + self.count(after, end, is_blank);
        let line = self.characters(start.min(last)..last);
        let line = line.all();
        let closing = line.iter().rev().take_while(|c| **c == '#').count();
        let mut last = last;
        // The marks at the end are some only after white space.
        if closing > 0
            && (closing == line.len() || self.value(last - closing - 1).is_some_and(is_blank))
        {
            self.text.mark(last - closing..last);
            last = self.trimmed(start, last - closing);
        }
        if start < last {
            self.contents.push(one_line(start..last));
        }
        true
    }

    /// Section 4.5.
    fn fence(&mut self, at: usize, end: usize, unmatched: Option<usize>) -> bool {
        let Some(mark) = self.value(at) else {
            return false;
        };
        let length = self.count(at, end, |c| c == mark);
        let rest = self.count(at + length, end, |c| c != '`');
        if length < 3 || (mark == '`' && at + length + rest < end) {
            return false;
        }
        self.make_room(unmatched, None);
        let last = self.trimmed(at, end);
        let node = self.text.node(NodeKind::CodeBlock, at, last);
        self.text.mark(at..at + length);
        self.leaf = Leaf::Fenced { node, mark, length };
        self.extend(last);
        true
    }

    /// The line under a heading (section 4.3).
    fn underline(&mut self, at: usize, end: usize) -> bool {
        let Some(mark) = self.value(at) else {
            return false;
        };
        let length = self.count(at, end, |c| c == mark);
        if !self.is_blank(at + length, end) {
            return false;
        }
        let Leaf::Paragraph {
            node, mut lines, ..
        } = mem::take(&mut self.leaf)
        else {
            return false;
        };
        self.take_definitions(node, &mut lines, false);
        if lines.is_empty() {
            // Nothing is left that this could be under. It starts a paragraph, or something else.
            return false;
        }
        if let Some(node) = self.text.nodes.get_mut(node) {
            node.kind = NodeKind::Heading;
            node.end = at + length;
        }
        self.contents.push(lines);
        self.text.mark(at..at + length);
        self.extend(at + length);
        true
    }

    // Lists.

    /// The marker of an item (section 5.2).
    fn marker(&mut self, at: usize, end: usize) -> Option<Marker> {
        let digits = self.count(at, end.min(at + 10), |c| c.is_ascii_digit());
        let (mark, length) = match self.value(at)? {
            bullet @ ('-' | '+' | '*') => (bullet, 1),
            _ if (1..=9).contains(&digits) && at + digits < end => {
                (self.value(at + digits)?, digits + 1)
            }
            _ => return None,
        };
        if digits > 0 && !matches!(mark, '.' | ')') {
            return None;
        }
        let is_empty = self.is_blank(at + length, end);
        if !is_empty && !self.value(at + length).is_some_and(is_blank) {
            return None;
        }
        let number = self.characters(at..at + digits);
        let number = number.all();
        let is_one = number.last() == Some(&'1') && number.iter().rev().skip(1).all(|c| *c == '0');
        Some(Marker {
            mark,
            length,
            ends_paragraph: !is_empty && (digits == 0 || is_one),
        })
    }

    /// Opens an item, whose line is at `cursor` and whose marker is at `text`. Gives where its content
    /// starts.
    fn item(&mut self, cursor: Cursor, text: Cursor, marker: Marker) -> Cursor {
        let end = text.at + marker.length;
        if !matches!(self.containers.last(), Some(Container::List { .. })) {
            let node = self.text.node(NodeKind::List, text.at, end);
            let mark = marker.mark;
            self.containers.push(Container::List { node, mark });
        }
        let node = self.text.node(NodeKind::ListItem, text.at, end);
        self.text.mark(text.at..end);
        let after = Self::after_marker(text, marker.length);
        let (content, blanks) = self.indentation(after);
        let is_empty = content.at == content.end;
        // With more white space the content is code.
        let padding = if is_empty || blanks > INDENTED {
            1
        } else {
            blanks
        };
        self.containers.push(Container::Item {
            node,
            width: after.column + padding - cursor.column,
            is_empty: true,
        });
        self.extend(end);
        if is_empty {
            content
        } else {
            self.after_columns(after, padding)
        }
    }

    // Tables. They are those of the JDK's parser, which are close to those of GitHub.

    /// Makes a table of a paragraph of one line when the line under it says so.
    fn start_table(&mut self, at: usize, end: usize) -> bool {
        if !matches!(self.value(at), Some('|' | ':' | '-')) {
            return false;
        }
        let line = self.characters(at..end);
        let Some(columns) = delimiters(line.all()) else {
            return false;
        };
        self.settle();
        let Leaf::Paragraph {
            node,
            lines,
            definitions,
        } = &mut self.leaf
        else {
            return false;
        };
        let node = *node;
        // A line that could be the start of a title may be the header too.
        let header = match (lines.as_slice(), &definitions) {
            ([header], _) => header.clone(),
            ([.., last], Definitions::Open(title)) if title.start == Some(last.start) => {
                last.clone()
            }
            _ => return false,
        };
        let mut before = Content::new();
        if lines.len() > 1 {
            before = mem::take(lines);
        }
        let head = self.characters(header.clone());
        let head = head.all();
        let count = cells(head).len();
        // White space after the last pipe is one more cell to the JDK's parser, but only in the header, and
        // only when it does not start with a pipe.
        let is_spaced = !head.starts_with(&['|'])
            && is_separator(head, header.len() - 1)
            && self.value(header.end).is_some_and(is_blank);
        let count = count + usize::from(is_spaced);
        let is_table = head.contains(&'|') && columns >= count;
        if !before.is_empty() {
            if is_table {
                self.take_definitions(node, &mut before, false);
            }
            if let Leaf::Paragraph { lines, .. } = &mut self.leaf {
                *lines = before;
            }
        }
        if !is_table {
            return false;
        }
        if let Some(node) = self.text.nodes.get_mut(node) {
            node.kind = NodeKind::Table;
        }
        self.leaf = Leaf::Table {
            node,
            columns: count,
        };
        self.row(header.start, header.end);
        let last = self.trimmed(at, end);
        self.text.mark(at..last);
        self.extend(last);
        true
    }

    fn row(&mut self, at: usize, end: usize) {
        let Leaf::Table { columns, .. } = self.leaf else {
            return;
        };
        let last = self.trimmed(at, end);
        self.text.node(NodeKind::TableRow, at, last);
        self.extend(last);
        let line = self.characters(at..last);
        let line = line.all();
        for index in 0..line.len() {
            if is_separator(line, index) {
                self.text.mark(at + index..at + index + 1);
            }
        }
        for cell in cells(line).into_iter().take(columns) {
            let start = at + cell.start;
            let end = self.trimmed(start, at + cell.end);
            let start = start + self.count(start, end, is_blank);
            if start < end {
                self.text.node(NodeKind::TableCell, start, end);
                self.contents.push(one_line(start..end));
            }
        }
    }

    // Link reference definitions (section 4.7).

    /// Takes the definitions off the paragraph that a line comes after. When there is nothing else in it,
    /// there is no paragraph.
    fn settle(&mut self) {
        let (node, mut lines) = match &mut self.leaf {
            Leaf::Paragraph {
                node,
                lines,
                definitions,
            } if !matches!(definitions, Definitions::Taken) => (*node, mem::take(lines)),
            _ => return,
        };
        if let Leaf::Paragraph {
            definitions: Definitions::Open(title),
            ..
        } = self.leaf
        {
            let more = lines.get(title.seen..).unwrap_or_default();
            if !more.iter().any(|line| self.may_end(title.mark, line)) {
                let seen = lines.len();
                self.leaf = Leaf::Paragraph {
                    node,
                    lines,
                    definitions: Definitions::Open(OpenTitle { seen, ..title }),
                };
                return;
            }
        }
        let definitions = self.take_definitions(node, &mut lines, true);
        self.leaf = if lines.is_empty() {
            Leaf::None
        } else {
            Leaf::Paragraph {
                node,
                lines,
                definitions,
            }
        };
    }

    /// Whether a line has the mark that ends a title, or a `(` that makes one in parentheses none.
    fn may_end(&self, mark: char, line: &Range<usize>) -> bool {
        self.text.step(line.len());
        let mut is_escaped = false;
        line.clone().any(|at| {
            let value = self.value(at);
            let is_found = value == Some(mark) || (mark == ')' && value == Some('('));
            let was_escaped = is_escaped;
            is_escaped = !was_escaped && value == Some('\\');
            is_found && !was_escaped
        })
    }

    /// Takes the definitions off the start of a paragraph, and says whether more lines could make more of
    /// them. `goes_on` says that such lines may come, so that a title that is open may still end.
    fn take_definitions(&mut self, node: usize, lines: &mut Content, goes_on: bool) -> Definitions {
        let first = lines.first().and_then(|first| self.value(first.start));
        if first != Some('[') {
            return Definitions::Taken;
        }
        // The text of the lines, and the cell of each character.
        let mut characters = Vec::new();
        let mut places = Vec::new();
        for line in &*lines {
            let cells = self.text.cells.get(line.clone()).unwrap_or_default();
            characters.extend(cells.iter().map(|cell| cell.value));
            places.extend(line.clone());
            characters.push('\n');
            places.push(line.end);
        }
        let characters = Characters::new(characters, self.text.steps);
        let place = |at: usize| places.get(at).copied().unwrap_or_default();
        let mut at = 0;
        let left = loop {
            let definition = match definition(&characters, at, goes_on) {
                Ok(definition) => definition,
                Err(Definitions::Open(title)) => {
                    let start = title.start.map(place);
                    break Definitions::Open(OpenTitle { start, ..title });
                }
                Err(left) => break left,
            };
            let label = characters.slice(at + 1..definition.label - 1);
            if let Some(label) = label.and_then(html::normalized) {
                self.text.labels.insert(label);
            }
            self.text.mark(place(at)..place(at) + 1);
            self.text
                .mark(place(definition.label - 1)..place(definition.label) + 1);
            let end = place(definition.end - 1) + 1;
            self.text.node(NodeKind::LinkDefinition, place(at), end);
            at = definition.end + html::count(&characters, definition.end, |c| c != '\n') + 1;
        };
        if at > 0 {
            let start = places.get(at).copied();
            lines.retain(|line| start.is_some_and(|start| line.start >= start));
            // A paragraph with nothing left has no range, and is dropped.
            if let Some(node) = self.text.nodes.get_mut(node) {
                node.start = start.unwrap_or(node.end);
            }
        }
        match left {
            Definitions::Open(title) => Definitions::Open(OpenTitle {
                seen: lines.len(),
                ..title
            }),
            left => left,
        }
    }
}

/// Where the parts of a definition are.
struct Definition {
    /// After the `]` of its label, where the `:` is.
    label: usize,
    end: usize,
}

/// The definition at the start of a line of a paragraph, or whether more lines could make one.
fn definition(text: &Characters<'_>, at: usize, goes_on: bool) -> Result<Definition, Definitions> {
    let Some(label) = html::label(text, at) else {
        // No label is longer. Its brackets and the end of the last line are here too.
        let may_go_on = text.get(at) == Some('[') && text.len() - at <= 1_002;
        return Err(if may_go_on {
            Definitions::Possible
        } else {
            Definitions::Taken
        });
    };
    let name = text.slice(at + 1..label - 1).unwrap_or_default();
    if text.get(label) != Some(':') || name.iter().all(|c| html::is_space(*c)) {
        return Err(Definitions::Taken);
    }
    let start = label + 1 + html::count(text, label + 1, html::is_space);
    if start == text.len() {
        return Err(Definitions::Possible);
    }
    let end = html::destination(text, start).filter(|end| *end > start);
    let end = end.ok_or(Definitions::Taken)?;
    let ends_line = |at: usize| {
        let blanks = html::count(text, at, is_blank);
        text.get(at + blanks).is_none_or(|next| next == '\n')
    };
    let title = end + html::count(text, end, html::is_space);
    if title > end {
        match html::title(text, title) {
            Title::End(end) if ends_line(end) => return Ok(Definition { label, end }),
            Title::Open(mark) if goes_on => {
                return Err(Definitions::Open(OpenTitle {
                    mark,
                    seen: 0,
                    start: ends_line(end).then_some(title),
                }));
            }
            _ => {}
        }
    }
    if ends_line(end) {
        return Ok(Definition { label, end });
    }
    Err(Definitions::Taken)
}

fn one_line(line: Range<usize>) -> Content {
    iter::once(line).collect()
}

fn is_pipe_alone(line: &[char]) -> bool {
    line.iter().filter(|c| !is_blank(**c)).eq(['|'].iter())
}

/// The number of columns, if the line is the one under the header of a table.
fn delimiters(line: &[char]) -> Option<usize> {
    let is_mark = |c: &char| matches!(c, '|' | '-' | ':') || is_blank(*c);
    if !line.contains(&'|') || !line.iter().all(is_mark) {
        return None;
    }
    let columns = cells(line);
    let is_column = |cell: &Range<usize>| {
        let cell: String = line.get(cell.clone()).unwrap_or_default().iter().collect();
        let cell = cell.trim_matches(is_blank);
        let cell = cell.strip_prefix(':').unwrap_or(cell);
        let cell = cell.strip_suffix(':').unwrap_or(cell);
        !cell.is_empty() && cell.chars().all(|c| c == '-')
    };
    (!columns.is_empty() && columns.iter().all(is_column)).then_some(columns.len())
}

/// Whether a pipe that ends a cell is at `at`. One after a backslash is text.
fn is_separator(line: &[char], at: usize) -> bool {
    line.get(at) == Some(&'|') && (at == 0 || line.get(at - 1) != Some(&'\\'))
}

/// The cells of a row, between its pipes.
fn cells(line: &[char]) -> Vec<Range<usize>> {
    let blanks = line.iter().take_while(|c| is_blank(**c)).count();
    let first = if line.get(blanks) == Some(&'|') {
        blanks + 1
    } else {
        0
    };
    let mut start = first;
    let mut cells = Vec::new();
    for at in first..line.len() {
        if is_separator(line, at) {
            cells.push(start..at);
            start = at + 1;
        }
    }
    let rest = line.get(start..).unwrap_or_default();
    if !rest.iter().all(|c| is_blank(*c)) {
        cells.push(start..line.len());
    }
    cells
}
