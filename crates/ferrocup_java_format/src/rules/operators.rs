//! Operators, casts and parentheses. `docs/design/format-style.md` has the layout, under "Operators".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::lists::is_short;
use super::literals::neighbours;
use super::{add, children, first_token, last_token};
use crate::document::IndentKind;
use crate::formatter::Formatter;

/// Lays out a run of operators of one precedence. When it does not fit, a line starts with each
/// operator, or when each operand is short, as many go to a line as fit.
pub(super) fn binary<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    f.comments_before(node.first_token());
    // The lines of a fill with a comment in it could be others the next time.
    let is_filled = node.children().all(|operand| is_short(f, operand))
        && !f.has_comments_before(node.last_token());
    let parts: Vec<_> = children(node).collect();
    let neighbours = neighbours(f, &parts);
    // A line ends after each line feed in strings that are cut, so they are not filled.
    let is_filled = is_filled && neighbours.iter().all(|(range, _)| range.len() == 1);
    let operands = |f: &mut Formatter<'t>| {
        f.indent(IndentKind::Continuation, |f| {
            let mut follows_operand = false;
            let mut neighbours = neighbours.into_iter().peekable();
            let mut parts = parts.into_iter().enumerate();
            while let Some((index, part)) = parts.next() {
                let is_operand = matches!(part, SyntaxElement::Node(_));
                // The tokens of `>>` are one operator.
                if follows_operand {
                    f.line();
                } else if is_operand && first_token(part) != node.first_token() {
                    f.space();
                }
                if let Some((range, strings)) =
                    neighbours.next_if(|(range, _)| range.start == index)
                {
                    let others = range.len() - 1;
                    let last = parts.by_ref().take(others).last();
                    let last = last.map_or(part, |(_, last)| last);
                    f.add_strings(strings, last_token(last));
                } else {
                    add(f, part);
                }
                follows_operand = is_operand;
            }
        });
    };
    if is_filled {
        f.fill(operands);
    } else {
        f.group(operands);
    }
}

/// Lays out `a ? b : c`, with a line for each part when it does not fit.
pub(super) fn conditional<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    f.comments_before(node.first_token());
    f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            for part in children(node) {
                let is_operator = matches!(part, SyntaxElement::Token(_));
                if is_operator {
                    f.line();
                }
                add(f, part);
                if is_operator {
                    f.space();
                }
            }
        });
    });
}

/// Lays out `a instanceof B`, which breaks before the keyword. The type or the pattern goes to a line of
/// its own when it does not fit after the keyword.
pub(super) fn instance_of<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    f.comments_before(node.first_token());
    f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            let mut follows_keyword = false;
            for part in children(node) {
                if follows_keyword {
                    f.group(|f| {
                        f.line();
                        add(f, part);
                    });
                    continue;
                }
                follows_keyword = part.kind() == SyntaxKind::InstanceofKw;
                if follows_keyword {
                    f.line();
                }
                add(f, part);
            }
        });
    });
}

/// Lays out an assignment, which breaks after its operator.
pub(super) fn assignment<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    f.comments_before(node.first_token());
    f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            let mut follows_target = false;
            let mut follows_operator = false;
            for part in children(node) {
                let is_operator = matches!(part, SyntaxElement::Token(_));
                // The tokens of `>>=` are one operator.
                if follows_target {
                    f.space();
                } else if follows_operator && !is_operator {
                    f.line();
                }
                add(f, part);
                follows_target = !is_operator;
                follows_operator = is_operator;
            }
        });
    });
}

/// Lays out `(A) b`, which breaks after the `)`.
pub(super) fn cast<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    f.comments_before(node.first_token());
    f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            for part in children(node) {
                add(f, part);
                if part.kind() == SyntaxKind::RParen {
                    f.line();
                }
            }
        });
    });
}

/// Lays out an operator before its operand. After a sign there is a space before another operator, which
/// the two could be one with.
pub(super) fn prefix<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut follows_sign = false;
    for part in children(node) {
        if follows_sign && part.kind() == SyntaxKind::PrefixExpr {
            f.space();
        }
        add(f, part);
        follows_sign = matches!(part.kind(), SyntaxKind::Plus | SyntaxKind::Minus);
    }
}

/// Lays out an expression in parentheses.
pub(super) fn parentheses<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    for part in children(node) {
        add(f, part);
    }
}
