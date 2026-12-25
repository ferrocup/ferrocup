//! What can be wrong in a text, beside its tokens.

use std::fmt;

use ferrocup_java_version::JavaVersion;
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
    /// A number with no digits after its `0x` or `0b` (JLS 3.10.1, 3.10.2).
    NumberWithoutDigits,
    /// An underscore in a number that is not between two digits (JLS 3.10.1, 3.10.2).
    MisplacedUnderscore,
    /// An `8` or a `9` in an octal number (JLS 3.10.1).
    NotAnOctalDigit,
    /// A digit above `1` in a binary number (JLS 3.10.1).
    NotABinaryDigit,
    /// An exponent with no digits (JLS 3.10.2).
    ExponentWithoutDigits,
    /// A hexadecimal number with a point and no `p` exponent (JLS 3.10.2).
    HexadecimalWithoutExponent,
    /// `''` (JLS 3.10.4).
    EmptyCharacterLiteral,
    /// A character literal of more than one character (JLS 3.10.4).
    LongCharacterLiteral,
    /// A character literal of a character that does not fit in a `char`, because it is outside the
    /// Basic Multilingual Plane (JLS 3.10.4).
    LargeCharacterLiteral,
    /// A character literal that is not closed on its line (JLS 3.10.4).
    UnclosedCharacterLiteral,
    /// A string literal that is not closed on its line (JLS 3.10.5).
    UnclosedStringLiteral,
    /// Text on the line of a text block's opening quotes (JLS 3.10.6). The range is that text, or
    /// the quotes when they are closed right away.
    TextAfterTextBlockOpening,
    /// A text block that nothing closes (JLS 3.10.6). The range is its opening quotes.
    UnclosedTextBlock,
    /// A backslash in a literal that starts no escape sequence (JLS 3.10.7).
    InvalidEscapeSequence,
    /// Something newer than the Java version that the text is read as.
    NeedsVersion {
        /// What it is.
        construct: NewerToken,
        /// The first Java version that has it.
        version: JavaVersion,
    },
}

/// What the lexer reads at every Java version, though only the newer ones have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewerToken {
    /// A text block (JLS 3.10.6, JEP 378).
    TextBlock,
    /// The escape sequence of a space, a backslash and an `s` (JLS 3.10.7, JEP 378).
    SpaceEscape,
}

impl fmt::Display for LexErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::UnexpectedCharacters => "unexpected characters",
            Self::MalformedUnicodeEscape => "a Unicode escape needs four hexadecimal digits",
            Self::UnclosedComment => "this comment has no closing `*/`",
            Self::NumberWithoutDigits => "this number has no digits",
            Self::MisplacedUnderscore => "an underscore in a number must be between two digits",
            Self::NotAnOctalDigit => {
                "a number that starts with `0` is octal, and cannot hold an `8` or a `9`"
            }
            Self::NotABinaryDigit => "a binary number can only hold the digits `0` and `1`",
            Self::ExponentWithoutDigits => "the exponent of this number has no digits",
            Self::HexadecimalWithoutExponent => {
                "a hexadecimal floating-point number needs a `p` exponent"
            }
            Self::EmptyCharacterLiteral => "a character literal cannot be empty",
            Self::LongCharacterLiteral => "a character literal can only hold one character",
            Self::LargeCharacterLiteral => {
                "this character does not fit in a `char`, and can only be written in a string"
            }
            Self::UnclosedCharacterLiteral => "this character literal has no closing `'`",
            Self::UnclosedStringLiteral => "this string has no closing `\"`",
            Self::TextAfterTextBlockOpening => {
                "the text of a text block must start on the line after its opening quotes"
            }
            Self::UnclosedTextBlock => "this text block has no closing `\"\"\"`",
            Self::InvalidEscapeSequence => "a backslash here must start an escape sequence",
            Self::NeedsVersion { construct, version } => {
                return write!(f, "{construct} needs Java {version}");
            }
        };
        f.write_str(text)
    }
}

impl fmt::Display for NewerToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TextBlock => "a text block",
            Self::SpaceEscape => "the escape sequence `\\s`",
        })
    }
}
