//! The document: a layout, described before it is printed.
//!
//! It is the group-and-line model of Philip Wadler's paper "A prettier printer", as one flat list of
//! elements. A container is a start element and an end element, so building a document, printing it
//! and dropping it never recurse.

use std::{mem, ops::Range};

use ferrocup_java_syntax::SyntaxKind;
use ferrocup_text::{Offset, TextRange, text_width};

use crate::count::Count;
use crate::doc_comments::Draft;
use crate::error::InternalError;
use crate::lines::lines;
use crate::rewrites::{MadeText, RewriteKind};
use crate::strings::Strings;
use crate::text_blocks::TextBlock;
use crate::tokens::{
    Role, Tokens, is_comment, is_later_part, is_line_comment, line_comment_text,
    plain_comment_text, role, token_text, trim_end,
};

/// The width that a filled comment is laid out as: that of its `/**`. What is after it is on another line.
pub(crate) const FILLED_WIDTH: u32 = 3;

/// The width of each delimiter of a text block.
pub(crate) const TEXT_BLOCK_WIDTH: u32 = 3;

/// What an indent is for. The printer turns it into columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentKind {
    /// The inside of a block.
    Block,
    /// The rest of a broken line.
    Continuation,
}

/// A group of a document that is built, for what depends on whether it is broken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupId(u32);

/// An empty line of a document that a later group decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmptyLineId(usize);

impl EmptyLineId {
    /// The one that is in no document.
    pub(crate) const NONE: Self = Self(usize::MAX);
}

/// How the later lines of text that is copied are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CopyKind {
    /// As they stand in the file.
    AsWritten,
    /// The same, for a region in which formatting is turned off.
    Region,
    /// The same, for a region up to the end of the file, where the result ends too.
    ToEnd,
    /// Moved with the first line, as those of a block comment are.
    Comment,
}

/// One element of a [`Document`].
///
/// A width is what the text takes on one line, in the unit that `text_width` counts, and counts no
/// further than `u32::MAX`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Element {
    /// The first `len` bytes of a token, which hold no line ending: all of it, or a line comment
    /// without the whitespace at its end.
    Token { token: u32, len: u32, width: u32 },
    /// A token of whitespace that is written as a Unicode escape. The plain whitespace that is with
    /// it in its token, at either end, is layout.
    Escaped { token: u32 },
    /// The text from the first of these tokens to the last. `width` is that of its first line. With
    /// `breaks`, the line breaks in it break the groups around it, which those of a comment do not.
    Copied {
        tokens: Range<u32>,
        kind: CopyKind,
        width: u32,
        breaks: bool,
    },
    /// A text block, whose lines are moved to the indent of the line that it starts on. The line breaks
    /// in it break the groups around it.
    TextBlock(Box<TextBlock>),
    /// Text that is not in the file.
    Made { text: MadeText, width: u32 },
    /// A documentation comment, filled at the column that it lands on. It is on lines of its own.
    Filled(Box<Draft>),
    /// String literals. In a broken group each is on a line of its own, and they are cut again when one
    /// does not fit there. `after` is the width of the code that follows them on their last line, without
    /// a comment and what comes after that.
    Strings { strings: Box<Strings>, after: u32 },
    /// One space, or nothing at the start of a line.
    Space,
    /// A space when its group is flat, and a line break when that is broken.
    Line,
    /// Nothing when its group is flat, and a line break when that is broken.
    SoftLine,
    /// A line break.
    HardLine,
    /// A line break and an empty line.
    BlankLine,
    /// An empty line at the line break before it, when the group whose element has the index `group`
    /// is broken. That group is before it, or starts the code after it, with nothing but comments
    /// between.
    EmptyLineIfBroken { group: Option<u32> },
    /// An empty line at the line break before it, when the group whose element has the index `group`,
    /// which is before it, is not broken.
    EmptyLineIfFlat { group: u32 },
    /// A `Line` or a `SoftLine` between two items of a fill. It breaks when the item after it, which
    /// is `next` wide, does not fit.
    Separator { soft: bool, next: u32 },
    /// Its contents, flat if they fit. `width` is that of the contents and of what follows them up
    /// to the next place where a line can break. With a `forced` break in it, it is never flat.
    /// `starts_with_space` says whether the width starts with a space. It is broken as well when the
    /// group whose element has the index `with` is. In a flat group it is flat.
    ///
    /// `hanging` is the index of the [`Hanging`](Self::Hanging) right in it, if it has one. With a break
    /// that is always made in that, `width` is that of what is before the break.
    Group {
        width: u32,
        forced: bool,
        starts_with_space: bool,
        with: Option<u32>,
        hanging: Option<u32>,
    },
    /// Rows of arrays, each in a group that is broken when this is, with a line break between two. A break
    /// between two rows does not break this. It is flat when each row fits on its line and takes no more
    /// than that. A break that is always made is `forced`, and so is a comment of several lines in a row. `width` is that of the widest row, with what is beside it on its line.
    Rows { width: u32, forced: bool },
    /// The last item of the group right around it, which can go on over more lines while that group is
    /// flat. A break that is always made after its first line does not break that group, but breaks the
    /// ones around that. The groups in it are flat only if they fit, also when the one around it is flat.
    ///
    /// With a `first`, which is the width of the group up to the end of the first line, that group is flat
    /// as well when so much fits and the item would not fit on a line of its own either. That line is
    /// `whole` wide, which is no width that fits when a break is always made.
    ///
    /// With `from_line`, the lines that start inside it are indented from the line that it starts on, and
    /// not from the containers around it. Without it they are indented from those, but by no more than a
    /// continuation from that line.
    Hanging {
        from_line: bool,
        first: Option<u32>,
        whole: u32,
    },
    /// Its contents, with the lines that start inside it indented.
    Indent(IndentKind),
    /// Its contents, with the lines that start inside it at a continuation when the group whose
    /// element has the index `group` is broken.
    IndentIfBroken { group: u32 },
    /// Items, with separators between them.
    Fill,
    /// What a rewrite puts in the place of the file's bytes in `range`.
    Rewrite { kind: RewriteKind, range: TextRange },
    /// The end of the innermost container.
    End,
}

