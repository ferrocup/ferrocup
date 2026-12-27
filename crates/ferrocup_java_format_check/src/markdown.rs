//! What the layout of a Markdown documentation comment has to keep.
//!
//! The rules are those of [`doc_comments`](crate::doc_comments) for a comment between `/**` and `*/`. Two
//! comments are the same when the parser finds the same blocks in both, with the same words in each. The
//! lines of code and of HTML have to be the same too, and how far in they are.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::iter::successors;
use std::ops::Range;

use ferrocup_java_doc::{DocComment, DocElement, DocNode, NodeKind, PieceKind, parse_markdown};
use ferrocup_java_syntax::{
    DocCommentForm, DocCommentTokens, SyntaxKind, SyntaxToken, SyntaxTree, doc_comment,
};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::doc_comments::{BLANKS, Part, has_changing_space, is_exact, name, sort, text_of};
use crate::entries::is_layout;

/// The runs of `///` lines that each count as one comment, in the order of the file: those that document a
/// declaration.
///
/// White space that is an escape is a part of the program. A run that has one in it or next to it does not
/// count, because the style can bring other lines beside it.
pub(crate) fn runs(tree: &SyntaxTree) -> Vec<DocCommentTokens> {
    let is_escape = |token: &SyntaxToken<'_>| {
        let kinds = [SyntaxKind::Whitespace, SyntaxKind::LineTerminator];
        kinds.contains(&token.kind()) && !is_layout(*token)
    };
    let mut runs = BTreeMap::new();
    for node in tree.root().descendants() {
        let run = doc_comment(node.id(), tree);
        let Some(run) = run.filter(|run| run.form() == DocCommentForm::Markdown) else {
            continue;
        };
        let first = tree.token(run.first());
        let mut before = successors(first, |token| token.previous()).skip(1);
        let mut inside =
            successors(first, |token| token.next()).take_while(|token| token.id() < run.last());
        // One that starts with four slashes is a banner, which the style leaves as it is.
        let is_banner = first.is_some_and(|first| first.text().starts_with("////"));
        let mut has_escape = inside.any(|token| is_escape(&token));
        let mut after = successors(tree.token(run.last()), |token| token.next()).skip(1);
        for next in [
            before.find(|token| !is_layout(*token)),
            after.find(|token| !is_layout(*token)),
        ] {
            has_escape |= next.as_ref().is_some_and(is_escape);
        }
        if !has_escape && !is_banner {
            runs.insert(run.first(), run);
        }
    }
    runs.into_values().collect()
}

/// What a run says, or `None` for one that the style never lays out. With `sorts_tags`, it is what it
/// says once its block tags are in the order of the style.
pub(crate) fn content(
    tree: &SyntaxTree,
    run: DocCommentTokens,
    sorts_tags: bool,
) -> Option<String> {
    let lines: Vec<TextRange> = run.tokens(tree).map(SyntaxToken::range).collect();
    let comment = parse_markdown(tree.text(), &lines, tree.version()).ok()?;
    let is_unusual = |token| {
        let text = text_of(token);
        let text = text.strip_prefix("///").unwrap_or(&text);
        text.contains('\u{C}')
            || text.trim_end_matches(BLANKS).contains('\t')
            || has_changing_space(text)
    };
    let is_wrong =
        |node: DocNode<'_>| node.kind() == NodeKind::Erroneous && !node.text().starts_with("{@");
    if run.tokens(tree).any(is_unusual) || comment.nodes().any(is_wrong) {
        return None;
    }
    let mut said = Said {
        comment: &comment,
        version: tree.version(),
        lines: lines_of(&comment),
        marks: marks_of(&comment),
        parts: vec![Part::default()],
        open: Vec::new(),
        before: Before::Start,
        last_line: 0,
        is_preformatted: false,
    };
    said.read();
    let mut parts = said.parts;
    if let Some(description) = parts.first_mut() {
        let _ = write!(
            description.content,
            "\nsummary {} {}",
            summary_length(&comment),
            broken_brackets(&comment)
        );
    }
    for problem in comment.problems() {
        let start = problem.range.to_usize().start;
        if let Some(part) = parts.iter_mut().rfind(|part| part.start <= start) {
            let _ = write!(part.content, "\n!{:?}", problem.kind);
        }
    }
    if sorts_tags {
        sort(&mut parts);
    }
    Some(parts.into_iter().map(|part| part.content).collect())
}

