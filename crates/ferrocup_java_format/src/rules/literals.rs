//! Literals.

use std::ops::Range;

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use super::lists::SHORT;
use super::{add, children, copied};
use crate::document::IndentKind;
use crate::formatter::Formatter;
use crate::strings::Strings;

/// A literal, which is one token. A string that is too long is cut into several.
pub(super) fn literal<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let token = node.first_token();
    match token.kind() {
        // A text block has lines of its own.
        SyntaxKind::TextBlock => copied(f, node),
        SyntaxKind::StringLiteral if can_become_a_sum(node) => match strings(f, token, token) {
            Some(strings) => {
                // As a sum is laid out.
                f.comments_before(token);
                f.group(|f| {
                    f.indent(IndentKind::Continuation, |f| f.add_strings(strings, token));
                });
            }
            None => f.token(token),
        },
        _ => children(node).for_each(|child| add(f, child)),
    }
}

/// Whether `a + b` could stand in the place of an expression with no parentheses around it. It cannot
/// before a `.`, a `[` or a `::`, after a cast or a sign, and beside an operator that does not bind less
/// than `+` (JLS 15.15 to 15.18). In a chain of `+`, the rule of that decides.
fn can_become_a_sum(node: SyntaxNode<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        SyntaxKind::ChainExpr | SyntaxKind::CastExpr | SyntaxKind::PrefixExpr => false,
        SyntaxKind::BinaryExpr => {
            let binds = |part: SyntaxElement<'_>| {
                matches!(
                    part.kind(),
                    SyntaxKind::Plus
                        | SyntaxKind::Minus
                        | SyntaxKind::Star
                        | SyntaxKind::Slash
                        | SyntaxKind::Percent
                )
            };
            !children(parent).any(binds)
        }
        _ => true,
    }
}

/// The literals from one token to another, when they can be cut again. Those that would be short in one
/// literal stay, because short operands and arguments are laid out in another way.
fn strings<'t>(
    f: &Formatter<'t>,
    first: SyntaxToken<'t>,
    last: SyntaxToken<'t>,
) -> Option<Strings> {
    let strings = f.strings(first, last)?;
    (strings.joined_width() > SHORT as u64).then_some(strings)
}

/// The neighbouring string literals among the parts of a chain of operators that can be cut again, each
/// with the indexes that they have there.
///
/// The first of them is after a `+` as well, or is the first operand. After a `-`, more of the text would
/// come to be on its other side.
pub(super) fn neighbours<'t>(
    f: &Formatter<'t>,
    parts: &[SyntaxElement<'t>],
) -> Vec<(Range<usize>, Strings)> {
    let is_plus = |index: usize| {
        parts
            .get(index)
            .is_some_and(|part| part.kind() == SyntaxKind::Plus)
    };
    let string = |index: usize| {
        let token = match parts.get(index)? {
            SyntaxElement::Node(node) if node.kind() == SyntaxKind::LiteralExpr => {
                node.first_token()
            }
            _ => return None,
        };
        (token.kind() == SyntaxKind::StringLiteral).then_some(token)
    };
    let mut all = Vec::new();
    // The rule of a literal has the chains of other operators.
    if !parts.iter().any(|part| part.kind() == SyntaxKind::Plus) {
        return all;
    }

    let mut index = 0;
    while index < parts.len() {
        let start = index;
        index += 1;
        let Some(first) = string(start) else {
            continue;
        };
        if start > 0 && !is_plus(start - 1) {
            continue;
        }
        let mut last = first;
        while is_plus(index)
            && let Some(next) = string(index + 1)
            && f.neighbours(last, next).is_some()
        {
            last = next;
            index += 2;
        }
        if let Some(strings) = strings(f, first, last) {
            all.push((start..index, strings));
        }
    }
    all
}
