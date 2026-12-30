//! What the layout of a Markdown documentation comment has to keep.
//!
//! The rules are those of [`doc_comments`](crate::doc_comments) for a comment between `/**` and `*/`. Two
//! comments are the same when the parser finds the same blocks in both, with the same words in each. The
//! lines of code and of HTML have to be the same too, and how far in they are.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::iter::successors;
use std::ops::Range;

use ferrocup_java_doc::{
    ChildrenWithPieces, DocComment, DocElement, DocNode, DocPiece, NodeKind, PieceKind,
    parse_markdown,
};
use ferrocup_java_syntax::{
    DocCommentForm, DocCommentTokens, SyntaxKind, SyntaxToken, SyntaxTree, TokenId, doc_comment,
};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::doc_comments::{
    BLANKS, Part, TagSpace, has_changing_space, is_exact, name, sort, text_of,
};
use crate::entries::{
    comment_lines_before, ends_with_a_break_before, follows_open_escape, hides_space,
    is_item_without_text, is_last_line, is_layout, with_escapes_read,
};

/// What a token is to the documentation of a file, as a `///` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DocLine {
    /// A line of a comment that documents a declaration, which is what the JDK reads.
    Read,
    /// One that counts as documentation only because of an escape in the file.
    Counted,
    /// One that says nothing, or no such line.
    Other,
}

/// The `///` lines of a file that count as documentation.
pub(crate) struct Documentation {
    /// The first and the last line of each run that documents a declaration, by the first.
    runs: BTreeMap<TokenId, TokenId>,
    /// Whether every line counts. So it is in a file with white space that is an escape, which is a part of
    /// the program, and which the style can bring other lines beside.
    are_all: bool,
}

impl Documentation {
    /// Reads a file. Nothing counts before Java 23 (JEP 467).
    pub(crate) fn of(tree: &SyntaxTree) -> Self {
        if tree.version() < JavaVersion::JAVA_23 {
            return Self {
                runs: BTreeMap::new(),
                are_all: false,
            };
        }
        let runs = tree.root().descendants();
        let runs = runs
            .filter_map(|node| doc_comment(node.id(), tree))
            .filter(|run| run.form() == DocCommentForm::Markdown)
            .map(|run| (run.first(), run.last()))
            .collect();
        let are_all = tree.tokens().any(|token| {
            [SyntaxKind::Whitespace, SyntaxKind::LineTerminator].contains(&token.kind())
                && !is_layout(token)
        });
        Self { runs, are_all }
    }

