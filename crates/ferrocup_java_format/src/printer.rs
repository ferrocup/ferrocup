//! The printer: from a document to text.

use std::fmt;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::SyntaxKind;
use ferrocup_text::{Offset, TextRange, text_width};

use crate::doc_comments::Draft;
use crate::document::{CopyKind, Document, Element, FILLED_WIDTH, IndentKind, TEXT_BLOCK_WIDTH};
use crate::edits::{Piece, Printed};
use crate::lines::{escape_at_end, lines};
use crate::strings::{Strings, width_of};
use crate::text_blocks::TextBlock;
use crate::tokens::{
    Role, Tokens, is_comment, is_line_comment, role, token_text, trim_end, trim_start,
};

/// The options that the printer reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrintOptions {
    /// The columns of the indent of a block. A continuation line is indented by twice as many.
    pub indent_width: u8,
    /// The longest line, in the unit that [`text_width`] counts.
    pub line_width: u16,
    /// What ends each line: a line feed, a carriage return, or both, the carriage return first.
    pub line_ending: &'static str,
}

impl From<&FormatterSettings> for PrintOptions {
    fn from(settings: &FormatterSettings) -> Self {
        Self {
            indent_width: settings.indent_width,
            line_width: settings.line_width,
            line_ending: settings.line_ending.as_str(),
        }
    }
}

/// The result would have more bytes than a `u32` can count. Nothing is formatted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLarge;

impl fmt::Display for TooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the formatted text is too large")
    }
}

impl std::error::Error for TooLarge {}

/// Prints `document`, which was built from `tokens`.
///
/// Lines are broken where the document lets them, so that none is longer than the longest line. One
/// that has no such place stays too long. A text that is not empty ends in one line ending.
///
/// # Errors
///
/// Refuses a result that is too large.
pub fn print(
    document: &Document,
    tokens: &(impl Tokens + ?Sized),
    options: PrintOptions,
) -> Result<Printed, TooLarge> {
    print_up_to(document, tokens, options, u32::MAX as usize)
}

/// Prints a document whose text has no more bytes than `most_bytes`.
fn print_up_to(
    document: &Document,
    tokens: &(impl Tokens + ?Sized),
    options: PrintOptions,
    most_bytes: usize,
) -> Result<Printed, TooLarge> {
    let mut printer = Printer {
        tokens,
        options,
        most_bytes,
        output: String::new(),
        ends_in_cr: false,
        column: 0,
        ahead: 0,
        breaks: 0,
        break_indent: 0,
        line_indent: 0,
        line_breaks: 0,
        space: false,
        is_at_end: false,
        place: Place::FileStart,
        last: None,
        rewrites: Vec::new(),
        piece_start: None,
        pieces: Vec::new(),
        shorter: Vec::new(),
        refused: Vec::new(),
        markers: document.cut_comments.as_deref(),
    };
    printer.document(document)?;
    let mut result = Printed::new(printer.output, printer.pieces);
    result.shorter = printer.shorter;
    result.refused = printer.refused;
    Ok(result)
}

/// Which text the last line has. Whitespace that is an escape is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// None, and no line before it has any.
    FileStart,
    /// None yet.
    LineStart,
    Text,
}

/// What the printer knows of a container that is open.
#[derive(Clone, Copy, Debug, Default)]
struct Frame {
    /// Whether it is on one line, so that no line in it breaks.
    flat: bool,
    /// The columns that a line starting in it is indented by.
    indent: u32,
    is_rewrite: bool,
}

/// The last text that was written.
#[derive(Clone, Copy, Debug)]
struct Last {
    /// Where it ends in the file, unless it is not from there.
    end: Option<Offset>,
    tail: Tail,
}

/// How the last text ends.
#[derive(Clone, Copy, Debug)]
enum Tail {
    /// In whitespace, which is written as an escape.
    Whitespace,
    /// In a line comment. `end` is where that ends in the file, if it is known.
    LineComment { end: Option<Offset> },
    /// In the `*/` of a comment.
    BlockComment,
    /// In this character, or in an escape, which can be any. `number` says whether the text starts
    /// as a number does.
    Text { last: Option<char>, number: bool },
}

#[derive(Debug)]
struct Printer<'t, T: ?Sized> {
    tokens: &'t T,
    /// The markers that turn formatting off and on, when a `//` comment may be cut.
    markers: Option<&'t [String]>,
    options: PrintOptions,
    most_bytes: usize,
    output: String,
    /// Whether the output ends in a carriage return, as a byte or as an escape.
    ends_in_cr: bool,
    /// The column after the last text.
    column: u64,
    /// How much further the column would be if each comment on the line were on one line. The widths of
    /// the groups count them so.
    ahead: u64,
    /// The line breaks to write before the next text, and the indent of the line after them.
    breaks: u8,
    break_indent: u32,
    /// The indent of the last line that was started or copied.
    line_indent: u32,
    /// How many line breaks are right before the last line.
    line_breaks: u8,
    /// Whether a space is to be written before the next text. With a line break it is not.
    space: bool,
    /// Whether the end of the file was copied, so that the result ends as the file does.
    is_at_end: bool,
    place: Place,
    /// The last text or escape, or `None` when nothing is written.
    last: Option<Last>,
    /// What each rewrite that is open replaces.
    rewrites: Vec<TextRange>,
    /// Where the output of the piece that is being written starts, once it has any. All of a
    /// rewrite, and of what is in it, is one piece.
    piece_start: Option<usize>,
    /// The pieces that were written.
    pieces: Vec<Piece>,
    /// The strings that take less room on one line than before, by the token of the first.
    shorter: Vec<(u32, Vec<String>)>,
    /// Where the documentation comments start whose layouts would change the file and do not read back.
    refused: Vec<Offset>,
}