/// The length of the first sentence of a comment, without white space. It is shown as the summary.
///
/// The JDK looks for its end in the text between two tags, where a reference is a tag and code is a part of
/// the text. That is white space after a period, an empty line, or a mark at the start of a later line that
/// is less than four columns in. In a text whose first line has nothing on it, and whose second line is
/// empty or has a mark, nothing is an end. A period between a `(` and the next `)` is none either.
fn summary_length(comment: &DocComment) -> usize {
    let mut length = 0;
    for (text, is_tag) in texts(comment) {
        let count = |text: &str| {
            let characters = text.chars().filter(|character| *character != ' ');
            characters.filter(|character| *character != '\n').count()
        };
        let end = if is_tag { None } else { end_of_sentence(&text) };
        length += count(end.and_then(|end| text.get(..end)).unwrap_or(&text));
        if end.is_some() {
            break;
        }
    }
    length
}

/// Stands for a character of code.
const CODE: char = '\u{FFFC}';

/// The description of a comment, cut into its tags and the texts around them.
fn texts(comment: &DocComment) -> Vec<(String, bool)> {
    let is_reference = |node: DocNode<'_>| node.kind() == NodeKind::Reference;
    let mut closed: Vec<(Range<usize>, bool)> = Vec::new();
    let mut end = usize::MAX;
    for node in comment.nodes() {
        let range = node.range().to_usize();
        let is_tag = match node.kind() {
            NodeKind::BlockTag => {
                end = end.min(range.start);
                continue;
            }
            NodeKind::CodeSpan | NodeKind::CodeBlock => false,
            NodeKind::InlineTag | NodeKind::Reference => true,
            NodeKind::Link | NodeKind::Image if node.children().any(is_reference) => true,
            _ => continue,
        };
        if closed
            .last()
            .is_none_or(|(last, _)| last.end <= range.start)
        {
            closed.push((range, is_tag));
        }
    }
    let mut closed = closed.into_iter().peekable();
    let mut texts = vec![(String::new(), false)];
    let mut tag = 0..0;
    for piece in comment.pieces() {
        let start = piece.range().to_usize().start;
        if start >= end {
            break;
        }
        while closed.next_if(|(range, _)| range.end <= start).is_some() {}
        let inside = closed.peek().filter(|(range, _)| range.start <= start);
        let is_tag = inside.is_some_and(|(_, is_tag)| *is_tag);
        let range = inside.map_or(0..0, |(range, _)| range.clone());
        if texts.last().is_some_and(|(_, last)| *last != is_tag) || is_tag && range != tag {
            if is_tag && texts.last().is_some_and(|(_, last)| *last) {
                texts.push((String::new(), false));
            }
            texts.push((String::new(), is_tag));
        }
        if is_tag {
            tag = range;
        }
        let Some((text, _)) = texts.last_mut() else {
            continue;
        };
        if piece.kind() == PieceKind::LineBreak {
            text.push(if is_tag { ' ' } else { '\n' });
        } else if !piece.kind().is_frame() {
            let is_code = inside.is_some() && !is_tag;
            text.extend(piece.text().chars().map(|character| match character {
                character if BLANKS.contains(&character) || character == '\r' => ' ',
                '\n' => ' ',
                '.' | '(' if is_code => CODE,
                character => character,
            }));
        }
    }
    texts
}

/// What is between each `(` that is no escape and the next `)`.
fn brackets(text: &str) -> Vec<Range<usize>> {
    let mut brackets = Vec::new();
    let mut start = 0;
    while let Some((before, after)) = text.get(start..).and_then(|text| text.split_once('(')) {
        start += before.len() + 1;
        if before.ends_with('\\') {
            continue;
        }
        let Some(length) = after.find(')') else {
            break;
        };
        brackets.push(start..start + length);
        start += length;
    }
    brackets
}

/// Where the first sentence ends in a text between two tags, if it does.
fn end_of_sentence(text: &str) -> Option<usize> {
    let has_mark = |line: &str| {
        let words = line.trim_start_matches(' ');
        line.len() - words.len() < 4 && words.starts_with(['*', '_', '+', '-', '=', '#', '>'])
    };
    let brackets = brackets(text);
    let is_in_brackets = |at: usize| {
        let index = brackets.partition_point(|range| range.end <= at);
        brackets.get(index).is_some_and(|range| range.contains(&at))
    };
    // White space at the end of the tag's line is layout.
    let first = text.len() - text.trim_start_matches(' ').len() + 1;
    let mut start = 0;
    for (index, line) in text.split('\n').enumerate() {
        let is_empty = line.trim_matches(' ').is_empty();
        let is_end = is_empty && text.len() > start + line.len() || has_mark(line);
        if index == 1 && start == first && is_end {
            return None;
        }
        if index > 0 && is_end {
            return Some(start);
        }
        let mut periods = line.match_indices(". ").map(|(at, _)| start + at);
        if let Some(period) = periods.find(|period| !is_in_brackets(*period)) {
            return Some(period + 1);
        }
        start += line.len();
        if line.ends_with('.') && text.len() > start && !is_in_brackets(start - 1) {
            return Some(start);
        }
        start += 1;
    }
    None
}