    /// What a token is as a `///` line.
    pub(crate) fn line(&self, token: SyntaxToken<'_>) -> DocLine {
        let before = self.runs.range(..=token.id()).next_back();
        if token.kind() != SyntaxKind::DocLineComment {
            DocLine::Other
        } else if before.is_some_and(|(_, last)| token.id() <= *last) {
            DocLine::Read
        } else if self.are_all {
            DocLine::Counted
        } else {
            DocLine::Other
        }
    }
}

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
    let is_unusual = |token: SyntaxToken<'_>| {
        let text = text_of(token);
        let text = text.strip_prefix("///").unwrap_or(&text);
        text.contains(['\u{B}', '\u{C}'])
            || text.trim_end_matches(BLANKS).contains('\t')
            || has_changing_space(text)
            || has_space_that_counts(text, token)
    };
    let is_wrong =
        |node: DocNode<'_>| node.kind() == NodeKind::Erroneous && !node.text().starts_with("{@");
    if run.tokens(tree).any(is_unusual) || comment.nodes().any(is_wrong) {
        return None;
    }
    let lines = lines_of(&comment);
    let mut said = Said {
        comment: &comment,
        version: tree.version(),
        last_far_line: last_far_line(&comment, &lines),
        has_far_lines: false,
        lines,
        marks: marks_of(&comment),
        tag_ends: BTreeMap::new(),
        block_tags: Vec::new(),
        parts: vec![Part::default()],
        open: Vec::new(),
        before: Before::Start,
        break_end: 0,
        last_line: 0,
        description: 0,
        is_preformatted: false,
    };
    said.find_tag_ends();
    let block_tags = comment
        .nodes()
        .filter(|node| node.kind() == NodeKind::BlockTag);
    said.block_tags = block_tags
        .map(|node| node.range().to_usize().start)
        .collect();
    said.read();
    let mut parts = said.parts;
    if let Some(description) = parts.first_mut() {
        let _ = write!(
            description.content,
            "{}\nbrackets {}",
            cuts(&comment, &said.lines),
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

/// Whether a line ends in white space that is hidden from the JDK, or that is after a marker alone. It has to
/// stay, so the style only moves such a comment. A backslash alone goes on hiding a space when its line is
/// joined to the next, and at the end of the comment nothing is joined to it.
fn has_space_that_counts(line: &str, token: SyntaxToken<'_>) -> bool {
    let line = with_escapes_read(line);
    let text = line.trim_end_matches(BLANKS);
    text.len() < line.len()
        && (is_item_without_text(text, comment_lines_before(token))
            || text.is_empty() && follows_open_escape(token)
            || hides_space(text) && !text.ends_with('\\')
            || text.ends_with(['\\', '{']) && is_last_line(token))
}

/// Marks at the start of a line that can end the first sentence. The JDK takes a `.` for one in brackets.
const MARKS: [char; 8] = ['*', '_', '+', '-', '=', '#', '>', '.'];

/// Where the lines of the description are cut, as far as `javadoc` may take its summary from it.
///
/// The JDK ends the first sentence at an empty line, or before a line that starts with one of some marks, but
/// not always at the first one. So each of those is a cut that has to stay, up to the first empty line outside
/// of an inline tag. All of the description counts when the sentence can go on after that: when the comment
/// starts with an empty line, or when a tag or a reference is the last on a line and a cut is next.
fn cuts(comment: &DocComment, lines: &[Range<usize>]) -> String {
    let mut nodes = comment.nodes();
    let end = nodes.find(|node| node.kind() == NodeKind::BlockTag);
    let end = end.map_or(usize::MAX, |tag| tag.range().to_usize().start);
    let source = comment.source().as_str();
    let mut texts: Vec<(usize, &str)> = lines
        .iter()
        .take_while(|line| line.start < end)
        .map(|line| (line.start, source.get(line.clone()).unwrap_or_default()))
        .map(|(start, text)| (start, text.trim_end_matches(BLANKS)))
        .collect();
    while texts.pop_if(|(_, text)| text.is_empty()).is_some() {}

    let is_cut = |text: &str| {
        let words = text.trim_start_matches(BLANKS);
        words.is_empty() || words.starts_with(MARKS)
    };
    let tags = comment.nodes().filter(|node| {
        let is_open = node.kind() == NodeKind::Erroneous && node.text().starts_with("{@");
        is_open || node.kind() == NodeKind::InlineTag
    });
    let tags: Vec<Range<usize>> = tags.map(|tag| tag.range().to_usize()).collect();
    let mut tags = tags.iter().peekable();
    let mut tag_end = 0;
    let mut goes_on = texts.first().is_some_and(|(_, text)| text.is_empty());
    let mut last = "";
    // How many lines count.
    let mut count = texts.len();
    for (index, (start, text)) in texts.iter().enumerate() {
        while let Some(tag) = tags.next_if(|tag| tag.start < *start) {
            tag_end = tag_end.max(tag.end);
        }
        goes_on |= last.ends_with(['}', ']']) && is_cut(text);
        if goes_on {
            break;
        }
        if text.is_empty() && tag_end <= *start {
            // The empty lines right after it count too.
            let after = texts.iter().skip(index);
            count = index + after.take_while(|(_, text)| text.is_empty()).count();
            break;
        }
        last = text;
    }

    let mut cuts = String::from("\ncuts");
    let mut before = 0;
    for (_, text) in texts.iter().take(count) {
        let words = text.trim_start_matches(BLANKS);
        if is_cut(text) {
            // The JDK takes no mark that is four columns in.
            let far = if text.len() - words.len() > 3 {
                "far "
            } else {
                ""
            };
            let mark = words.chars().next().map_or_else(String::new, String::from);
            let _ = write!(cuts, " {before}:{far}{mark}");
        }
        before += words.split(BLANKS).map(str::len).sum::<usize>();
    }
    cuts
}

/// Stands for a character of code.
const CODE: char = '\u{FFFC}';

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

/// Where the marks of quotes start: each `>` in a quote that is a mark, with nothing but other marks before it
/// on its line. Outside of a quote, one there ends the type arguments of a name.
fn marks_of(comment: &DocComment) -> BTreeSet<usize> {
    let quotes = comment
        .nodes()
        .filter(|node| node.kind() == NodeKind::BlockQuote);
    let quotes: Vec<Range<usize>> = quotes.map(|quote| quote.range().to_usize()).collect();
    let mut marks = BTreeSet::new();
    let mut is_at_start = true;
    for piece in comment.pieces() {
        let is_mark = piece.kind() == PieceKind::Mark;
        let is_other = is_mark || piece.kind().is_frame() || piece.kind() == PieceKind::Whitespace;
        is_at_start = piece.kind() == PieceKind::LineBreak || is_at_start && is_other;
        let start = piece.range().to_usize().start;
        if is_at_start && is_mark && quotes.iter().any(|quote| quote.contains(&start)) {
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

/// The last line with text that is four or more columns in.
fn last_far_line(comment: &DocComment, lines: &[Range<usize>]) -> Option<usize> {
    let source = comment.source().as_str();
    lines
        .iter()
        .rposition(|line| source.get(line.clone()).is_some_and(is_far))
}

/// Whether a line has text that is four or more columns in.
fn is_far(line: &str) -> bool {
    let text = line.trim_start_matches(BLANKS);
    !text.is_empty() && line.len() - text.len() > 3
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
    /// The last line with text that is four or more columns in.
    last_far_line: Option<usize>,
    /// Whether it was written which lines have such text.
    has_far_lines: bool,
    /// Where the marks of quotes start.
    marks: BTreeSet<usize>,
    parts: Vec<Part>,
    /// For each line on which an inline tag of several lines starts, the last one that such a tag ends on.
    tag_ends: BTreeMap<usize, usize>,
    /// Where each block tag starts, in order.
    block_tags: Vec<usize>,
    /// The kinds of the nodes that are open.
    open: Vec<NodeKind>,
    before: Before,
    /// Where the last `<br>` ends.
    break_end: usize,
    /// The line of the last text.
    last_line: usize,
    /// Where the last description starts, of the comment or of a tag.
    description: usize,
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

    fn find_tag_ends(&mut self) {
        let is_tag = |node: &DocNode<'_>| node.kind() == NodeKind::InlineTag;
        for tag in self.comment.nodes().filter(is_tag) {
            let range = tag.range().to_usize();
            let (first, last) = (self.line_at(range.start), self.line_at(range.end));
            if first < last {
                let end = self.tag_ends.entry(first).or_insert(last);
                *end = last.max(*end);
            }
        }
    }

    fn read(&mut self) {
        let root = self.comment.root();
        let mut rest = vec![root.children_with_pieces()];
        while let Some(children) = rest.last_mut() {
            let next = children.next();
            let after = children.clone();
            match next {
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
                        self.description = node.range().to_usize().start;
                        self.write("(");
                        self.open.push(node.kind());
                        rest.push(node.children_with_pieces());
                    } else if self.enter(node, &after) {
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

    /// Writes which of the lines after the last one have text that is four or more columns in, when there is one
    /// and this is in an item. A snippet ends the item to the JDK, so that text is code.
    fn write_far_line(&mut self) {
        let is_before_far_line = self.last_far_line.is_some_and(|line| line > self.last_line);
        if self.count(NodeKind::ListItem) == 0 || !is_before_far_line {
            return;
        }
        self.write(" far");
        // Those after the first place that this is written for are all there are after a later one.
        if std::mem::replace(&mut self.has_far_lines, true) {
            return;
        }
        let source = self.comment.source().as_str();
        let lines = self.lines.iter().skip(self.last_line + 1);
        let lines = lines.filter_map(|line| source.get(line.clone()));
        let lines = lines.filter(|line| !line.trim_matches(BLANKS).is_empty());
        let are_far: String = lines
            .map(|line| if is_far(line) { '>' } else { '.' })
            .collect();
        self.write(&are_far);
    }

    /// Writes what is after a tag or a link that the page can have a block for: the rest of its line,
    /// which is no Markdown to the JDK, and whether the next line can start something else than text.
    fn write_around_block(&mut self, at: usize) {
        let mut last = self.line_at(at);
        // The JDK takes all of a later tag for a part of the line.
        while let Some(end) = self.tag_ends.get(&last) {
            last = *end;
        }
        let end = self.lines.get(last).map_or(at, |line| line.end);
        // A block tag there is one to the JDK, and no part of the line.
        let next = self.block_tags.partition_point(|start| *start < at);
        let end = self
            .block_tags
            .get(next)
            .map_or(end, |&start| start.min(end));
        let after = self.comment.source().as_str().get(at..end);
        let after: Vec<&str> = after
            .unwrap_or_default()
            .split(['\r', '\n'])
            .map(|line| line.trim_matches(BLANKS))
            .map(|line| {
                line.strip_prefix("///")
                    .unwrap_or(line)
                    .trim_matches(BLANKS)
            })
            .filter(|line| !line.is_empty())
            .collect();
        self.write("\nbeside ");
        self.write(&after.join("\n"));
        let last_line = std::mem::replace(&mut self.last_line, last);
        self.write_start_of_block();
        self.write_far_line();
        self.last_line = last_line;
        self.write("\n");
    }

    /// Writes where the lines end that come after a line break in a paragraph and end in a mark. The JDK
    /// can break the line on the page there too.
    fn write_ends_after_break(&mut self, paragraph: DocNode<'t>) {
        // The JDK reads the text of an inline tag apart, so a line break in one says nothing of what is after it.
        let mut tag_end = 0;
        let mut breaks = paragraph.descendants().filter(|node| {
            let node_range = node.range().to_usize();
            let is_in_tag = node_range.start < tag_end;
            if node.kind() == NodeKind::InlineTag {
                tag_end = tag_end.max(node_range.end);
            }
            node.kind() == NodeKind::HardBreak && !is_in_tag
        });
        let Some(first) = breaks.next() else {
            return;
        };
        let range = first.range().to_usize().end..paragraph.range().to_usize().end;
        let mut before = 0;
        let mut at = self.line_at(range.start);
        let mut ends = String::from("\nends");
        // The end of a line in one of these is no end of a line of the paragraph.
        let span = |node: DocNode<'_>| match node.kind() {
            NodeKind::CodeSpan | NodeKind::HtmlInline | NodeKind::InlineTag => {
                Some(node.range().to_usize())
            }
            _ => address(node),
        };
        let mut spans: Vec<_> = paragraph.descendants().filter_map(span).collect();
        // What is in the brackets of a link comes after the link, and before its address.
        spans.sort_unstable_by_key(|span| span.start);
        let mut spans = spans.into_iter().peekable();
        let mut span_end = 0;
        let mut lines = self.kept_lines(&range, Keeps::Text).into_iter().peekable();
        while let Some(line) = lines.next() {
            before += line.split(BLANKS).map(str::len).sum::<usize>();
            let is_letter = |last: char| last.is_alphanumeric() || matches!(last, '.' | ',');
            let read = with_escapes_read(&line);
            // After a backslash a character is no text to the JDK.
            let ends_in_text =
                read.ends_with(is_letter) && !read.ends_with("\\.") && !read.ends_with("\\,");
            if lines.peek().is_some() && !line.is_empty() && !ends_in_text {
                let _ = write!(ends, " {before}");
                let line_end = self.lines.get(at).map_or(0, |line| line.end);
                while let Some(span) = spans.next_if(|span| span.start < line_end) {
                    span_end = span_end.max(span.end);
                }
                if span_end <= line_end && self.has_space_after_break(at) {
                    ends.push('s');
                }
            }
            at += 1;
        }
        self.write(&ends);
    }

    /// Whether white space after the last mark of a line keeps the JDK from ending the line on the page.
    fn has_space_after_break(&self, at: usize) -> bool {
        let text = |line: &Range<usize>| {
            let line = self.comment.source().as_str().get(line.clone());
            line.map(with_escapes_read)
        };
        let before = self.lines.get(..at).unwrap_or_default();
        let before = before.iter().rev().filter_map(text);
        self.lines.get(at).and_then(text).is_some_and(|line| {
            let end = line.trim_end_matches(BLANKS);
            end.len() < line.len() && ends_with_a_break_before(end, before)
        })
    }

    /// Whether a place is in an inline tag, with text before it on its line. How far in it is says where the
    /// tag is on that line.
    fn is_after_text_of_a_tag(&self, at: usize) -> bool {
        let line = self.lines.get(self.line_at(at));
        let before = line.and_then(|line| self.comment.source().as_str().get(line.start..at));
        self.count(NodeKind::InlineTag) > 0
            && before.is_some_and(|before| !before.trim_matches(BLANKS).is_empty())
    }

    /// Whether the lines of a node show on the page as they are.
    fn shows_lines(&self, node: DocNode<'_>) -> bool {
        self.is_preformatted || node.descendants().any(is_preformatted)
    }

    /// Writes whether what can be a block in a paragraph in an item, or a line after that, starts further out
    /// than the paragraph. For the JDK it is no part of the item then.
    fn write_outside(&mut self, paragraph: DocNode<'t>) {
        let mut nodes = paragraph.descendants();
        let Some(block) = nodes.find(|node| ends_item(*node)) else {
            return;
        };
        let mut blocks = vec![block.range().to_usize()];
        let others = nodes.filter(|node| ends_item(*node));
        blocks.extend(others.map(|node| node.range().to_usize()));
        let source = self.comment.source().as_str();
        let range = paragraph.range().to_usize();
        let place = |line: &Range<usize>| {
            let text = source.get(line.clone()).unwrap_or_default();
            let words = text.trim_start_matches([' ', '>']);
            line.start + text.len() - words.len()
        };
        let first = self.line_at(range.start);
        let column = self
            .lines
            .get(first)
            .map_or(0, |line| range.start - line.start);
        let after = first.max(
            self.line_at(block.range().to_usize().start)
                .saturating_sub(1),
        ) + 1;
        let last = self.line_at(range.end);
        let mut lines = self.lines.iter().take(last + 1).skip(after);
        let is_outside = lines.any(|line| {
            let place = place(line);
            let index = blocks.partition_point(|block| block.end <= place);
            let is_in_block = blocks.get(index).is_some_and(|block| block.start < place);
            !is_in_block && place - line.start < column
        });
        if is_outside {
            self.write("\noutside");
        }
    }

    /// Writes the line after the last one when the JDK could start a block there, though the parser reads it as
    /// text.
    fn write_start_of_block(&mut self) {
        let line = self.lines.get(self.last_line + 1).cloned();
        if self.count(NodeKind::BlockQuote) > 0
            && let Some(line) = line.clone()
        {
            // The JDK ends the quote before it.
            let marks = self.marks.range(line).count();
            let _ = self
                .parts
                .last_mut()
                .map(|part| write!(part.content, " {marks}"));
        }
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

    /// Writes what the JDK takes from the place of a node. `rest` is what follows it in its parent.
    fn write_places(&mut self, node: DocNode<'t>, rest: &ChildrenWithPieces<'t>) {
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
        if kind == NodeKind::Paragraph && self.count(NodeKind::ListItem) > 0 {
            self.write_outside(node);
        }
        if kind == NodeKind::HtmlBlock && !self.is_after_text_of_a_tag(range.start) {
            // The page can show how much further in it is than the text of the item or the quote.
            let item = node
                .parent()
                .filter(|parent| parent.kind() == NodeKind::ListItem);
            let text = item.and_then(|item| item.children().next());
            let around = text.map_or(0, |text| self.column_at(text.range().to_usize().start));
            let column = self.column_at(range.start).saturating_sub(around);
            let _ = self
                .parts
                .last_mut()
                .map(|part| write!(part.content, "\nfrom {column}"));
        }
        if kind == NodeKind::Paragraph {
            self.write_ends_after_break(node);
        }
        if kind == NodeKind::Heading && hides_tags(node) {
            self.write_far_line();
        }
        // The JDK reads the tags in code right after these, and not after an empty line.
        let next = self.lines.get(self.line_at(range.end) + 1);
        let next = next.and_then(|line| self.comment.source().as_str().get(line.clone()));
        let is_before_code = next.is_some_and(|line| is_far(line.trim_start_matches('>')));
        if is_before_code
            && (kind == NodeKind::Table || kind == NodeKind::Heading && hides_tags(node))
        {
            self.write(" before code");
        }
        let is_node = |next| matches!(next, DocElement::Node(_));
        if kind == NodeKind::Paragraph
            && self.count(NodeKind::BlockTag) > 0
            && rest.clone().any(is_node)
        {
            // What is after such a line, which is text, can be in an item for the JDK.
            let lines = self.kept_lines(&range, Keeps::Text).into_iter().skip(1);
            for line in lines.filter(|line| is_item(line)) {
                self.write(&line);
                self.write("\n");
            }
        }
    }

    /// Writes the start of a node, and all of one whose lines are kept. Gives whether what is in it is
    /// still to be read. `rest` is what follows it in its parent.
    fn enter(&mut self, node: DocNode<'t>, rest: &ChildrenWithPieces<'t>) -> bool {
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
        self.write_places(node, rest);
        if may_show_block(node) {
            self.write_around_block(range.end);
        }
        let keeps = match kind {
            // The white space of the text in it shows, but for what starts a line of a heading outside of
            // `{@literal` and `{@code`.
            NodeKind::Heading if self.shows_lines(node) => Some(Keeps::Text),
            NodeKind::Paragraph if self.shows_lines(node) => Some(Keeps::All),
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
        let text = self.write_space_of_tag(node);
        if let Some(keeps) = keeps {
            self.write_lines(&text, keeps);
            if kind == NodeKind::Heading {
                self.write_copied(node);
            }
            if kind == NodeKind::CodeBlock && !has_end(node) {
                self.write("no end");
            }
            self.write(")");
            // White space after a `<br>` shows nowhere.
            let tag = node.text().to_ascii_lowercase();
            let tag_name = tag.split(['<', '/', '>', ' ', '\r', '\n']).nth(1);
            self.before = if is_block(kind) {
                Before::Start
            } else if kind == NodeKind::HtmlInline && tag_name == Some("br") {
                self.break_end = range.end;
                Before::TextAndSpace
            } else {
                Before::Text
            };
            self.last_line = self.line_at(range.end);
            // A heading or a table can start such text too.
            if is_block(kind) && kind != NodeKind::CodeBlock || kind == NodeKind::HtmlInline {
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
        // The white space in a title shows.
        if let Some(address) = address(node) {
            self.write_lines(&address, Keeps::Text);
        }
        true
    }

    /// Writes how `{@code` or `{@literal` starts, where the page shows it or one space says the same. Gives
    /// what is left of the node.
    fn write_space_of_tag(&mut self, node: DocNode<'t>) -> Range<usize> {
        let range = node.range().to_usize();
        let Some(space) = TagSpace::of(node) else {
            return range;
        };
        let source = self.comment.source().as_str();
        let line = self.lines.get(self.line_at(range.start));
        let before = line.and_then(|line| source.get(line.start..range.start));
        let is_after_space = self.before == Before::Start
            || self.break_end == range.start
            || before.is_none_or(|before| before.is_empty() || before.ends_with(BLANKS))
            // Right after the mark of a quote it starts the text of its line.
            || range.start.checked_sub(1).is_some_and(|mark| self.marks.contains(&mark));
        // The mark of a quote would be a part of the text.
        if space.may_be_one_space(is_after_space) && self.count(NodeKind::BlockQuote) == 0 {
            self.write("{@code ");
            return space.range.end..range.end;
        }
        if let Some(shown) = space.shown(source, is_after_space) {
            self.write(&format!("{shown:?} "));
        }
        range
    }

    /// How far in a place is on its line, in the quotes. The space after a mark is a part of it.
    fn column_at(&self, at: usize) -> usize {
        let line = self.lines.get(self.line_at(at));
        let start = line.map_or(at, |line| line.start);
        match self.marks.range(start..at).next_back() {
            Some(mark) if self.count(NodeKind::BlockQuote) > 0 => {
                let inside = self.comment.source().as_str().get(mark + 1..at);
                let inside = inside.unwrap_or_default();
                inside.strip_prefix(' ').unwrap_or(inside).len()
            }
            _ => at - start,
        }
    }

    /// Writes each of the lines of a part of the comment.
    fn write_lines(&mut self, range: &Range<usize>, keeps: Keeps) {
        for line in self.kept_lines(range, keeps) {
            self.write(&line);
            self.write("\n");
        }
    }

    /// Writes the lines of the tags in a heading whose white space the page can show.
    fn write_copied(&mut self, heading: DocNode<'t>) {
        let is_copied = |node: &DocNode<'_>| {
            node.kind() == NodeKind::InlineTag && matches!(name(*node), "literal" | "code")
        };
        for tag in heading.descendants().filter(is_copied) {
            self.write_lines(&tag.range().to_usize(), Keeps::All);
        }
    }

    /// The lines of a part of the comment, without the white space that ends each.
    fn kept_lines(&self, range: &Range<usize>, keeps: Keeps) -> Vec<String> {
        let source = self.comment.source().as_str();
        let quotes = self.count(NodeKind::BlockQuote);
        let first = self.line_at(range.start);
        let last = self.line_at(range.end);
        let start = self.lines.get(first).map_or(range.start, |line| line.start);
        let mut column = self.column_at(range.start);
        // To the JDK, code on the line of a tag is as far in as it is in the description.
        if keeps == Keeps::Columns && quotes == 0 && self.line_at(self.description) == first {
            column = column.min(range.start.saturating_sub(self.description));
        }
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

/// Whether a heading with a `#` has an inline tag after which, in an item, the JDK takes text that is four
/// columns in for code when it looks for tags. The tags that are left out here were seen to do no such thing.
fn hides_tags(heading: DocNode<'_>) -> bool {
    let others = ["code", "docRoot", "literal", "systemProperty", "value"];
    let mut tags = heading
        .descendants()
        .filter(|node| node.kind() == NodeKind::InlineTag);
    heading.text().starts_with('#') && tags.any(|tag| !others.contains(&name(tag)))
}

/// Whether the last line of code is the fence that ends it. Four columns in, it is one of the lines of the code.
fn has_end(code: DocNode<'_>) -> bool {
    let kinds = code.pieces().map(DocPiece::kind);
    let blank = [PieceKind::LineBreak, PieceKind::Whitespace];
    let mut kinds = kinds.filter(|kind| !kind.is_frame() && !blank.contains(kind));
    let first = kinds.next();
    first == Some(PieceKind::Mark) && kinds.last() == first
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

/// The HTML elements that are a part of a line of text.
const PHRASES: [&str; 22] = [
    "a", "abbr", "b", "bdi", "bdo", "br", "cite", "code", "em", "i", "img", "kbd", "mark", "q",
    "s", "samp", "small", "span", "strong", "sub", "sup", "u",
];

/// The inline tags for which the page has what is written in them, or a word or two.
const KNOWN: [&str; 10] = [
    "code",
    "literal",
    "link",
    "linkplain",
    "value",
    "docRoot",
    "index",
    "summary",
    "return",
    "systemProperty",
];

/// Whether what the page shows for a node can have a block in it, so that the JDK reads the text after it in
/// another way. This does not ask about a snippet, which is always one.
fn may_show_block(node: DocNode<'_>) -> bool {
    let is_shown = match node.kind() {
        NodeKind::InlineTag => name(node) != "snippet",
        // One to a program element. The JDK reads any other link itself.
        NodeKind::Link => node
            .children()
            .any(|child| child.kind() == NodeKind::Reference),
        _ => false,
    };
    is_shown && (has_empty_line(node.text()) || node.descendants().any(is_no_text))
}

/// Whether a node ends the item that it is in, for the JDK.
fn ends_item(node: DocNode<'_>) -> bool {
    node.kind() == NodeKind::InlineTag && name(node) == "snippet" || may_show_block(node)
}

/// Whether a part of a tag or a link is something else than text in a line, or may be. No one can say of
/// the comment that is inherited, or of what a tag that the JDK does not know is made into.
fn is_no_text(node: DocNode<'_>) -> bool {
    match node.kind() {
        NodeKind::InlineTag => !KNOWN.contains(&name(node)),
        NodeKind::HtmlInline => has_block_element(node.text()),
        kind => !matches!(
            kind,
            NodeKind::Description
                | NodeKind::Paragraph
                | NodeKind::Reference
                | NodeKind::Link
                | NodeKind::Image
                | NodeKind::Autolink
                | NodeKind::Emphasis
                | NodeKind::Strong
                | NodeKind::CodeSpan
                | NodeKind::HardBreak
                | NodeKind::BackslashEscape
                | NodeKind::Entity
        ),
    }
}

/// Whether one of the lines of some text has nothing on it but what each line of a comment starts with.
fn has_empty_line(text: &str) -> bool {
    let text = text.replace("\r\n", "\n");
    let mut lines = text.split(['\r', '\n']).skip(1);
    lines.any(|line| {
        let line = line.trim_matches(BLANKS);
        line.strip_prefix("///")
            .unwrap_or(line)
            .trim_matches(BLANKS)
            .is_empty()
    })
}

/// Whether HTML has an element that may not be a part of a line. A comment has none.
fn has_block_element(html: &str) -> bool {
    let html = html.to_ascii_lowercase();
    html.split('<').skip(1).any(|tag| {
        let tag = tag.trim_start_matches('/');
        let end =
            tag.find(|character: char| !character.is_ascii_alphanumeric() && character != '-');
        let name = tag.get(..end.unwrap_or(tag.len())).unwrap_or_default();
        !name.is_empty() && !name.starts_with('-') && !PHRASES.contains(&name)
    })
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

/// Where the address and the title of a link or an image are, from the end of the text in its brackets on.
fn address(node: DocNode<'_>) -> Option<Range<usize>> {
    if !matches!(node.kind(), NodeKind::Link | NodeKind::Image) {
        return None;
    }
    // An image in the brackets has its own.
    let children = node.children().map(|child| child.range().to_usize());
    let mut children = children.peekable();
    let start = node.pieces().find(|piece| {
        let at = piece.range().to_usize().start;
        while children.next_if(|child| child.end <= at).is_some() {}
        piece.text() == "](" && children.peek().is_none_or(|child| at < child.start)
    })?;
    Some(start.range().to_usize().start..node.range().to_usize().end)
}
