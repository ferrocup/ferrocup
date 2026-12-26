//! What is wrong in a comment. It is no syntax error of the file, and nothing here shows it.

use std::fmt;

use ferrocup_text::TextRange;

/// Something wrong in a comment, and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocProblem {
    /// What is wrong.
    pub kind: DocProblemKind,
    /// Where it is, as offsets into the text of the file.
    pub range: TextRange,
}

/// What is wrong in a comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DocProblemKind {
    /// An inline tag has no `}`.
    UnclosedInlineTag,
    /// An `@` that starts a tag has no name after it.
    MissingTagName,
    /// A tag has nothing where it needs something, such as a name after `@param`.
    MissingArgument,
    /// A tag holds something that it does not take.
    UnexpectedContent,
    /// An inline tag is written as a block tag, or a block tag as an inline one.
    MisplacedTag,
    /// A `<` or a `>` belongs to no HTML that can be read.
    MalformedHtml,
    /// An `&` starts no entity.
    MalformedEntity,
    /// A reference to a program element cannot be read.
    MalformedReference,
    /// Tags are nested deeper than the limit.
    NestingTooDeep,
}

impl fmt::Display for DocProblemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnclosedInlineTag => "the inline tag is not closed",
            Self::MissingTagName => "the tag has no name",
            Self::MissingArgument => "the tag needs something after its name",
            Self::UnexpectedContent => "the tag does not take this",
            Self::MisplacedTag => "the tag cannot be written in this form",
            Self::MalformedHtml => "the HTML cannot be read",
            Self::MalformedEntity => "the `&` starts no entity",
            Self::MalformedReference => "the reference cannot be read",
            Self::NestingTooDeep => "the tags are nested too deeply",
        })
    }
}
