//! The kinds of token that a Java syntax tree is made of.
//!
//! They are generated from the grammar description, `java.grammar` in this crate.

mod generated {
    #[expect(
        clippy::too_many_lines,
        reason = "a generated function has a line for each kind"
    )]
    pub(crate) mod kinds;
}

pub use generated::kinds::SyntaxKind;

impl SyntaxKind {
    /// Whether this is the kind of a contextual keyword, which the lexer gives as an identifier.
    pub fn is_contextual_keyword(self) -> bool {
        self >= Self::FIRST_CONTEXTUAL
    }
}
