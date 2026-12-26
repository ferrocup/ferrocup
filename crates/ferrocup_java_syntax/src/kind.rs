//! What a kind says of itself, beside what is generated.

use ferrocup_java_lexer::TokenKind;

use crate::SyntaxKind;

impl SyntaxKind {
    /// Whether this is the kind of a token, a contextual keyword's included.
    pub fn is_token(self) -> bool {
        self < Self::FIRST_NODE
    }

    /// Whether this is the kind of a contextual keyword, which the lexer gives as an identifier.
    pub fn is_contextual_keyword(self) -> bool {
        self >= Self::FIRST_CONTEXTUAL && self.is_token()
    }

    /// Whether this is the kind of a node.
    pub fn is_node(self) -> bool {
        self >= Self::FIRST_NODE
    }

    /// Whether this is the kind of a comment, whatever its form. A comment is a skipped token.
    pub fn is_comment(self) -> bool {
        matches!(
            self,
            Self::LineComment | Self::DocLineComment | Self::BlockComment | Self::DocComment
        )
    }

    /// The lexer's kind of the same name. It is `None` for a contextual keyword and for a node.
    pub(crate) fn to_token_kind(self) -> Option<TokenKind> {
        // The kinds that the lexer gives come first here, in its order.
        TokenKind::ALL.get(self as usize).copied()
    }
}
