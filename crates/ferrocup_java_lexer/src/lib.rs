//! The kinds of token that Java source text is made of.
//!
//! They are generated from the grammar description, `java.grammar` in `ferrocup_java_syntax`, so
//! that a kind has one name here and in the syntax tree.

mod generated {
    #[expect(
        clippy::too_many_lines,
        reason = "a generated function has a line for each kind"
    )]
    pub(crate) mod token_kinds;
}

pub use generated::token_kinds::{ContextualKeyword, TokenKind};
