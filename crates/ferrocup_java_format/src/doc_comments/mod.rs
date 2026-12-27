//! The layout of the text of a traditional documentation comment.
//!
//! Where its lines break depends on the column that the comment lands on, which only the printer
//! knows. So the work is in two steps:
//!
//! - **The plan,** once for each comment: [`plan`] reads the comment and cuts it into paragraphs of
//!   words, with the indent of each paragraph and with what may stand between two words. It gives
//!   nothing for a comment that cannot be laid out safely. That one is only moved, like any block
//!   comment.
//! - **The fill,** when the comment is printed: [`FilledComment::lines`] breaks each paragraph where
//!   the next word does not fit.
//!
//! `docs/design/format-style.md` has the rules, under "Documentation comments", and says what has to
//! stay the same, under "Formatting documentation comments".

mod content;
mod fill;
mod structure;
mod writer;

use std::ops::Range;
use std::sync::Arc;

use ferrocup_java_doc::{DocComment, parse_traditional};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

pub(crate) use structure::has_changing_space;

/// A documentation comment, cut into words. It holds places in the text of the file, and not the
/// words themselves.
///
/// Only [`plan`] makes one, so a layout rule cannot write text that is not in the comment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FilledComment {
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

/// The layout of the comment at `range`, or `None` for one that is only to be moved.
///
/// The layout is tried before it is used: at each of two columns, what it gives has to be read as the
/// same content, and has to be laid out the same again. With `sorts_tags`, the content is that of the
/// comment with its block tags in the order of the style.
pub(crate) fn plan(
    source: &Arc<SourceText>,
    range: TextRange,
    version: JavaVersion,
    sorts_tags: bool,
) -> Option<FilledComment> {
    let comment = parse_traditional(source, range, version).ok()?;
    let filled = lay_out(&comment, version, sorts_tags)?;
    reads_back(&comment, &filled, version, sorts_tags).then_some(filled)
}

/// Whether what a layout of a comment gives is read as the same content, and laid out the same again.
fn reads_back(
    comment: &DocComment,
    filled: &FilledComment,
    version: JavaVersion,
    sorts_tags: bool,
) -> bool {
    let source = comment.source();
    let content = content::content(comment, version, sorts_tags);
    TRIED_COLUMNS.iter().all(|&column| {
        let text = filled.text(source, column, TRIED_WIDTH);
        read(&text, version).is_some_and(|again| {
            content::content(&again, version, false) == content
                && lay_out(&again, version, sorts_tags)
                    .is_some_and(|filled| filled.text(again.source(), column, TRIED_WIDTH) == text)
        })
    })
}

/// Reads a text that is one comment.
fn read(text: &str, version: JavaVersion) -> Option<DocComment> {
    let end = Offset::from_usize(text.len())?;
    let range = TextRange::new(Offset::new(0), end)?;
    let source = Arc::new(SourceText::from_string(text.to_owned()).ok()?);
    parse_traditional(&source, range, version).ok()
}

/// The layout of a comment by the rules alone.
fn lay_out(comment: &DocComment, version: JavaVersion, sorts_tags: bool) -> Option<FilledComment> {
    let mut structure = structure::Structure::of(comment, version)?;
    if sorts_tags {
        structure.sort_tags(comment.source());
    }
    writer::write(&structure)
}

/// The text of a file at some bytes of it.
fn slice(source: &SourceText, range: Range<usize>) -> &str {
    source.as_str().get(range).unwrap_or_default()
}

#[cfg(test)]
mod tests;