/// A layout of a whole file that holds every token it has to.
///
/// A [`DocumentBuilder`] makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub(crate) elements: Vec<Element>,
    /// When a `//` comment that does not fit may be cut, the markers that turn formatting off and
    /// on. None is cut where a part of it would be one.
    pub(crate) cut_comments: Option<Vec<String>>,
}

/// A container that is open.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own about the container, and any of them go together"
)]
struct Open {
    /// The index of its element.
    element: usize,
    /// The flat position where it starts.
    start: u64,
    /// Whether it holds a break that is always made.
    forced: bool,
    /// For a group, the flat position of the first break that is always made in what hangs from its line.
    stop: Option<u64>,
    /// For what hangs from the line of a group, whether a break in it leaves that group flat.
    spares_group: bool,
    /// Whether it holds a comment of several lines, for rows one that counts.
    has_long_comment: bool,
    /// Whether a space is the first that has a width in it.
    starts_with_space: bool,
    /// Which open container is the fill that a line element here separates items of: this one, or
    /// the one that holds this one through nothing but indents and rewrites.
    fill: Option<usize>,
    /// For a fill, its item that is open, if a separator is before it.
    item: Option<Item>,
}

/// What a pass from the end has to know of a container, when that is anything.
#[derive(Debug)]
struct EndNote {
    /// The index of the container's end.
    end: usize,
    /// For a fill, the index of its last separator, and whether the item after it ends in a space.
    /// What follows the fill is on the line of its last item.
    separator: Option<(usize, bool)>,
    /// Whether the container ends in a space, which is only there when text follows on the line.
    ends_in_space: bool,
    /// Whether the line of a group ends in what hangs from it, so that nothing follows it there.
    is_stopped: bool,
}

/// An item of a fill, and the separator before it.
#[derive(Debug)]
struct Item {
    /// The index of the separator's element.
    separator: usize,
    /// The flat position after the separator.
    start: u64,
    /// The flat position of the first break in it that is always made.
    stop: Option<u64>,
}

/// A row that a container of rows holds.
#[derive(Debug)]
struct Row {
    /// The index of the container's element.
    rows: usize,
    /// The index of the row's group.
    group: usize,
    /// The width of what is before the row on its line.
    before: u64,
}

/// Builds a [`Document`] from the first token of a file to the last.
///
/// Each token is added by its index, with the whitespace that the layout wants between it and the
/// next, inside the containers that decide which lines break. Whitespace in the file is not added,
/// unless it is written as a Unicode escape. A builder never fails on the way: a mistake is kept,
/// and [`finish`](Self::finish) gives it.
///
/// Whitespace that meets is merged. Two line breaks are one, a blank line beside a line break is a
/// blank line, and a space beside a line break is nothing.
#[derive(Debug)]
pub struct DocumentBuilder<'t, T: ?Sized> {
    tokens: &'t T,
    count: Count<'t, T>,
    elements: Vec<Element>,
    open: Vec<Open>,
    /// The width of all that was added, as if it were on one line.
    position: u64,
    /// The position after the last break that is always made, or where the last rows start.
    line_start: u64,
    /// The position after the last text. A space after it prints nothing at the end of a line.
    text_end: u64,
    /// Whether a space here would print nothing: it is after another, or at the start of a line.
    after_space: bool,
    /// Whether the line has to break before the next text, because it ends in a line comment.
    owes_break: bool,
    /// Whether the containers that start now start in a region that is copied, before its end.
    is_in_region: bool,
    /// The line comment that ends the line so far, until what ends it is added.
    line_comment: Option<u32>,
    end_notes: Vec<EndNote>,
    rows: Vec<Row>,
}