/// How many lines end right after a `[` or start with a `]`. The JDK stops with an error on a reference like
/// that.
fn broken_brackets(comment: &DocComment) -> usize {
    let is_other = |node: &DocNode<'_>| {
        let kinds = [NodeKind::CodeSpan, NodeKind::CodeBlock, NodeKind::InlineTag];
        kinds.contains(&node.kind())
    };
    let mut others = comment.nodes().filter(is_other).peekable();
    let mut end = 0;
    let mut text = String::new();
    for piece in comment.pieces() {
        let start = piece.range().to_usize().start;
        while let Some(node) = others.next_if(|node| node.range().to_usize().start <= start) {
            end = end.max(node.range().to_usize().end);
        }
        if start < end {
            text.push(CODE);
        } else if piece.kind() == PieceKind::LineBreak {
            text.push('\n');
        } else if !piece.kind().is_frame() {
            text.push_str(piece.text());
        }
    }
    let lines = text.lines().map(|line| {
        let line = line.trim_end_matches(BLANKS);
        line.trim_start_matches([' ', '>'])
    });
    let lines: Vec<&str> = lines.collect();
    let pairs = lines.iter().zip(lines.iter().skip(1));
    let is_broken = |(line, next): &(&&str, &&str)| line.ends_with('[') || next.starts_with(']');
    pairs.filter(is_broken).count()
}

/// Where the marks of quotes start: each `>` that is a mark, with nothing but other marks before it on its
/// line.
fn marks_of(comment: &DocComment) -> BTreeSet<usize> {
    let mut marks = BTreeSet::new();
    let mut is_at_start = true;
    for piece in comment.pieces() {
        let is_mark = piece.kind() == PieceKind::Mark;
        let is_other = is_mark || piece.kind().is_frame() || piece.kind() == PieceKind::Whitespace;
        is_at_start = piece.kind() == PieceKind::LineBreak || is_at_start && is_other;
        if is_at_start && is_mark {
            // What is in the quote can have its mark right there, as a part of this one.
            let places = piece.range().to_usize().zip(piece.text().chars());
            marks.extend(
                places
                    .take_while(|(_, mark)| *mark == '>')
                    .map(|(at, _)| at),
            );
        }
    }
    marks
}

/// Where the text of each line is, without the `///` and the white space there that all lines have.
fn lines_of(comment: &DocComment) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    lines.push(0..0);
    let mut is_new = true;
    for piece in comment.pieces() {
        let range = piece.range().to_usize();
        if piece.kind() == PieceKind::LineBreak {
            lines.push(range.end..range.end);
            is_new = true;
        } else if let Some(line) = lines.last_mut() {
            if is_new {
                line.start = range.end;
            }
            line.end = range.end;
            if !piece.kind().is_frame() {
                line.start = if is_new { range.start } else { line.start };
                is_new = false;
            }
        }
    }
    lines
}

/// Whether text is before what comes next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Before {
    /// A block starts here, or a line that a mark in the text ended.
    Start,
    Text,
    TextAndSpace,
}

/// A walk of the tree that writes down what the comment says.
#[derive(Debug)]
struct Said<'t> {
    comment: &'t DocComment,
    version: JavaVersion,
    lines: Vec<Range<usize>>,
    /// Where the marks of quotes start.
    marks: BTreeSet<usize>,
    parts: Vec<Part>,
    /// The kinds of the nodes that are open.
    open: Vec<NodeKind>,
    before: Before,
    /// The line of the last text.
    last_line: usize,
    /// Whether HTML that shows its white space was started and not ended.
    is_preformatted: bool,
}

impl<'t> Said<'t> {
    fn write(&mut self, text: &str) {
        if let Some(part) = self.parts.last_mut() {
            part.content.push_str(text);
        }
    }

    fn count(&self, kind: NodeKind) -> usize {
        self.open.iter().filter(|open| **open == kind).count()
    }

