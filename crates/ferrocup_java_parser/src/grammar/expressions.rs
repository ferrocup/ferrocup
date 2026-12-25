//! Expressions (JLS 15). A name and a literal are the only ones so far.

use ferrocup_java_syntax::{SyntaxKind, token_sets};

use super::{Items, bracketed, name_part};
use crate::errors::Expected;
use crate::parser::Parser;

/// Whether an expression starts at the next token.
pub(crate) fn at_expression(parser: &Parser) -> bool {
    parser.at_set(token_sets::LITERAL.with(SyntaxKind::Identifier))
}

/// What an expression that was read is, for the places that take only some.
#[derive(Clone, Copy)]
pub(crate) struct Expression {
    /// Whether it can be a statement (JLS 14.8). Neither a name nor a literal is one.
    pub(crate) is_statement: bool,
    /// Whether it names a variable or a field (JLS 14.20.3).
    pub(crate) is_variable: bool,
}

/// An expression (JLS 15.2). Reads nothing when none starts here.
pub(crate) fn expression(parser: &mut Parser) -> Option<Expression> {
    if !at_expression(parser) {
        return None;
    }
    let node = parser.start();
    let is_variable = parser.at(SyntaxKind::Identifier);
    if is_variable {
        name_part(parser);
        node.finish(parser, SyntaxKind::NameExpr);
    } else {
        parser.bump_any();
        node.finish(parser, SyntaxKind::LiteralExpr);
    }
    Some(Expression {
        is_statement: false,
        is_variable,
    })
}

/// `(a, b)` (JLS 15.12). A `(` is next.
pub(crate) fn arguments(parser: &mut Parser) {
    let node = parser.start();
    bracketed(
        parser,
        SyntaxKind::RParen,
        &Items {
            starts: at_expression,
            item: |parser| {
                expression(parser);
            },
            expected: Expected::Expression,
            may_end_in_comma: false,
        },
    );
    node.finish(parser, SyntaxKind::Arguments);
}