impl<'t, T: Tokens + ?Sized> DocumentBuilder<'t, T> {
    /// A builder of the layout of the file that has these tokens.
    pub fn new(tokens: &'t T) -> Self {
        Self {
            tokens,
            count: Count::new(tokens),
            elements: Vec::new(),
            open: Vec::new(),
            position: 0,
            line_start: 0,
            text_end: 0,
            after_space: true,
            owes_break: false,
            is_in_region: false,
            line_comment: None,
            end_notes: Vec::new(),
            rows: Vec::new(),
        }
    }

    /// Adds a token: a word, a literal, a sign, a comment, or whitespace that is written as a
    /// Unicode escape.
    ///
    /// A block comment that spans lines is moved as a whole. Any other token that does is copied as
    /// it stands. Whitespace at the end of a line comment is left off.
    ///
    /// The three tokens of a `non-sealed` are added right after each other. With whitespace between
    /// them, they are no modifier.
    pub fn token(&mut self, token: u32) {
        let before = token.checked_sub(1);
        if is_later_part(self.tokens, token)
            && !matches!(self.elements.last(), Some(Element::Token { token, .. }) if Some(*token) == before)
        {
            self.count.mistake(InternalError::TokenOutOfPlace { token });
        }
        self.count.add_token(token);
        if role(self.tokens, token) == Role::Escaped {
            return self.escaped(token);
        }
        let kind = self.tokens.kind(token);
        let text = token_text(self.tokens, token);
        if text.contains(['\r', '\n']) {
            let copy = match kind {
                Some(SyntaxKind::BlockComment | SyntaxKind::DocComment) => CopyKind::Comment,
                _ => CopyKind::AsWritten,
            };
            return self.copied(token..token.saturating_add(1), copy);
        }
        self.token_text(token, self.without_end(token));
        if is_line_comment(kind) {
            self.end_in_line_comment(token);
        }
    }

    /// Adds a line comment that documents nothing. No whitespace at the end of it says anything.
    pub(crate) fn plain_comment(&mut self, token: u32) {
        self.count.add_token(token);
        self.token_text(token, plain_comment_text(self.tokens, token));
        self.end_in_line_comment(token);
    }

    /// Adds a token that is written as `text`, which it starts with.
    fn token_text(&mut self, token: u32, text: &str) {
        let width = narrow(text_width(text) as u64);
        self.text(
            width,
            Element::Token {
                token,
                len: narrow(text.len() as u64),
                width,
            },
        );
    }