    fn line_at(&self, at: usize) -> usize {
        self.lines.partition_point(|line| line.end < at)
    }

    fn read(&mut self) {
        let root = self.comment.root();
        let mut rest = vec![root.children_with_pieces()];
        while let Some(children) = rest.last_mut() {
            match children.next() {
                None => {
                    rest.pop();
                    if let Some(kind) = self.open.pop() {
                        self.write(")");
                        if is_block(kind) {
                            self.before = Before::Start;
                        }
                    }
                }
                Some(DocElement::Node(node)) => {
                    if node.kind() == NodeKind::Description {
                        // It is no part of what is said.
                        self.write("(");
                        self.open.push(node.kind());
                        rest.push(node.children_with_pieces());
                    } else if self.enter(node) {
                        self.open.push(node.kind());
                        rest.push(node.children_with_pieces());
                    }
                }
                Some(DocElement::Piece(piece)) => {
                    let range = piece.range().to_usize();
                    match piece.kind() {
                        PieceKind::LineBreak | PieceKind::Whitespace => self.space(),
                        kind if kind.is_frame() => {}
                        // Some pieces have the white space at the end of a line in them.
                        _ => {
                            // The mark of a quote says nothing that the node does not say.
                            let marks = self.marks.range(range.clone()).count();
                            let text = piece.text().get(marks..).unwrap_or_default();
                            if !text.is_empty() {
                                self.text(text.trim_end_matches(BLANKS), range.end);
                            }
                        }
                    }
                }
            }
        }
    }

    fn space(&mut self) {
        if self.before == Before::Text {
            self.before = Before::TextAndSpace;
        }
    }

    fn text(&mut self, text: &str, end: usize) {
        if self.before == Before::TextAndSpace {
            self.write(" ");
        }
        self.write(text);
        self.before = Before::Text;
        self.last_line = self.line_at(end);
    }

    /// Writes whether text that is four or more columns in is on a line after the last one, when this is in an
    /// item. A snippet ends the item to the JDK, so that text is code.
    fn write_far_line(&mut self) {
        let source = self.comment.source().as_str();
        let mut after = self.lines.iter().skip(self.last_line + 1);
        let is_far = |line: &Range<usize>| {
            let line = source.get(line.clone()).unwrap_or_default();
            let text = line.trim_start_matches(BLANKS);
            !text.is_empty() && line.len() - text.len() > 3
        };
        if self.count(NodeKind::ListItem) > 0 && after.any(is_far) {
            self.write(" far");
        }
    }

    /// Writes the line after the last one when the JDK could start a block there, though the parser reads it as
    /// text.
    fn write_start_of_block(&mut self) {
        let line = self.lines.get(self.last_line + 1).cloned();
        let line = line.and_then(|line| self.comment.source().as_str().get(line));
        let line = line.unwrap_or_default().trim_start_matches('>');
        let text = line.trim_matches(BLANKS);
        let is_far = line.len() - line.trim_start_matches(BLANKS).len() > 3;
        let is_line = text.chars().all(|mark| mark == '-') || text.chars().all(|mark| mark == '=');
        let is_start = is_far
            || is_line
            || text.starts_with('<')
            || text.contains('|')
            || text.starts_with('[') && text.contains("]:")
            || text.starts_with(|digit: char| digit.is_ascii_digit()) && is_item(text);
        if is_start && !text.is_empty() {
            let _ = self
                .parts
                .last_mut()
                .map(|part| write!(part.content, " {is_far} {text}"));
        }
    }

    /// Whether what is next is right in a link or an image.
    fn is_in_link(&self) -> bool {
        matches!(self.open.last(), Some(NodeKind::Link | NodeKind::Image))
    }

    /// Writes what the JDK takes from the place of a node in a tag.
    fn write_places(&mut self, node: DocNode<'t>) {
        let range = node.range().to_usize();
        let kind = node.kind();
        // The JDK leaves out the white space before what is first in a tag, and only there.
        let is_first = node.parent().is_some_and(|parent| {
            parent.kind() == NodeKind::Description && parent.range().to_usize().start == range.start
        });
        if kind == NodeKind::CodeBlock && is_first && self.count(NodeKind::BlockTag) > 0 {
            let start = self
                .lines
                .get(self.line_at(range.start))
                .map_or(range.start, |line| line.start);
            let _ = self
                .parts
                .last_mut()
                .map(|part| write!(part.content, "\ncolumn {}", range.start - start));
        }
        let is_before = |other: DocNode<'_>| range.end <= other.range().to_usize().start;
        let has_next = node
            .parent()
            .is_some_and(|parent| parent.children().any(is_before));
        if kind == NodeKind::Paragraph && has_next && self.count(NodeKind::BlockTag) > 0 {
            // What is after such a line, which is text, can be in an item for the JDK.
            let lines = self.kept_lines(&range, Keeps::Text).into_iter().skip(1);
            for line in lines.filter(|line| is_item(line)) {
                self.write(&line);
                self.write("\n");
            }
        }
    }

