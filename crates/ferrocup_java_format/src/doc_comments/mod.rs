//! The layout of the text of a documentation comment.
//!
//! Where its lines break depends on the column that the comment lands on, which only the printer
//! knows. So the work is in two steps:
//!
//! - **The draft,** once for each comment: [`draft`] reads the comment and cuts it into paragraphs
//!   of words, with the indent of each paragraph and with what may stand between two words.
//! - **The fill,** when the comment is printed: [`FilledComment::lines`] breaks each paragraph where
//!   the next word does not fit.
//!
//! A draft is used to change a file only if it reads back ([`Draft::reads_back`]). The printer asks
//! when what it wrote is not what the file has. A comment that cannot be laid out safely is only
//! moved, like any block comment.
//!
//! `docs/design/format-style.md` has the rules, under "Documentation comments", and says what has to
//! stay the same, under "Formatting documentation comments".

mod content;
mod fill;
mod markdown;
mod structure;
mod tag_starts;
mod writer;

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use ferrocup_java_doc::{DocComment, parse_markdown, parse_traditional};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

use markdown::MarkdownLayout;
pub(crate) use structure::has_changing_space;

/// A documentation comment, cut into words. It holds places in the text of the file, and not the
/// words themselves.
///
/// Only [`draft`] and [`draft_markdown`] make one, so a layout rule cannot write text that is not in the
/// comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FilledComment {
    Traditional(TraditionalLayout),
    Markdown(MarkdownLayout),
}

impl FilledComment {
    /// What its first line starts with, and with it each line of a Markdown comment.
    pub(crate) fn mark(&self) -> &'static str {
        match self {
            Self::Traditional(_) => "/**",
            Self::Markdown(_) => "///",
        }
    }

    pub(crate) fn is_markdown(&self) -> bool {
        matches!(self, Self::Markdown(_))
    }

    /// The lines of the comment when it starts at `column`, each without the columns before its mark or
    /// its star. No line but one that has a single word, or copied text, is longer than `line_width`.
    pub(crate) fn lines(&self, source: &SourceText, column: u64, line_width: u64) -> Vec<String> {
        match self {
            Self::Traditional(layout) => layout.lines(source, column, line_width),
            Self::Markdown(layout) => layout.lines(source, column, line_width),
        }
    }

    /// The comment as it is read back: its lines broken as they are when it starts at `column`.
    ///
    /// Each later line but the last has at most one space before it, and not `column` of them: spaces before
    /// a star are margin, and those before `///` are outside the comment, so more of them say
    /// nothing. Where each word has a line, they were most of what was read. The last line has all
    /// of them, because those before `*/` are content, which the parser counts in its work limit.
    fn text(&self, source: &SourceText, column: u64, line_width: u64) -> String {
        let lines = self.lines(source, column, line_width);
        let Some((last, before)) = lines.split_last().filter(|(_, before)| !before.is_empty())
        else {
            return lines.concat();
        };
        let one = if column == 0 { "" } else { " " };
        let indent = " ".repeat(usize::try_from(column).unwrap_or_default());
        format!("{}\n{indent}{last}", before.join(&format!("\n{one}")))
    }
}

/// The layout of a comment between `/**` and `*/`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct TraditionalLayout {
    paragraphs: Vec<Paragraph>,
    /// Whether the comment has a block tag, which keeps it off one line.
    has_tags: bool,
    /// Whether a copied line has one space more after its star than its content says.
    ///
    /// From Java 25, the white space that all lines start with is no content, and each line that is
    /// not copied starts with one space.
    has_margin: bool,
}

/// Words that are filled together. The first starts a line.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Paragraph {
    /// Whether an empty line is before it.
    is_apart: bool,
    /// The columns before the first line, after the star and its space.
    indent: usize,
    /// The columns before the later lines.
    hanging: usize,
    words: Vec<Word>,
}

/// Text that is never broken.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Word {
    text: WordText,
    glue: Glue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum WordText {
    /// The lines of a word, as places in the file. All but copied text has one. The first goes on the
    /// line that the word is on, and each other is a line of its own.
    Source(Vec<Range<usize>>),
    /// The same, with each later line starting where the lines around it do.
    Moved(Vec<Range<usize>>),
    /// A marker that the style writes in its own way.
    Marker(&'static str),
}

/// What stands between a word and the one before it. For the first of a paragraph it says nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glue {
    /// A space, or a line break when the word does not fit.
    Space,
    /// A space, and never a line break: the word would be read as something else at the start of a
    /// line.
    Bound,
    /// Nothing.
    Tight,
    /// Nothing, or a line break when the word does not fit.
    Soft,
}

impl Glue {
    /// Whether a line may break here.
    fn can_break(self) -> bool {
        matches!(self, Self::Space | Self::Soft)
    }

    /// The width of what is written when the line does not break.
    fn width(self) -> usize {
        usize::from(matches!(self, Self::Space | Self::Bound))
    }
}

/// The columns that a comment is read back at: where its lines are longest, and where each has one
/// word.
const TRIED_COLUMNS: [u64; 2] = [0, 100];

/// The longest line of the comments that are read back.
const TRIED_WIDTH: u64 = 100;

/// The layout of a comment by the rules alone, with what it takes to try it.
#[derive(Clone)]
pub(crate) struct Draft {
    filled: FilledComment,
    comment: DocComment,
    version: JavaVersion,
    sorts_tags: bool,
}

/// Two drafts of a tree are the same when they give the same layout for the same comment.
impl PartialEq for Draft {
    fn eq(&self, other: &Self) -> bool {
        self.filled == other.filled && self.comment.range() == other.comment.range()
    }
}

