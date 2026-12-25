//! What is wrong when Ferrocup itself is.

use std::fmt;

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
