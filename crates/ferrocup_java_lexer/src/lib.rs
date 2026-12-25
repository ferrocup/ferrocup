//! The lexer: the text of a Java file as tokens.
//!
//! [`lex`] cuts a text into tokens that cover it, whatever it holds, and says what is wrong in it
//! beside them. It translates Unicode escapes as it goes, while every range stays one of the text as
//! it is written.
//!
//! The kinds of token are generated from the grammar description, `java.grammar` in
//! `ferrocup_java_syntax`, so that a kind has one name here and in the syntax tree. The design
//! document is `docs/design/lexer.md`.

mod check;
mod errors;
mod generated {
    pub(crate) mod identifier_tables;
    #[expect(
        clippy::too_many_lines,
        reason = "a generated function has a line for each kind"
    )]
    pub(crate) mod token_kinds;
}
#[cfg_attr(not(test), expect(dead_code, reason = "the lexer reads no names yet"))]
mod identifiers;
mod lexer;
mod units;

pub use check::{BrokenPromise, check};
pub use errors::{LexError, LexErrorKind};
pub use generated::token_kinds::{ContextualKeyword, TokenKind};
pub use lexer::{Lexed, Token, lex};
pub use units::{Unit, UnitValue, Units, units};