/// Whether the group whose element has the index `group` is broken, by what is known of each element.
fn is_broken(broken: &[bool], group: u32) -> bool {
    let group = usize::try_from(group).ok();
    let is_broken = group.and_then(|group| broken.get(group));
    is_broken.is_some_and(|&is_broken| is_broken)
}

impl<T: Tokens + ?Sized> Printer<'_, T> {
    fn document(&mut self, document: &Document) -> Result<(), TooLarge> {
        let elements = &document.elements;
        let mut top = Frame::default();
        let mut around = Vec::new();
        // For each element, whether it is a group, or rows, that is broken.
        let mut broken = vec![false; elements.len()];
        for (index, element) in elements.iter().enumerate() {
            #[cfg(test)]
            crate::work::add(1);
            match element {
                Element::Token { token, len, width } => {
                    self.token(*token, *len, *width, top.indent)?;
                }
                Element::Escaped { token } => self.escaped(*token, top.indent)?,
                Element::Copied { tokens, kind, .. } => {
                    self.copied(tokens.start, tokens.end, *kind, top.indent)?;
                }
                Element::Made { text, .. } => self.made(text.as_str(), top.indent)?,
                Element::Filled(comment) => self.filled(comment, top.indent)?,
                Element::TextBlock(block) => self.text_block(block, top.indent)?,
                Element::Strings { strings, after } => self.strings(strings, *after, top)?,
                Element::Space => self.ask_for_space(),
                Element::Line if top.flat => self.ask_for_space(),
                Element::SoftLine if top.flat => {}
                Element::Line | Element::SoftLine | Element::HardLine => {
                    self.break_line(1, top.indent);
                }
                Element::EmptyLineIfBroken { group } => {
                    let breaks = group.is_some_and(|group| {
                        is_broken(&broken, group) || self.breaks_later(elements, index, group, top)
                    });
                    if breaks {
                        self.break_line(2, top.indent);
                    }
                }
                Element::EmptyLineIfFlat { group } if is_broken(&broken, *group) => {}
                Element::BlankLine | Element::EmptyLineIfFlat { .. } => {
                    self.break_line(2, top.indent);
                }
                // The line breaks here already, or has just started.
                Element::Separator { .. } if self.breaks > 0 || self.place != Place::Text => {}
                Element::Separator { soft, next } => {
                    // A space is counted when it is written: before text, and not twice.
                    let is_new = !soft && !self.space && *next > 0;
                    let fits = self.fits(u64::from(*next) + u64::from(is_new));
                    self.check(fits, elements, index);
                    if !top.flat && !fits {
                        self.break_line(1, top.indent);
                    } else if !soft {
                        self.ask_for_space();
                    }
                }
                Element::Group {
                    width,
                    forced,
                    starts_with_space,
                    with,
                    hanging,
                } => {
                    // A space at the start of a line prints nothing.
                    let is_at_start = self.breaks > 0 || self.place != Place::Text;
                    let space = u64::from(*starts_with_space && is_at_start);
                    let fits = !forced && self.fits(u64::from(*width).saturating_sub(space));
                    self.check(fits, elements, index);
                    let stays =
                        fits || (!forced && self.stays(elements, *hanging, space, top.indent));
                    around.push(top);
                    top.flat |= stays && !with.is_some_and(|group| is_broken(&broken, group));
                    top.is_rewrite = false;
                    if let Some(broken) = broken.get_mut(index) {
                        *broken = !top.flat;
                    }
                }
                Element::Indent(_)
                | Element::IndentIfBroken { .. }
                | Element::Fill
                | Element::Rows { .. }
                | Element::Hanging { .. } => {
                    around.push(top);
                    top = self.inside(element, top, &broken);
                    if let Some(broken) = broken.get_mut(index) {
                        *broken = !top.flat;
                    }
                }
                Element::Rewrite { range, .. } => {
                    if self.rewrites.is_empty() {
                        self.piece_start = None;
                    }
                    self.rewrites.push(*range);
                    around.push(top);
                    top.is_rewrite = true;
                }
                Element::End => {
                    if top.is_rewrite {
                        let range = self.rewrites.pop();
                        self.end_piece(range);
                    }
                    // Every end in a document has a start.
                    top = around.pop().unwrap_or(top);
                }
            }
        }
        // A file with no text in it is one line ending, unless it is empty.
        if !self.is_at_end && !self.tokens.text().as_str().is_empty() {
            self.write(self.options.line_ending)?;
        }
        Ok(())
    }

    /// What is known in a container that is no group and no rewrite, by what is known around it.
    fn inside(&self, container: &Element, around: Frame, broken: &[bool]) -> Frame {
        let columns = |steps| u32::from(self.options.indent_width) * steps;
        let mut frame = Frame {
            is_rewrite: false,
            ..around
        };
        match container {
            Element::Indent(IndentKind::Block) => {
                frame.indent = frame.indent.saturating_add(columns(1));
            }
            Element::IndentIfBroken { group } if !is_broken(broken, *group) => {}
            Element::Indent(_) | Element::IndentIfBroken { .. } => {
                frame.indent = frame.indent.saturating_add(columns(2));
            }
            // Each row starts at the column that the first line of them does.
            Element::Rows { width, forced } => {
                frame.flat |= !forced && self.fits(u64::from(*width));
            }
            Element::Hanging { from_line, .. } => {
                frame.flat = false;
                let line = if self.breaks > 0 {
                    self.break_indent
                } else {
                    self.line_indent
                };
                frame.indent = if *from_line {
                    line
                } else {
                    frame.indent.min(line.saturating_add(columns(2)))
                };
            }
            _ => {}
        }
        frame
    }

    /// Checks whether the element at `index` fits against a slow count of its own, in the tests.
    #[cfg(not(test))]
    #[expect(clippy::unused_self, reason = "the one for the tests needs it")]
    fn check(&self, _: bool, _: &[Element], _: usize) {}

    /// Whether `width` more fits on the line, after what is to be written before it.
    fn fits(&self, width: u64) -> bool {
        let column = if self.place == Place::FileStart {
            0
        } else if self.breaks > 0 {
            u64::from(self.break_indent)
        } else {
            // The space is only written before text.
            self.column + self.ahead + u64::from(self.space && width > 0)
        };
        column + width <= u64::from(self.options.line_width)
    }

    /// Whether a group that does not fit is flat all the same, because of the item with the index
    /// `hanging` in it. `space` is the width that the group has only after text, and `indent` that of the
    /// lines around it.
    fn stays(&self, elements: &[Element], hanging: Option<u32>, space: u64, indent: u32) -> bool {
        let hanging = hanging.and_then(|hanging| usize::try_from(hanging).ok());
        match hanging.and_then(|hanging| elements.get(hanging)) {
            Some(Element::Hanging {
                first: Some(first),
                whole,
                ..
            }) => {
                let indent = u64::from(indent) + u64::from(self.options.indent_width) * 2;
                indent + u64::from(*whole) > u64::from(self.options.line_width)
                    && self.fits(u64::from(*first).saturating_sub(space))
            }
            _ => false,
        }
    }

    /// Whether the group whose element has the index `group` is broken, when it is after the element
    /// at `index` with nothing but comments between the two. They are on lines with the indent of
    /// `top`. When anything else is between, the column where the group starts could only be told by
    /// printing it, so the answer is no.
    ///
    /// The comments between are read once more here, which is once for each such group.
    fn breaks_later(&self, elements: &[Element], index: usize, group: u32, top: Frame) -> bool {
        let Ok(group) = usize::try_from(group) else {
            return false;
        };
        if group <= index {
            // It is known already, and is not broken.
            return false;
        }
        let indent = u64::from(top.indent);
        let mut column = indent;
        let mut starts_line = true;
        let mut rewrites = 0_u32;
        for element in elements.get(index..group).unwrap_or_default() {
            #[cfg(test)]
            crate::work::add(1);
            match element {
                Element::Token { token, width, .. }
                    if self.tokens.kind(*token).is_some_and(is_comment) =>
                {
                    column += u64::from(*width);
                }
                // A comment that is made starts with a `/`, and no other made text does.
                Element::Made { text, width } if text.as_str().starts_with('/') => {
                    column += u64::from(*width);
                }
                Element::Copied { tokens, kind, .. } if *kind == CopyKind::Comment => {
                    // A comment of several lines, which is one token.
                    let source = self.tokens.text();
                    let text_of = |range: &TextRange| source.as_str().get(range.to_usize());
                    let range = self.tokens.range(tokens.start);
                    let lines = range.map_or_default(|range| lines(source, range));
                    let lines: Vec<_> = lines.iter().filter_map(text_of).collect();
                    let moved = self.moved(tokens.start, &lines, column, starts_line);
                    let first = lines.first().map_or("", |line| trim_end(line));
                    column += text_width(first) as u64;
                    if let Some((indent, text)) = moved.last() {
                        column = column.max(indent + text_width(text) as u64);
                    }
                }
                Element::Filled(_) => column += u64::from(FILLED_WIDTH),
                Element::Space => column += u64::from(column > indent),
                Element::Line | Element::SoftLine | Element::HardLine | Element::BlankLine => {
                    column = indent;
                }
                Element::Rewrite { .. } => rewrites += 1,
                Element::End if rewrites > 0 => rewrites -= 1,
                Element::EmptyLineIfBroken { .. }
                | Element::EmptyLineIfFlat { .. }
                | Element::Escaped { .. } => {}
                _ => return false,
            }
            starts_line = column == indent;
        }
        match elements.get(group) {
            Some(Element::Group { width, forced, .. }) => {
                *forced || column + u64::from(*width) > u64::from(self.options.line_width)
            }
            _ => false,
        }
    }

    /// Asks for line breaks before the next text. Those that meet are merged into the most of them,
    /// and the line after them has the indent of the last. On a line that has only an escape so far,
    /// which keeps the indent it was written with, one break is there already. An empty line is
    /// written whole after it.
    fn break_line(&mut self, breaks: u8, indent: u32) {
        let is_there = self.place == Place::LineStart && breaks <= self.line_breaks;
        self.breaks = self.breaks.max(if is_there { 0 } else { breaks });
        self.break_indent = indent;
    }

    /// Asks for a space before the next text. One at the start of a line prints nothing.
    fn ask_for_space(&mut self) {
        self.space |= self.place == Place::Text;
    }

    fn token(&mut self, token: u32, len: u32, width: u32, indent: u32) -> Result<(), TooLarge> {
        let text = token_text(self.tokens, token);
        let text = text.get(..len as usize).unwrap_or(text);
        let range = self.tokens.range(token);
        self.start_text(text, range.map(TextRange::start), indent)?;
        // A `///` is also one whose slashes are escapes, which the text does not show.
        let is_plain = self.tokens.kind(token) == Some(SyntaxKind::LineComment);
        if !(is_plain && self.wrapped_comment(text)?) {
            self.write_piece(text)?;
            self.column += u64::from(width);
        }
        self.end_piece(range.and_then(|range| part(range, 0, text.len())));
        let end = range.map(TextRange::end);
        self.end_text(text, end, is_line_comment(self.tokens.kind(token)), end);
        Ok(())
    }

    fn made(&mut self, text: &str, indent: u32) -> Result<(), TooLarge> {
        self.start_text(text, None, indent)?;
        if !(text.starts_with("//") && self.wrapped_comment(text)?) {
            self.write_piece(text)?;
            self.column += text_width(text) as u64;
        }
        let comment_end = self.rewrites.last().map(|range| range.end());
        self.end_text(text, None, text.starts_with("//"), comment_end);
        Ok(())
    }

    /// Writes a `//` comment that is on a line of its own and longer than the line as several, and
    /// says whether it did. One after code stays as it is.
    fn wrapped_comment(&mut self, comment: &str) -> Result<bool, TooLarge> {
        let column = self.column;
        let width = u64::from(self.options.line_width);
        if column + text_width(comment) as u64 <= width {
            return Ok(false);
        }
        let start = self.output.rfind(['\n', '\r']).map_or(0, |end| end + 1);
        let before = self.output.get(start..).unwrap_or_default();
        if !before.trim().is_empty() {
            return Ok(false);
        }
        let cut = self
            .markers
            .and_then(|markers| wrapped(comment, width.saturating_sub(column), markers));
        let Some(lines) = cut else {
            return Ok(false);
        };
        let mut last = 0;
        for (index, line) in lines.iter().enumerate() {
            if index == 0 {
                self.write_piece(line)?;
            } else {
                self.write(self.options.line_ending)?;
                self.spaces(column)?;
                self.write(line)?;
            }
            last = text_width(line) as u64;
        }
        self.column += last;
        Ok(true)
    }

    /// Writes a documentation comment, filled from the column that it is at. One that changes what
    /// the file has is read back, and noted if it may not be used.
    fn filled(&mut self, draft: &Draft, indent: u32) -> Result<(), TooLarge> {
        let comment = draft.filled();
        self.start_text(comment.mark(), None, indent)?;
        let column = self.column;
        let line_width = u64::from(self.options.line_width);
        let lines = comment.lines(self.tokens.text(), column, line_width);
        // What is as the file has it changes nothing, whether or not it would read back. That is asked
        // before the lines are written: at its column, a comment that is refused can take far more
        // room than the comment that is moved instead. What is printed with one is not used.
        if !self.is_as_in_file(&lines, column) && !draft.reads_back() {
            self.refused.push(draft.start());
            return Ok(());
        }
        for (index, line) in lines.iter().enumerate() {
            if index == 0 {
                self.write_piece(line)?;
            } else {
                self.write(self.options.line_ending)?;
                self.spaces(column)?;
                self.write(line)?;
            }
        }
        let last = lines.last().map_or(0, |line| text_width(line) as u64);
        self.column = column + last;
        // The groups count it as its first line.
        self.ahead += u64::from(FILLED_WIDTH).saturating_sub(last);
        let is_line = comment.is_markdown();
        let end = self.rewrites.last().map(|range| range.end());
        self.end_text(comment.mark(), None, is_line, end.filter(|_| is_line));
        Ok(())
    }

    /// Whether the lines of the comment that is being written, each after the first at `column`, are
    /// the bytes that its rewrite replaces.
    fn is_as_in_file(&self, lines: &[String], column: u64) -> bool {
        let text = self.tokens.text().as_str();
        let replaced = self
            .rewrites
            .last()
            .and_then(|range| text.get(range.to_usize()));
        let (Some(mut rest), Ok(column)) = (replaced, usize::try_from(column)) else {
            return false;
        };
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                let after = rest.strip_prefix(self.options.line_ending);
                let Some((indent, after)) = after.and_then(|after| after.split_at_checked(column))
                else {
                    return false;
                };
                if indent.bytes().any(|byte| byte != b' ') {
                    return false;
                }
                rest = after;
            }
            let Some(after) = rest.strip_prefix(line.as_str()) else {
                return false;
            };
            rest = after;
        }
        rest.is_empty()
    }

    /// Writes string literals: on one line in a flat group, and otherwise each on a line of its own, cut
    /// again when one does not fit there.
    fn strings(&mut self, strings: &Strings, after: u32, top: Frame) -> Result<(), TooLarge> {
        self.start_text("\"", None, top.indent)?;
        let mut pieces = strings.pieces();
        let cut;
        if !top.flat {
            let first = self.column + self.ahead;
            // The operator and its space are before each of the others.
            let later = u64::from(top.indent) + 2;
            let line_width = u64::from(self.options.line_width);
            if let Some(new) = strings.cut(first, later, u64::from(after), line_width) {
                if width_of(&new) < strings.width() {
                    self.shorter.push((strings.first(), new.clone()));
                }
                cut = new;
                pieces = &cut;
            }
        }
        for (index, piece) in pieces.iter().enumerate() {
            if index > 0 {
                if top.flat {
                    self.write(" ")?;
                    self.column += 1;
                } else {
                    self.break_line(1, top.indent);
                    self.start_line(top.indent)?;
                    self.place = Place::Text;
                }
                self.write("+ ")?;
                self.column += 2;
            }
            self.write_piece(piece)?;
            self.column += text_width(piece) as u64;
        }
        let last = pieces.last().map_or("", String::as_str);
        self.end_text(last, None, false, None);
        Ok(())
    }

    /// Writes a text block with its lines at the indent of the line that it starts on. One that stays or
    /// comes to be at the left margin starts a line there.
    fn text_block(&mut self, block: &TextBlock, indent: u32) -> Result<(), TooLarge> {
        const DELIMITER: &str = "\"\"\"";
        let line_indent = if self.breaks > 0 {
            self.break_indent
        } else {
            self.line_indent
        };
        if block.is_at_margin() || line_indent == 0 {
            self.break_line(1, 0);
        }
        self.start_text(DELIMITER, None, indent)?;
        self.write_piece(DELIMITER)?;
        let column = u64::from(self.line_indent);
        for line in block.lines() {
            self.write(self.options.line_ending)?;
            if !line.is_empty() {
                self.spaces(column)?;
                self.write(line)?;
            }
        }
        self.write(self.options.line_ending)?;
        self.spaces(column)?;
        self.write(DELIMITER)?;
        self.column = column + u64::from(TEXT_BLOCK_WIDTH);
        self.ahead = 0;
        self.end_text(DELIMITER, None, false, None);
        Ok(())
    }

    /// Writes whitespace that is an escape, right after the last text. What is to be written before
    /// the next text goes after it.
    fn escaped(&mut self, token: u32, indent: u32) -> Result<(), TooLarge> {
        if self.place == Place::FileStart {
            // Nothing is before the first text of the file, so this is not either.
            self.breaks = 0;
        }
        let range = self.tokens.range(token);
        let start = range.map(TextRange::start);
        let needs_line = self.last.is_some_and(|last| match last.tail {
            // It would be read as more of the comment. Only the terminator that ends the comment in
            // the file stands right after it there.
            Tail::LineComment { end } => end != start,
            // It would be read as more of the whitespace before it.
            Tail::Whitespace => {
                last.end != start && self.tokens.kind(token) == Some(SyntaxKind::Whitespace)
            }
            Tail::BlockComment | Tail::Text { .. } => false,
        });
        if needs_line {
            self.start_line(indent)?;
        }
        let text = token_text(self.tokens, token);
        let from_escape = trim_start(text);
        let escape = trim_end(from_escape);
        self.write_piece(escape)?;
        let start = text.len() - from_escape.len();
        self.end_piece(range.and_then(|range| part(range, start, escape.len())));
        self.last = Some(Last {
            end: range.map(TextRange::end),
            tail: Tail::Whitespace,
        });
        Ok(())
    }

    /// Copies the text from the token `start` to the one before `end`. Each line terminator in it
    /// that is written out becomes the line ending of the options.
    fn copied(
        &mut self,
        start: u32,
        end: u32,
        kind: CopyKind,
        indent: u32,
    ) -> Result<(), TooLarge> {
        let last = end.saturating_sub(1);
        let (Some(first), Some(end)) = (self.tokens.range(start), self.tokens.range(last)) else {
            return Ok(());
        };
        let Some(range) = TextRange::new(first.start(), end.end()) else {
            return Ok(());
        };
        let source = self.tokens.text();
        let text_of = |range: TextRange| source.as_str().get(range.to_usize()).unwrap_or_default();
        let text = text_of(range);
        let starts_line = self.place != Place::Text || self.breaks > 0;
        self.start_text(text, Some(range.start()), indent)?;
        let lines = lines(source, range);
        let mut lines = lines.iter().map(|line| text_of(*line));
        let first = lines.next().unwrap_or_default();
        match kind {
            CopyKind::AsWritten | CopyKind::Region | CopyKind::ToEnd => {
                self.write_piece(first)?;
                self.column += text_width(first) as u64;
                let on_one_line = self.column + self.ahead;
                for line in lines {
                    self.write(self.options.line_ending)?;
                    self.write(line)?;
                    self.column = text_width(line) as u64;
                    self.ahead = 0;
                    let indent = line.len() - line.trim_start_matches([' ', '\t', '\u{C}']).len();
                    self.line_indent = u32::try_from(indent).unwrap_or(u32::MAX);
                }
                if kind != CopyKind::AsWritten {
                    self.ahead = on_one_line.saturating_sub(self.column);
                }
            }
            CopyKind::Comment => {
                let mut all = vec![first];
                all.extend(lines);
                let later = self.moved(start, &all, self.column, starts_line);
                let first = trim_end(first);
                self.write_piece(first)?;
                self.column += text_width(first) as u64;
                let on_one_line = self.column + self.ahead;
                for (indent, text) in later {
                    self.write(self.options.line_ending)?;
                    self.column = 0;
                    if !text.is_empty() {
                        self.spaces(indent)?;
                        self.write(text)?;
                        self.column = indent + text_width(text) as u64;
                    }
                }
                self.ahead = on_one_line.saturating_sub(self.column);
            }
        }
        self.end_piece(Some(range));
        self.is_at_end = kind == CopyKind::ToEnd;
        let ends_in_comment = is_line_comment(self.tokens.kind(last));
        self.end_text(
            token_text(self.tokens, last),
            Some(range.end()),
            ends_in_comment,
            Some(range.end()),
        );
        Ok(())
    }

    /// The column of a token in the file, or `None` when whitespace that is an escape is before it on
    /// its line, because that has no width in the columns that are written.
    fn column_in_file(&self, token: u32) -> Option<u64> {
        let mut column = 0;
        for token in (0..token).rev() {
            if role(self.tokens, token) == Role::Escaped {
                return None;
            }
            // Half of a line terminator can be an escape, which is in no line.
            let source = self.tokens.text();
            let lines = self.tokens.range(token).map(|range| lines(source, range))?;
            let line = lines
                .last()
                .and_then(|line| source.as_str().get(line.to_usize()));
            column += text_width(line.unwrap_or_default()) as u64;
            if lines.len() > 1 {
                break;
            }
        }
        Some(column)
    }

    /// The later lines of a block comment, moved to where its first line is written, which is at
    /// `start` when the comment starts a line. `lines` are all of its lines in the file, and `token` is
    /// the comment. Each line has the columns before its text.
    ///
    /// When each of them starts with `*`, the stars are under the first one. In a documentation
    /// comment, lines with nothing on them do not count for that. Otherwise the lines move together:
    ///
    /// - After code on its line, not at all: the body of a native method is written there for some
    ///   compilers.
    /// - In a documentation comment, by as much as its first line does, but no further left than the
    ///   least indented can go. When the column of that in the file is not known, they stay.
    /// - Else so far that the least indented is at the comment's column.
    ///
    /// Whitespace that ends a line is left off. The cases `comments/block-*` show each rule.
    fn moved<'a>(
        &self,
        token: u32,
        lines: &[&'a str],
        mut start: u64,
        starts_line: bool,
    ) -> Vec<(u64, &'a str)> {
        let Some((first, later)) = lines.split_first() else {
            return Vec::new();
        };
        // Each character of this is one byte.
        let leading = |line: &str| line.len() - trim_start(line).len();
        let is_documentation = first.starts_with("/**") && !first.starts_with("/***");
        let mut texts = later.iter().map(|line| trim_start(line));
        if texts.all(|line| line.starts_with('*') || (is_documentation && line.is_empty())) {
            let line = |line: &&'a str| (start + 1, trim_end(trim_start(line)));
            return later.iter().map(line).collect();
        }
        let mut least = later
            .iter()
            .filter(|line| !trim_start(line).is_empty())
            .map(|line| leading(line))
            .min()
            .unwrap_or_default();
        let column = self.column_in_file(token);
        if !starts_line || (is_documentation && column.is_none_or(|column| column == start)) {
            (start, least) = (0, 0);
        } else if let Some(column) = column
            && is_documentation
        {
            start = (start + least as u64).saturating_sub(column);
        }
        // A space is written between a carriage return and an escaped line feed. All the lines get
        // one, or the others would be the least indented the next time.
        let is_apart = |line: &&str| !starts_with_escaped_lf(skip(line, least));
        if start == 0 && self.options.line_ending == "\r" && !later.iter().all(is_apart) {
            start = 1;
        }
        let line = |line: &&'a str| (start, trim_end(skip(line, least)));
        later.iter().map(line).collect()
    }

    /// Writes what is to be before a text, which starts at `start` in the file if it is from there.
    ///
    /// Two things are written that no element asked for, because the text would otherwise be read
    /// as something else: a line break after a line comment, and a space between two texts that
    /// could run together.
    fn start_text(
        &mut self,
        text: &str,
        start: Option<Offset>,
        indent: u32,
    ) -> Result<(), TooLarge> {
        if self.place == Place::FileStart {
            self.place = Place::Text;
            // Nothing is before the first text of the file.
            self.breaks = 0;
            self.space = false;
            return Ok(());
        }
        let Some(last) = self.last else {
            return Ok(());
        };
        if self.breaks > 0 || matches!(last.tail, Tail::LineComment { .. }) {
            self.start_line(indent)?;
            self.place = Place::Text;
            return Ok(());
        }
        self.place = Place::Text;
        let is_apart_in_file = start.is_none() || last.end != start;
        if self.space || (is_apart_in_file && last.tail.could_run_into(text)) {
            self.write(" ")?;
            self.column += 1;
        }
        self.space = false;
        Ok(())
    }

    /// Starts a line, with the breaks and the indent that were asked for. If none were, it is one
    /// break and `indent`.
    fn start_line(&mut self, indent: u32) -> Result<(), TooLarge> {
        if self.breaks == 0 {
            self.breaks = 1;
            self.break_indent = indent;
        }
        if self.place == Place::FileStart {
            // The first text is at the start of its line, whatever is before it.
            self.break_indent = 0;
        }
        self.line_breaks = self.breaks;
        self.line_indent = self.break_indent;
        for _ in 0..self.breaks {
            self.write(self.options.line_ending)?;
        }
        if self.place == Place::Text {
            self.place = Place::LineStart;
        }
        self.column = u64::from(self.break_indent);
        self.ahead = 0;
        self.spaces(self.column)?;
        self.breaks = 0;
        self.space = false;
        Ok(())
    }

    /// Notes the last token that was written, whose text is `text` and which ends at `end` in the file if it is from there.
    fn end_text(
        &mut self,
        text: &str,
        end: Option<Offset>,
        is_line_comment: bool,
        comment_end: Option<Offset>,
    ) {
        let tail = if is_line_comment {
            Tail::LineComment { end: comment_end }
        } else if text.starts_with("/*") {
            Tail::BlockComment
        } else {
            Tail::Text {
                last: text
                    .chars()
                    .next_back()
                    .filter(|_| escape_at_end(text).is_none()),
                number: starts_number(text),
            }
        };
        self.last = Some(Last { end, tail });
    }

    /// Writes text that is the first of a piece, if none is started.
    fn write_piece(&mut self, text: &str) -> Result<(), TooLarge> {
        self.write(text)?;
        let start = self.output.len() - text.len();
        self.piece_start.get_or_insert(start);
        Ok(())
    }

    /// Records a piece that replaces a range of the file, unless it is a part of a rewrite.
    fn end_piece(&mut self, input: Option<TextRange>) {
        if self.rewrites.is_empty()
            && let Some(input) = input
        {
            let end = self.output.len();
            let start = self.piece_start.take().unwrap_or(end);
            self.pieces.push(Piece {
                input,
                output: start..end,
            });
        }
    }

    /// Writes spaces.
    fn spaces(&mut self, count: u64) -> Result<(), TooLarge> {
        let count = usize::try_from(count).map_err(|_| TooLarge)?;
        if count > self.most_bytes.saturating_sub(self.output.len()) {
            return Err(TooLarge);
        }
        self.output.extend(std::iter::repeat_n(' ', count));
        self.ends_in_cr &= count == 0;
        Ok(())
    }

    /// Writes text. All of the output but the spaces of an indent goes through here.
    ///
    /// A carriage return and the line feed after it are one line terminator, also when either is a
    /// Unicode escape (JLS 3.4). So where the two would meet and are not from one terminator, a
    /// space is written between them.
    fn write(&mut self, text: &str) -> Result<(), TooLarge> {
        if text.is_empty() {
            return Ok(());
        }
        let is_split = self.ends_in_cr && (text.starts_with('\n') || starts_with_escaped_lf(text));
        let space = if is_split { " " } else { "" };
        let len = self.output.len().checked_add(space.len() + text.len());
        if len.is_none_or(|len| len > self.most_bytes) {
            return Err(TooLarge);
        }
        self.output.push_str(space);
        self.output.push_str(text);
        self.ends_in_cr =
            text.ends_with('\r') || escape_at_end(text).is_some_and(|unit| unit.is('\r'));
        Ok(())
    }
}