    /// Writes the start of a node, and all of one whose lines are kept. Gives whether what is in it is
    /// still to be read.
    fn enter(&mut self, node: DocNode<'t>) -> bool {
        let range = node.range().to_usize();
        let kind = node.kind();
        if kind == NodeKind::BlockTag {
            self.parts.push(Part {
                start: range.start,
                tag: format!("@{}", name(node)),
                content: String::new(),
            });
        }
        if is_block(kind) {
            let line = self.line_at(range.start);
            let lines = line.saturating_sub(self.last_line);
            self.last_line = line;
            // Space between the items of a list shows on the page.
            if self.count(NodeKind::List) > 0 && lines > 1 {
                self.write("\n<empty line>");
            }
            self.before = Before::Start;
        } else if self.before == Before::TextAndSpace {
            self.write(" ");
        }
        let _ = self
            .parts
            .last_mut()
            .map(|part| write!(part.content, "\n{kind:?}("));
        self.write_places(node);
        let keeps = match kind {
            // The white space of the text in it shows.
            NodeKind::Paragraph
                if self.is_preformatted || node.descendants().any(is_preformatted) =>
            {
                Some(Keeps::All)
            }
            NodeKind::CodeBlock => Some(Keeps::Columns),
            NodeKind::HtmlBlock => Some(Keeps::AllColumns),
            NodeKind::CodeSpan | NodeKind::HtmlInline => Some(Keeps::Text),
            NodeKind::Erroneous => Some(Keeps::All),
            // To the JDK a reference on two lines is none, and one in a quote has the mark in its label.
            NodeKind::Reference if self.is_in_link() => Some(Keeps::Text),
            NodeKind::Link
                if self.count(NodeKind::BlockQuote) > 0
                    && node
                        .children()
                        .any(|child| child.kind() == NodeKind::Reference) =>
            {
                Some(Keeps::Text)
            }
            NodeKind::InlineTag if is_exact(node, self.version) => Some(Keeps::All),
            NodeKind::HardBreak => {
                self.write(")");
                self.before = Before::Start;
                return false;
            }
            _ => None,
        };
        if let Some(keeps) = keeps {
            for line in self.kept_lines(&range, keeps) {
                self.write(&line);
                self.write("\n");
            }
            self.write(")");
            // White space after a `<br>` shows nowhere.
            let tag = node.text().to_ascii_lowercase();
            let tag_name = tag.split(['<', '/', '>', ' ', '\r', '\n']).nth(1);
            self.before = if is_block(kind) {
                Before::Start
            } else if kind == NodeKind::HtmlInline && tag_name == Some("br") {
                Before::TextAndSpace
            } else {
                Before::Text
            };
            self.last_line = self.line_at(range.end);
            if is_block(kind) && kind != NodeKind::CodeBlock {
                self.is_preformatted = is_preformatted_after(&tag, self.is_preformatted);
            }
            if kind == NodeKind::InlineTag && name(node) == "snippet" {
                // What is after it on its line is no Markdown to the JDK.
                let line = self.lines.get(self.last_line);
                let after =
                    line.and_then(|line| self.comment.source().as_str().get(range.end..line.end));
                let is_alone = after.is_none_or(|after| after.trim_matches(BLANKS).is_empty());
                self.write(if is_alone { "\nalone" } else { "\nbeside text" });
                self.write_start_of_block();
                self.write_far_line();
            }
            return false;
        }
        if !is_block(kind) {
            self.before = Before::Start;
        }
        if matches!(kind, NodeKind::Link | NodeKind::Image) {
            // The white space in a title shows.
            let mut pieces = node.pieces();
            let address = pieces.find(|piece| piece.text() == "](");
            if let Some(address) = address {
                let address = address.range().to_usize().start..range.end;
                for line in self.kept_lines(&address, Keeps::Text) {
                    self.write(&line);
                    self.write("\n");
                }
            }
        }
        true
    }

