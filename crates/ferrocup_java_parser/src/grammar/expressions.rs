//! Expressions (JLS 15). A name and a literal are the only ones so far.

use ferrocup_java_syntax::{SyntaxKind, token_sets};

use super::name_part;
use crate::parser::{Finished, Parser};

/// Whether an expression starts at the next token.
pub(crate) fn at_expression(parser: &Parser) -> bool {
    parser.at_set(token_sets::LITERAL.with(SyntaxKind::Identifier))
}

/// An expression (JLS 15.2). Reads nothing when none starts here.
pub(crate) fn expression(parser: &mut Parser) -> Option<Finished> {
    if !at_expression(parser) {
        return None;
    }
    let node = parser.start();
    if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
        node.finish(parser, SyntaxKind::NameExpr)
    } else {
        parser.bump_any();
        node.finish(parser, SyntaxKind::LiteralExpr)
    }
}