impl Tail {
    /// Whether `next`, written right after this text, could be read together with it as other
    /// tokens (JLS 3.2). It errs toward saying so, because a space between tokens changes nothing.
    fn could_run_into(self, next: &str) -> bool {
        let Self::Text { last, number } = self else {
            return false;
        };
        let (Some(last), Some(next)) = (last, next.chars().next()) else {
            // An escape can be any character.
            return last.is_none();
        };
        next == '\\'
            || (is_word(last) && is_word(next))
            || (number && (next == '.' || is_word(next)))
            || (last == '.' && (next == '.' || next.is_ascii_digit()))
            || are_operator(last, next)
            || (is_quote(last) && is_quote(next))
    }
}

/// The `//` comments that a longer one is written as, each at most `width` wide where a space lets
/// it be, as google-java-format 2.0.0 cuts them. It is `None` for a comment that is not cut.
///
/// A cut is at a space or a tab, which stays at the start of what follows with any more of them, so nothing
/// but spaces, tabs and form feeds before it is lost. A `///` line is documentation to some JDKs. A
/// part that is a marker that turns formatting off or on would do so the next time.
fn wrapped(comment: &str, width: u64, markers: &[String]) -> Option<Vec<String>> {
    const BLANKS: [char; 3] = [' ', '\t', '\u{c}'];
    if comment.starts_with("///") || comment.ends_with(BLANKS) {
        return None;
    }
    let mut lines: Vec<String> = Vec::new();
    // What follows the `//` of the line at hand.
    let mut rest = comment.strip_prefix("//")?;
    // The characters after the `//` that a line has room for.
    let room = usize::try_from(width.saturating_sub(2)).unwrap_or(usize::MAX);
    // Only as much of the rest is looked at as a line can have, however long it is.
    while rest.chars().nth(room).is_some() {
        // The last space that a line of the width can end at, with more than blanks before it.
        let blanks = rest.len() - rest.trim_start_matches(BLANKS).len();
        let end = rest
            .char_indices()
            .take(room.saturating_add(1))
            .filter(|(index, character)| *index > blanks && matches!(character, ' ' | '\t'))
            .map(|(index, _)| index)
            .last();
        let Some(end) = end else {
            break;
        };
        let (line, after) = rest.split_at(end);
        lines.push(format!("//{}", line.trim_end_matches(BLANKS)));
        rest = after;
    }
    lines.push(format!("//{rest}"));
    let is_marker = |line: &String| {
        let text = line.strip_prefix("//").unwrap_or(line).trim();
        markers.iter().any(|marker| marker == text)
    };
    (lines.len() > 1 && !lines.iter().any(is_marker)).then_some(lines)
}

