//! Why a file is not formatted.

use std::fmt;

use crate::printer::TooLarge;

/// Why a file is not formatted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// The tree shows a syntax error.
    SyntaxError,
    /// The result would have more bytes than a `u32` can count.
    TooLarge,
    /// The formatter found a mistake in its own work. It says nothing about the file.
    Internal(InternalError),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SyntaxError => f.write_str("the file has a syntax error"),
            Self::TooLarge => TooLarge.fmt(f),
            Self::Internal(error) => write!(f, "the formatter made a mistake: {error}"),
        }
    }
}

impl std::error::Error for FormatError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Internal(error) => Some(error),
            Self::SyntaxError | Self::TooLarge => None,
        }
    }
}

impl From<InternalError> for FormatError {
    fn from(error: InternalError) -> Self {
        Self::Internal(error)
    }
}

impl From<TooLarge> for FormatError {
    fn from(_: TooLarge) -> Self {
        Self::TooLarge
    }
}

/// A mistake in the formatter's own code, and never in the file. Nothing is formatted.
///
/// A token is named by its index among the file's tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InternalError {
    /// A token was added that is not one of the next: it was there already, it is of another place,
    /// or it is whitespace, which a document asks for in other ways.
    TokenOutOfPlace {
        /// The index of the token.
        token: u32,
    },
    /// A token was left out.
    TokenMissing {
        /// The index of the token.
        token: u32,
    },
    /// Text that is not in the file was added where no rewrite asks for it.
    MadeTextOutOfPlace,
    /// A rewrite ended without all the text that it is there to make.
    MadeTextMissing,
    /// A rewrite was started of tokens that it is not for, or inside one that holds no other.
    RewriteOutOfPlace,
    /// The record of what was printed is not in the order of the file, does not fit it, or leaves out
    /// text of it.
    RecordOutOfOrder,
    /// A container was ended that had not started, or was not ended.
    Unbalanced,
}

impl fmt::Display for InternalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TokenOutOfPlace { token } => write!(f, "token {token} is out of place"),
            Self::TokenMissing { token } => write!(f, "token {token} is missing"),
            Self::MadeTextOutOfPlace => f.write_str("text is made where no rewrite asks for it"),
            Self::MadeTextMissing => f.write_str("a rewrite left out text that it makes"),
            Self::RewriteOutOfPlace => f.write_str("a rewrite is out of place"),
            Self::RecordOutOfOrder => f.write_str("the record of the output is out of order"),
            Self::Unbalanced => f.write_str("a container has no start or no end"),
        }
    }
}

impl std::error::Error for InternalError {}