    /// The text of a token, for a line comment without the whitespace at its end.
    fn without_end(&self, token: u32) -> &'t str {
        if is_line_comment(self.tokens.kind(token)) {
            line_comment_text(self.tokens, token)
        } else {
            token_text(self.tokens, token)
        }
    }

    /// Whether the line comment `token` is ended by a line terminator that is an escape.
    fn is_ended_by_an_escape(&self, token: u32) -> bool {
        role(self.tokens, token.saturating_add(1)) == Role::Escaped
    }

    /// Notes that the line so far ends in the line comment `token`, so that it has to break.
    fn end_in_line_comment(&mut self, token: u32) {
        self.owes_break = true;
        self.line_comment = Some(token);
    }

    /// Adds whitespace that is written as an escape.
    ///
    /// After a line comment, the line terminator that ends it is written on its line. Anything else
    /// would be read as more of the comment, so the line breaks before it.
    fn escaped(&mut self, token: u32) {
        if let Some(comment) = self.line_comment.take()
            && !(comment.checked_add(1) == Some(token) && self.is_ended_by_an_escape(comment))
        {
            self.pay_break();
        }
        self.elements.push(Element::Escaped { token });
    }

    /// Adds the text from the first of `tokens` to the last as it stands in the file, whatever is
    /// between them. The range is of indexes. It starts and ends with a token that is no
    /// whitespace.
    pub fn copy(&mut self, tokens: Range<u32>) {
        for end in [tokens.start, tokens.end] {
            if is_later_part(self.tokens, end) {
                let token = tokens.start;
                self.count.mistake(InternalError::TokenOutOfPlace { token });
            }
        }
        if self.count.add_range(tokens.clone()) {
            self.copied(tokens, CopyKind::AsWritten);
        }
    }

    /// Adds a region in which formatting is turned off, as [`copy`](Self::copy) adds text, but that its
    /// lines break no group. When it goes to the end of the file, it holds the whitespace there as well,
    /// and nothing is written after it.
    pub fn copy_region(&mut self, tokens: Range<u32>) {
        if tokens.end < self.tokens.count() {
            if self.count.add_range(tokens.clone()) {
                self.copied(tokens, CopyKind::Region);
            }
            return;
        }
        let is_text = |token: &u32| role(self.tokens, *token) == Role::Text;
        let last = tokens.clone().rfind(is_text).unwrap_or(tokens.start);
        let end = last.saturating_add(1);
        if self.count.add_range(tokens.start..end) {
            for token in end..tokens.end {
                if role(self.tokens, token) == Role::Escaped {
                    self.count.add_token(token);
                }
            }
            self.copied(tokens, CopyKind::ToEnd);
        }
    }

    /// Adds tokens that are counted already, as text that is copied.
    fn copied(&mut self, tokens: Range<u32>, kind: CopyKind) {
        let last = tokens.end.saturating_sub(1);
        // A range that is not there has been counted as a mistake.
        let Some(range) = self.range(&tokens) else {
            return;
        };
        let text = self.tokens.text();
        let lines = lines(text, range);
        // A comment is laid out as if it were on one line, so that nothing around it changes when its
        // lines move. So is a region, of which only the marker is known to be where its groups are.
        let breaks = lines.len() > 1 && kind == CopyKind::AsWritten;
        let first = lines
            .first()
            .and_then(|line| text.as_str().get(line.to_usize()));
        let mut first = first.unwrap_or_default();
        if lines.len() > 1 && kind == CopyKind::Comment {
            first = trim_end(first);
        }
        let width = narrow(text_width(first) as u64);
        self.text(
            width,
            Element::Copied {
                tokens,
                kind,
                width,
                breaks,
            },
        );
        if breaks {
            self.force_break();
        } else if lines.len() > 1 {
            self.mark_long_comment();
        }
        if is_line_comment(self.tokens.kind(last)) {
            self.end_in_line_comment(last);
        }
    }

    /// The bytes from the first of some tokens to the last.
    fn range(&self, tokens: &Range<u32>) -> Option<TextRange> {
        let first = self.tokens.range(tokens.start)?;
        let last = self.tokens.range(tokens.end.checked_sub(1)?)?;
        TextRange::new(first.start(), last.end())
    }

    /// Adds text that is not in the file. Only a rewrite that makes text may hold it.
    pub fn made(&mut self, text: MadeText) {
        let Some(last) = self.count.add_made(&text) else {
            return;
        };
        let width = narrow(text_width(text.as_str()) as u64);
        let is_line_comment = text.as_str().starts_with("//");
        self.text(width, Element::Made { text, width });
        if is_line_comment {
            self.end_in_line_comment(last);
        }
    }

    /// Adds a documentation comment that is filled. Only the rewrite that lays one out may hold it.
    ///
    /// Its lines break no group, as those of a comment that is copied do not.
    pub(crate) fn filled(&mut self, comment: Draft) {
        let Some(last) = self.count.add_filled(RewriteKind::DocComment) else {
            return;
        };
        let is_markdown = comment.filled().is_markdown();
        self.text(FILLED_WIDTH, Element::Filled(Box::new(comment)));
        if is_markdown {
            self.end_in_line_comment(last);
        }
    }

    /// Adds string literals that the printer can cut again. Only the rewrite that does that may hold them.
    pub(crate) fn strings(&mut self, strings: Strings) {
        if self.count.add_filled(RewriteKind::Strings).is_some() {
            let strings = Box::new(strings);
            self.text(
                narrow(strings.width()),
                Element::Strings { strings, after: 0 },
            );
        }
    }

    /// Adds a text block whose content the printer moves. Only the rewrite that does that may hold it.
    pub(crate) fn text_block(&mut self, block: TextBlock) {
        if self.count.add_filled(RewriteKind::TextBlock).is_some() {
            self.text(TEXT_BLOCK_WIDTH, Element::TextBlock(Box::new(block)));
            self.force_break();
        }
    }

    /// Adds an element that is text.
    fn text(&mut self, width: u32, element: Element) {
        self.pay_break();
        self.position += u64::from(width);
        self.text_end = self.position;
        self.after_space = false;
        self.elements.push(element);
    }

    /// Breaks the line if it ends in a line comment.
    fn pay_break(&mut self) {
        if self.owes_break {
            self.hard_line();
        }
    }

    /// Says whether the containers that start from here on start in a region that was copied. A break that
    /// the region owes is not made in front of those.
    pub fn set_in_region(&mut self, is_in_region: bool) {
        self.is_in_region = is_in_region;
    }

    /// Whether the line ends in a line comment, so that it breaks before the next text.
    pub(crate) fn owes_break(&self) -> bool {
        self.owes_break
    }

    /// Adds one space.
    pub fn space(&mut self) {
        if !self.after_space && !self.owes_break {
            self.flat_space();
            self.elements.push(Element::Space);
        }
    }

    /// Counts a space, unless one is there already.
    fn flat_space(&mut self) {
        if !self.after_space {
            // Each container is marked once, because no other space is at its start.
            let position = self.position;
            let starts_here = self.open.iter_mut().rev();
            for open in starts_here.take_while(|open| open.start == position) {
                open.starts_with_space = true;
            }
            self.position += 1;
            self.after_space = true;
        }
    }

    /// Adds a space that becomes a line break when the innermost group is broken, or in a fill,
    /// when the item after it does not fit.
    pub fn line(&mut self) {
        self.line_or_separator(false);
    }

    /// Adds a place that becomes a line break when the innermost group is broken, or in a fill,
    /// when the item after it does not fit.
    pub fn soft_line(&mut self) {
        self.line_or_separator(true);
    }

    fn line_or_separator(&mut self, soft: bool) {
        let fill = self.open.last().and_then(|open| open.fill);
        if let Some(fill) = fill {
            self.end_item(fill);
        }
        if self.owes_break {
            return self.hard_line();
        }
        if !soft {
            self.flat_space();
        }
        if let Some(fill) = fill.and_then(|fill| self.open.get_mut(fill)) {
            fill.item = Some(Item {
                separator: self.elements.len(),
                start: self.position,
                stop: None,
            });
            self.elements.push(Element::Separator { soft, next: 0 });
        } else if soft {
            self.elements.push(Element::SoftLine);
        } else {
            self.elements.push(Element::Line);
        }
    }

    /// Ends the open item of a fill, and gives the separator before it the item's width. Returns
    /// that separator's index and whether the item ends in a space, unless a break in the item ends
    /// its line.
    fn end_item(&mut self, fill: usize) -> Option<(usize, bool)> {
        let item = self.open.get_mut(fill)?.item.take()?;
        let width = item
            .stop
            .unwrap_or(self.text_end)
            .saturating_sub(item.start);
        if let Some(Element::Separator { next, .. }) = self.elements.get_mut(item.separator) {
            *next = narrow(width);
        }
        let ends_in_space = self.position > self.text_end.max(item.start);
        item.stop
            .is_none()
            .then_some((item.separator, ends_in_space))
    }

    /// Adds a line break. The groups around it are broken.
    pub fn hard_line(&mut self) {
        self.break_line(Element::HardLine);
    }

    /// Adds a line break and an empty line. The groups around it are broken.
    pub fn blank_line(&mut self) {
        self.break_line(Element::BlankLine);
    }

    /// Adds a line break, and an empty line when `group` is broken. The groups around it are broken.
    pub fn empty_line_if_broken(&mut self, GroupId(group): GroupId) {
        self.hard_line();
        self.elements
            .push(Element::EmptyLineIfBroken { group: Some(group) });
    }

    /// Adds a line break, and an empty line when `group`, which is before, is not broken.
    pub fn empty_line_if_flat(&mut self, GroupId(group): GroupId) {
        self.hard_line();
        self.elements.push(Element::EmptyLineIfFlat { group });
    }

    /// Does the same for a group that is not started yet, which
    /// [`set_group`](Self::set_group) gives.
    pub fn empty_line_if_next_broken(&mut self) -> EmptyLineId {
        self.hard_line();
        self.elements
            .push(Element::EmptyLineIfBroken { group: None });
        EmptyLineId(self.elements.len() - 1)
    }

    /// Says which group an empty line goes with.
    pub fn set_group(&mut self, EmptyLineId(line): EmptyLineId, GroupId(index): GroupId) {
        if let Some(Element::EmptyLineIfBroken { group }) = self.elements.get_mut(line) {
            *group = Some(index);
        }
    }

    fn break_line(&mut self, element: Element) {
        self.force_break();
        self.owes_break = false;
        self.line_comment = None;
        self.after_space = true;
        self.line_start = self.position;
        self.elements.push(element);
    }

    /// Marks the open containers at a break that is always made.
    ///
    /// The marks go outward and stop at a container that has one, because what is around it was
    /// marked with it. So each container is marked once, however deep they are.
    ///
    /// The item that ends here is not always marked with its fill: an indent in the fill can have
    /// its mark from an item before this one. So each container on the way marks the item that is
    /// open in the fill that its own line elements belong to.
    ///
    /// From what hangs from the line of a group, the marks skip that group and what is between when the
    /// first line of that has ended. They skip rows when the break is in none of them.
    fn force_break(&mut self) {
        let mut is_spared = false;
        let mut is_in_group = false;
        for index in (0..self.open.len()).rev() {
            #[cfg(test)]
            crate::work::add(1);
            let Some(open) = self.open.get_mut(index) else {
                continue;
            };
            let element = self.elements.get(open.element);
            let is_between_rows = !is_in_group && matches!(element, Some(Element::Rows { .. }));
            is_in_group |= matches!(element, Some(Element::Group { .. }));
            let was_forced = if is_between_rows {
                false
            } else if is_spared {
                if matches!(element, Some(Element::Group { .. })) {
                    open.stop.get_or_insert(self.text_end);
                    is_spared = false;
                }
                false
            } else {
                is_spared = open.spares_group;
                mem::replace(&mut open.forced, true)
            };
            let fill = open.fill.and_then(|fill| self.open.get_mut(fill));
            if let Some(item) = fill.and_then(|fill| fill.item.as_mut()) {
                item.stop.get_or_insert(self.text_end);
            }
            if was_forced {
                break;
            }
        }
    }

    /// Marks the open containers at a comment of several lines, and no rows when it is in none of them. As
    /// in [`force_break`](Self::force_break), each container is marked once.
    fn mark_long_comment(&mut self) {
        let mut is_in_group = false;
        for open in self.open.iter_mut().rev() {
            #[cfg(test)]
            crate::work::add(1);
            let element = self.elements.get(open.element);
            if !is_in_group && matches!(element, Some(Element::Rows { .. })) {
                continue;
            }
            is_in_group |= matches!(element, Some(Element::Group { .. }));
            if mem::replace(&mut open.has_long_comment, true) {
                break;
            }
        }
    }

    /// Breaks the groups around this place, as a line break here that is always made would.
    pub fn break_groups(&mut self) {
        self.force_break();
    }

    /// Breaks the groups around this place when the innermost container has a comment of several lines so
    /// far, as rows with one are broken.
    pub fn break_at_long_comment(&mut self) {
        if self.open.last().is_some_and(|open| open.has_long_comment) {
            self.force_break();
        }
    }

    /// Starts a group. Its contents are on one line if they fit there, with what follows them up to
    /// the next place where a line can break. Otherwise each line element right in it breaks.
    pub fn start_group(&mut self) -> GroupId {
        self.group_with(None)
    }

    /// Starts a group that is broken when another, which started before it, is, and also when its
    /// contents do not fit. In a flat group it is flat.
    pub fn start_group_breaking_with(&mut self, GroupId(group): GroupId) -> GroupId {
        self.group_with(Some(group))
    }

    fn group_with(&mut self, with: Option<u32>) -> GroupId {
        let element = Element::Group {
            width: 0,
            forced: false,
            starts_with_space: false,
            with,
            hanging: None,
        };
        GroupId(narrow(self.start(element, |_, _| None) as u64))
    }

    /// Starts rows, which are on lines of their own. Each is added in a group that
    /// [`start_row`](Self::start_row) starts, with a line break that is always made between two. When one
    /// of them does not fit on its line, or holds a break that is always made, all of the groups are
    /// broken.
    pub fn start_rows(&mut self) -> GroupId {
        let element = Element::Rows {
            width: 0,
            forced: false,
        };
        let rows = self.start(element, |_, _| None);
        self.line_start = self.position;
        GroupId(narrow(rows as u64))
    }

    /// Starts one of these rows, right in them.
    pub fn start_row(&mut self, rows: GroupId) {
        let before = self.position.saturating_sub(self.line_start);
        let GroupId(group) = self.start_group_breaking_with(rows);
        self.rows.push(Row {
            rows: rows.0 as usize,
            group: group as usize,
            before,
        });
    }

    /// Starts what hangs from the line of the innermost group, whose last item it is: that group can stay
    /// flat when this goes on over more lines after [`end_first_line`](Self::end_first_line). With
    /// `from_line`, those are indented from the line that this starts on.
    pub fn start_hanging(&mut self, from_line: bool) {
        if !self.is_in_region {
            self.pay_break();
        }
        let index = narrow(self.elements.len() as u64);
        if let Some((group, _)) = self.group_around(self.open.len())
            && let Some(Element::Group { hanging, .. }) = self.elements.get_mut(group)
        {
            *hanging = Some(index);
        }
        let element = Element::Hanging {
            from_line,
            first: None,
            whole: 0,
        };
        self.start(element, |_, _| None);
    }

    /// Says that the first line of what hangs ends here. Only a break that is always made after this
    /// place leaves the group around it flat. It is nothing when neither the innermost container nor the
    /// one around that is what hangs.
    ///
    /// When it is the one around, that group also stays flat when what hangs fits neither on its line
    /// nor on a line of its own, at a continuation.
    pub fn end_first_line(&mut self) {
        let all = self.open.len();
        for place in (all.saturating_sub(2)..all).rev() {
            let Some(open) = self.open.get_mut(place) else {
                return;
            };
            let hanging = open.element;
            if !matches!(self.elements.get(hanging), Some(Element::Hanging { .. })) {
                continue;
            }
            open.spares_group = !open.forced;
            if place + 1 < all
                && let Some((_, start)) = self.group_around(place)
                && let Some(Element::Hanging { first, .. }) = self.elements.get_mut(hanging)
            {
                *first = Some(narrow(self.text_end.saturating_sub(start)));
            }
            return;
        }
    }

    /// The innermost of the first `len` open containers that is a group: the index of its element, and
    /// where it starts.
    fn group_around(&self, len: usize) -> Option<(usize, u64)> {
        let mut around = self.open.iter().take(len).rev();
        // Nothing but an indent is between what hangs and its group.
        around.find_map(|open| {
            let element = self.elements.get(open.element);
            matches!(element, Some(Element::Group { .. })).then_some((open.element, open.start))
        })
    }

    /// Starts an indent. A line that starts inside it is indented by one more step of its kind.
    pub fn start_indent(&mut self, kind: IndentKind) {
        self.start(Element::Indent(kind), |around, _| around);
    }

    /// Starts an indent that is a continuation when a group that started before it is broken, and
    /// nothing when that is flat.
    pub fn start_indent_if_broken(&mut self, GroupId(group): GroupId) {
        self.start(Element::IndentIfBroken { group }, |around, _| around);
    }

    /// Starts a fill: items, with a line element between each two. Each of those breaks only when
    /// the item after it does not fit on the line.
    ///
    /// A line element belongs to the fill also when it is in an indent in it, so that the lines
    /// after the first can be indented, or in a rewrite.
    pub fn start_fill(&mut self) {
        self.start(Element::Fill, |_, fill| Some(fill));
    }

    /// Starts what a rewrite puts in the place of a range of tokens, which starts and ends with one
    /// that is no whitespace. Until its end, tokens are added as that kind of rewrite allows.
    pub fn start_rewrite(&mut self, kind: RewriteKind, tokens: Range<u32>) {
        // A range that is not there is counted as a mistake.
        let range = self.range(&tokens).unwrap_or_default();
        // Whitespace that ends a line comment is not a part of it.
        let last = tokens.end.saturating_sub(1);
        let len = token_text(self.tokens, last).len() - self.without_end(last).len();
        let end = range.to_usize().end.saturating_sub(len);
        let end = Offset::from_usize(end).unwrap_or(range.end());
        let range = TextRange::new(range.start(), end).unwrap_or(range);
        self.count.start_rewrite(kind, tokens);
        self.start(Element::Rewrite { kind, range }, |around, _| around);
    }

    /// Starts a container. `fill` gives the fill for line elements right in it, from the one for
    /// those around it and the index that the new container has. Gives the index of the element.
    ///
    /// A break that is owed is made first, so that it is not in the container.
    fn start(
        &mut self,
        element: Element,
        fill: fn(Option<usize>, usize) -> Option<usize>,
    ) -> usize {
        if !self.is_in_region {
            self.pay_break();
        }
        let index = self.elements.len();
        let around = self.open.last().and_then(|open| open.fill);
        self.open.push(Open {
            element: index,
            start: self.position,
            forced: false,
            stop: None,
            spares_group: false,
            has_long_comment: false,
            starts_with_space: false,
            fill: fill(around, self.open.len()),
            item: None,
        });
        self.elements.push(element);
        index
    }

    /// Ends the innermost container.
    pub fn end(&mut self) {
        let last = self.open.len().wrapping_sub(1);
        let separator = self.end_item(last);
        let Some(open) = self.open.pop() else {
            return self.count.mistake(InternalError::Unbalanced);
        };
        match self.elements.get_mut(open.element) {
            Some(Element::Group {
                width,
                forced,
                starts_with_space,
                ..
            }) => {
                *starts_with_space = open.starts_with_space;
                let end = open.stop.unwrap_or(self.text_end);
                *width = narrow(end.saturating_sub(open.start));
                *forced = open.forced;
            }
            Some(Element::Rows { forced, .. }) => {
                *forced = open.forced || open.has_long_comment;
            }
            Some(Element::Hanging { whole, .. }) => {
                *whole = if open.forced {
                    u32::MAX
                } else {
                    narrow(self.text_end.saturating_sub(open.start))
                };
            }
            Some(Element::Rewrite { .. }) => self.count.end_rewrite(),
            _ => {}
        }
        let ends_in_space = self.position > self.text_end.max(open.start);
        let is_stopped = open.stop.is_some();
        if separator.is_some() || ends_in_space || is_stopped {
            self.end_notes.push(EndNote {
                end: self.elements.len(),
                separator,
                ends_in_space,
                is_stopped,
            });
        }
        self.elements.push(Element::End);
    }

    /// The document, when every token was added as it should be and every container was ended.
    ///
    /// # Errors
    ///
    /// Gives the first mistake that was made. Such a document is never printed.
    pub fn finish(mut self) -> Result<Document, InternalError> {
        if !self.open.is_empty() {
            self.count.mistake(InternalError::Unbalanced);
        }
        self.count.finish()?;
        add_what_follows(self.tokens, &mut self.elements, self.end_notes);
        for row in self.rows {
            if let Some(Element::Group { width, .. }) = self.elements.get(row.group) {
                let line = narrow(row.before + u64::from(*width));
                if let Some(Element::Rows { width, .. }) = self.elements.get_mut(row.rows) {
                    *width = line.max(*width);
                }
            }
        }
        Ok(Document {
            elements: self.elements,
            cut_comments: None,
        })
    }
}

