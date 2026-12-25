//! What can be wrong in a text, beside its tokens.

use std::fmt;

use ferrocup_text::TextRange;

/// Something wrong in a text, and the bytes it is about. A file with one has a syntax error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LexError {
    /// What is wrong.
    pub kind: LexErrorKind,
    /// The bytes it is about.
    pub range: TextRange,
}

/// What is wrong in a text. Its `Display` form says it, as part of a message to a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LexErrorKind {
    /// Characters that start no token.
    UnexpectedCharacters,
    /// A backslash that may start a Unicode escape and the `u` after it, without four hexadecimal
    /// digits (JLS 3.3). The range is what there is of the escape.
    MalformedUnicodeEscape,
    /// A `/*` comment that nothing closes (JLS 3.7). The range is its opening.
    UnclosedComment,
}

impl fmt::Display for LexErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::UnexpectedCharacters => "unexpected characters",
            Self::MalformedUnicodeEscape => "a Unicode escape needs four hexadecimal digits",
            Self::UnclosedComment => "this comment has no closing `*/`",
        };
        f.write_str(text)
    }
}