/// The part of a range that starts `start` bytes after its start and is `len` bytes long.
fn part(range: TextRange, start: usize, len: usize) -> Option<TextRange> {
    let start = range.start().checked_add(u32::try_from(start).ok()?)?;
    TextRange::new(start, start.checked_add(u32::try_from(len).ok()?)?)
}

/// A line without its first bytes, or nothing if it has no more than those.
fn skip(line: &str, bytes: usize) -> &str {
    line.get(bytes..).unwrap_or_default()
}

/// Whether a character can be part of a name, a keyword or a number. One outside ASCII is taken for
/// one that can, and some control characters are ignored in a name (JLS 3.8).
fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || matches!(character, '_' | '$' | '\0'..='\u{8}' | '\u{E}'..='\u{1B}' | '\u{7F}')
        || !character.is_ascii()
}

/// Whether two characters next to each other are in an operator or start a comment (JLS 3.7 and
/// 3.12).
///
/// Two `>` are not among them. The lexer gives each as a token of its own, and two that stand apart
/// in Java only end two lists of type arguments, which they do side by side too.
fn are_operator(first: char, second: char) -> bool {
    match second {
        '=' => "=<>!+-*/&|^%".contains(first),
        '&' | '|' | '+' | '-' | '<' | ':' | '/' => first == second,
        '*' => first == '/',
        '>' => first == '-',
        _ => false,
    }
}

fn is_quote(character: char) -> bool {
    matches!(character, '"' | '\'')
}

/// Whether a text starts as a number does. One that starts with an escape is taken for one that
/// does.
fn starts_number(text: &str) -> bool {
    text.strip_prefix('.')
        .unwrap_or(text)
        .starts_with(|first: char| first.is_ascii_digit() || first == '\\')
}

/// Whether a text starts with a line feed that is a Unicode escape (JLS 3.3).
fn starts_with_escaped_lf(text: &str) -> bool {
    text.strip_prefix("\\u")
        .and_then(|rest| rest.trim_start_matches('u').get(..4))
        .is_some_and(|digits| digits.eq_ignore_ascii_case("000a"))
}

#[cfg(test)]
pub(crate) mod tests;