impl Eq for Draft {}

impl fmt::Debug for Draft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.filled.fmt(formatter)
    }
}

impl Draft {
    pub(crate) fn filled(&self) -> &FilledComment {
        &self.filled
    }

    /// Where the comment starts in the file.
    pub(crate) fn start(&self) -> Offset {
        self.comment.range().start()
    }

    /// Whether the layout may change the file: at each of two columns, what it gives has to be read as
    /// the same content, and has to be laid out the same again. With `sorts_tags`, the content is that
    /// of the comment with its block tags in the order of the style.
    pub(crate) fn reads_back(&self) -> bool {
        #[cfg(test)]
        read_backs::add();
        let form = match self.filled {
            FilledComment::Traditional(_) => Form::Traditional,
            FilledComment::Markdown(_) => Form::Markdown,
        };
        form.reads_back(&self.comment, &self.filled, self.version, self.sorts_tags)
    }
}

/// The draft of the comment at `range`, or `None` for one that no rule lays out.
pub(crate) fn draft(
    source: &Arc<SourceText>,
    range: TextRange,
    version: JavaVersion,
    sorts_tags: bool,
) -> Option<Draft> {
    let comment = parse_traditional(source, range, version).ok()?;
    drafted(comment, Form::Traditional, version, sorts_tags)
}

/// The draft of a Markdown comment whose `///` comments are at `lines`, in the same way.
pub(crate) fn draft_markdown(
    source: &Arc<SourceText>,
    lines: &[TextRange],
    version: JavaVersion,
    sorts_tags: bool,
) -> Option<Draft> {
    let comment = parse_markdown(source, lines, version).ok()?;
    drafted(comment, Form::Markdown, version, sorts_tags)
}

fn drafted(
    comment: DocComment,
    form: Form,
    version: JavaVersion,
    sorts_tags: bool,
) -> Option<Draft> {
    let filled = form.lay_out(&comment, version, sorts_tags)?;
    Some(Draft {
        filled,
        comment,
        version,
        sorts_tags,
    })
}

/// The layout of the comment at `range`, if it reads back.
#[cfg(test)]
pub(crate) fn plan(
    source: &Arc<SourceText>,
    range: TextRange,
    version: JavaVersion,
    sorts_tags: bool,
) -> Option<FilledComment> {
    let draft = draft(source, range, version, sorts_tags)?;
    draft.reads_back().then_some(draft.filled)
}

/// How often a layout was read back on this thread, for the tests to count.
#[cfg(test)]
pub(crate) mod read_backs {
    use std::cell::Cell;

    thread_local! {
        static COUNT: Cell<u32> = const { Cell::new(0) };
    }

    pub(super) fn add() {
        COUNT.set(COUNT.get() + 1);
    }

    pub(crate) fn take() -> u32 {
        COUNT.take()
    }
}

/// How a comment is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Traditional,
    Markdown,
}

impl Form {
    /// Reads a text that is one comment.
    fn read(self, text: &str, version: JavaVersion) -> Option<DocComment> {
        let range =
            |start, end| TextRange::new(Offset::from_usize(start)?, Offset::from_usize(end)?);
        let source = Arc::new(SourceText::from_string(text.to_owned()).ok()?);
        if self == Self::Traditional {
            return parse_traditional(&source, range(0, text.len())?, version).ok();
        }
        let mut lines = Vec::new();
        let mut start = 0;
        for line in text.split('\n') {
            let end = start + line.len();
            lines.push(range(start + line.find("///")?, end)?);
            start = end + 1;
        }
        parse_markdown(&source, &lines, version).ok()
    }

    /// The layout of a comment by the rules alone.
    fn lay_out(
        self,
        comment: &DocComment,
        version: JavaVersion,
        sorts_tags: bool,
    ) -> Option<FilledComment> {
        if self == Self::Markdown {
            return markdown::lay_out(comment, version, sorts_tags).map(FilledComment::Markdown);
        }
        let mut structure = structure::Structure::of(comment, version)?;
        if sorts_tags {
            structure.sort_tags(comment.source());
        }
        writer::write(&structure).map(FilledComment::Traditional)
    }

    /// Whether what a layout of a comment gives is read as the same content, and laid out the same again.
    fn reads_back(
        self,
        comment: &DocComment,
        filled: &FilledComment,
        version: JavaVersion,
        sorts_tags: bool,
    ) -> bool {
        let content = self.content(comment, version, sorts_tags);
        TRIED_COLUMNS.iter().all(|&column| {
            let text = filled.text(comment.source(), column, TRIED_WIDTH);
            self.read(&text, version).is_some_and(|again| {
                self.content(&again, version, false) == content
                    && self
                        .lay_out(&again, version, sorts_tags)
                        .is_some_and(|filled| {
                            filled.text(again.source(), column, TRIED_WIDTH) == text
                        })
            })
        })
    }

    /// What a comment says, for two to be compared.
    fn content(self, comment: &DocComment, version: JavaVersion, sorts_tags: bool) -> String {
        match self {
            Self::Traditional => content::content(comment, version, sorts_tags),
            Self::Markdown => markdown::content(comment, version, sorts_tags),
        }
    }
}

/// The text of a file at some bytes of it.
fn slice(source: &SourceText, range: Range<usize>) -> &str {
    source.as_str().get(range).unwrap_or_default()
}

#[cfg(test)]
mod markdown_tests;
#[cfg(test)]
mod tests;