/// Adds to the width of each group what follows it on its line, up to the next place where the line
/// can break, and the same to the width of the last item of each fill, in one pass from the end.
fn add_what_follows(
    tokens: &(impl Tokens + ?Sized),
    elements: &mut [Element],
    mut end_notes: Vec<EndNote>,
) {
    // The width from here to the next line element.
    let mut follows: u64 = 0;
    // The same, up to the first comment.
    let mut code_follows: u64 = 0;
    // Whether that starts with a space.
    let mut is_space_next = false;
    // For each container that this pass is in, what follows its end.
    let mut after_ends = Vec::new();
    for index in (0..elements.len()).rev() {
        #[cfg(test)]
        crate::work::add(1);
        let note = end_notes.pop_if(|note| note.end == index);
        // What is on the line after a container's last text, when text follows the container there.
        let after = |ends_in_space| follows + u64::from(ends_in_space && follows > 0);
        let after_end = match &note {
            Some(note) if note.is_stopped => 0,
            _ => after(note.as_ref().is_some_and(|note| note.ends_in_space)),
        };
        if let Some((separator, ends_in_space)) = note.and_then(|note| note.separator)
            && let Some(Element::Separator { next, .. }) = elements.get_mut(separator)
        {
            *next = narrow(u64::from(*next) + after(ends_in_space));
        }
        let Some(element) = elements.get_mut(index) else {
            continue;
        };
        match element {
            Element::Token { width, .. } | Element::Made { width, .. } => {
                follows += u64::from(*width);
                code_follows += u64::from(*width);
                is_space_next = false;
            }
            Element::Filled(_) => {
                follows += u64::from(FILLED_WIDTH);
                is_space_next = false;
            }
            Element::Strings { strings, after } => {
                *after = narrow(code_follows);
                // A line can break at the first place to cut at, where it may be broken already.
                let first = strings.width_to_a_cut();
                follows = first.unwrap_or_else(|| strings.width() + follows);
                code_follows = follows;
                is_space_next = false;
            }
            Element::TextBlock(_) => {
                follows = u64::from(TEXT_BLOCK_WIDTH);
                code_follows = follows;
                is_space_next = false;
            }
            Element::Copied { width, breaks, .. } => {
                follows = u64::from(*width) + if *breaks { 0 } else { follows };
                code_follows = follows;
                is_space_next = false;
            }
            // A space before a line break prints nothing.
            Element::Space => {
                follows += u64::from(follows > 0);
                code_follows += u64::from(code_follows > 0);
                is_space_next = true;
            }
            Element::Line
            | Element::SoftLine
            | Element::HardLine
            | Element::BlankLine
            | Element::EmptyLineIfBroken { .. }
            | Element::EmptyLineIfFlat { .. }
            | Element::Separator { .. } => {
                follows = 0;
                code_follows = 0;
                is_space_next = false;
            }
            Element::End => after_ends.push((after_end, is_space_next)),
            Element::Group {
                width,
                starts_with_space,
                ..
            } => {
                let (after_end, is_space_after) = after_ends.pop().unwrap_or_default();
                *starts_with_space |= *width == 0 && is_space_after;
                *width = narrow(u64::from(*width) + after_end);
            }
            Element::Hanging { whole, .. } => {
                let (after_end, _) = after_ends.pop().unwrap_or_default();
                *whole = narrow(u64::from(*whole) + after_end);
            }
            Element::Indent(_)
            | Element::IndentIfBroken { .. }
            | Element::Fill
            | Element::Rows { .. }
            | Element::Rewrite { .. } => {
                after_ends.pop();
            }
            Element::Escaped { .. } => {}
        }
        if is_comment_element(tokens, element) {
            code_follows = 0;
        }
    }
}

/// Whether an element is a comment or starts with one.
fn is_comment_element(tokens: &(impl Tokens + ?Sized), element: &Element) -> bool {
    match element {
        Element::Token { token, .. } => tokens.kind(*token).is_some_and(is_comment),
        Element::Made { text, .. } => text.as_str().starts_with('/'),
        // A region starts with its marker.
        Element::Copied { kind, .. } => *kind != CopyKind::AsWritten,
        Element::Filled(_) => true,
        _ => false,
    }
}

/// A width as an element holds it.
fn narrow(width: u64) -> u32 {
    u32::try_from(width).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