    /// The lines of a part of the comment, without the white space that ends each.
    fn kept_lines(&self, range: &Range<usize>, keeps: Keeps) -> Vec<String> {
        let source = self.comment.source().as_str();
        let quotes = self.count(NodeKind::BlockQuote);
        let first = self.line_at(range.start);
        let last = self.line_at(range.end);
        let start = self.lines.get(first).map_or(range.start, |line| line.start);
        // How far in the first line is, in the quotes. The space after a mark is a part of it.
        let column = match self.marks.range(start..range.start).next_back() {
            Some(mark) if quotes > 0 => {
                range.start - mark - 1 - usize::from(range.start > mark + 1)
            }
            _ => range.start - start,
        };
        let is_alone = quotes == 0 && self.count(NodeKind::List) == 0;
        let mut kept = Vec::new();
        if keeps == Keeps::AllColumns && is_alone {
            // Of one that starts after text, no column shows.
            let before = source.get(start..range.start).unwrap_or_default();
            let starts_line = before.trim_matches(BLANKS).is_empty();
            kept.push(if starts_line {
                column.to_string()
            } else {
                String::new()
            });
        }
        for (index, line) in self.lines.iter().enumerate().take(last + 1).skip(first) {
            let start = if index == first {
                range.start
            } else {
                line.start
            };
            let end = line.end.min(range.end);
            let mut text = source.get(start..end).unwrap_or_default();
            if index > first && keeps != Keeps::All {
                let marks = self.marks.range(start..end.max(start));
                if let Some(mark) = marks.take(quotes).last() {
                    text = source.get(mark + 1..end).unwrap_or_default();
                    text = text.strip_prefix(' ').unwrap_or(text);
                }
            }
            let text = text.trim_end_matches(BLANKS);
            let words = text.trim_start_matches(BLANKS);
            let columns = text.len() - words.len();
            kept.push(match keeps {
                Keeps::All => text.to_owned(),
                Keeps::Text => words.to_owned(),
                _ if words.is_empty() => String::new(),
                _ if index == first => format!("{columns} {words}"),
                Keeps::AllColumns if is_alone => format!("{columns} {words}"),
                // One that is further out than the first is not the same as one below it.
                Keeps::AllColumns if columns < column => format!("-{} {words}", column - columns),
                _ => format!("{} {words}", columns.saturating_sub(column)),
            });
        }
        kept
    }
}

/// What is kept of the lines of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keeps {
    All,
    /// All but the white space that a line starts with, and the marks of quotes there.
    Text,
    /// The same, and how much further in than the first line each is.
    Columns,
    /// The same for HTML, whose text can show all of its columns.
    AllColumns,
}

/// Whether a line starts with the marker of an item.
fn is_item(line: &str) -> bool {
    let marker = line.split(BLANKS).next().unwrap_or_default();
    let number = marker.trim_end_matches(['.', ')']);
    let is_number = number.len() + 1 == marker.len()
        && !number.is_empty()
        && number.chars().all(|digit| digit.is_ascii_digit());
    is_number || ["-", "+", "*"].contains(&marker)
}

/// The names of the HTML tags whose text shows its white space.
const PREFORMATTED: [&str; 4] = ["pre", "textarea", "xmp", "listing"];

/// Whether text whose white space shows goes on after some HTML in lower case.
fn is_preformatted_after(html: &str, before: bool) -> bool {
    let mut is_open = before;
    for tag in html.split('<').skip(1) {
        let name = tag.trim_start_matches('/');
        if PREFORMATTED.iter().any(|other| name.starts_with(other)) {
            is_open = !tag.starts_with('/');
        }
    }
    is_open
}

/// Whether a node is an HTML tag that starts text whose white space shows.
fn is_preformatted(node: DocNode<'_>) -> bool {
    let text = node.text().to_ascii_lowercase();
    let mut name = text.split(|character: char| !character.is_ascii_alphanumeric());
    node.kind() == NodeKind::HtmlInline
        && PREFORMATTED.contains(&name.nth(1).unwrap_or_default())
        && !text.starts_with("</")
}

fn is_block(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Description
            | NodeKind::BlockTag
            | NodeKind::Paragraph
            | NodeKind::Heading
            | NodeKind::BlockQuote
            | NodeKind::List
            | NodeKind::ListItem
            | NodeKind::CodeBlock
            | NodeKind::HtmlBlock
            | NodeKind::ThematicBreak
            | NodeKind::Table
            | NodeKind::TableRow
            | NodeKind::LinkDefinition
    )
}
