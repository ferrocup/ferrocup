//! The tokens of a syntax tree, as a document reads them.

use ferrocup_java_syntax::{SyntaxKind, SyntaxTree, TokenId};
use ferrocup_text::{SourceText, TextRange};

use crate::tokens::Tokens;

impl Tokens for SyntaxTree {
    fn text(&self) -> &SourceText {
        self.text()
    }

    fn count(&self) -> u32 {
        self.token_count()
    }

    fn kind(&self, token: u32) -> Option<SyntaxKind> {
        Some(self.token(TokenId::new(token))?.kind())
    }

    fn range(&self, token: u32) -> Option<TextRange> {
        Some(self.token(TokenId::new(token))?.range())
    }
}
