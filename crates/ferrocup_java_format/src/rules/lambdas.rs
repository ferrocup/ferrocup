//! Lambdas. `docs/design/format-style.md` has the layout, under "Lambdas, method references, arrays and
//! patterns".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::lists::end_empty;
use super::{add, children, first_token, separated};
use crate::document::IndentKind;
use crate::formatter::Formatter;

/// Lays out `a -> b`. A block starts on the line of the arrow. An expression does too if it fits there,
/// and otherwise starts the next line.
pub(super) fn lambda<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let has_block = has_block(node);
    f.comments_before(node.first_token());
    if !has_block {
        f.start_group();
    }
    for (index, part) in children(node).enumerate() {
        if index < 2 || has_block {
            if index == 2 {
                f.end_first_line();
            }
            if index > 0 {
                f.space();
            }
            add(f, part);
        } else {
            // In a group of its own, because it can fit after parameters that do not.
            f.end_first_line();
            f.group(|f| {
                f.indent(IndentKind::Continuation, |f| {
                    f.line();
                    add(f, part);
                });
            });
        }
    }
    if !has_block {
        f.end();
    }
}

/// Lays out the parameters of a lambda in parentheses, which go one to a line when they do not fit. The
/// first stays after the `(`.
pub(super) fn parameters<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    if f.is_removed(SyntaxElement::Node(node)) {
        // The name goes past the parentheses, which are left out.
        return children(node)
            .filter_map(SyntaxElement::node)
            .for_each(|name| f.node(name));
    }
    let (open, close) = (node.first_token(), node.last_token());
    let is_item = |child: &SyntaxElement<'t>| ![open, close].contains(&first_token(*child));
    f.token(open);
    let items: Vec<_> = children(node).filter(is_item).collect();
    if items.is_empty() {
        return end_empty(f, close);
    }
    f.indent(IndentKind::Continuation, |f| {
        f.group(|f| separated(f, items.into_iter()));
        f.comments_before(close);
    });
    f.token(close);
}

/// Whether what a lambda gives is a block.
pub(super) fn has_block(lambda: SyntaxNode<'_>) -> bool {
    let body = lambda.children().last();
    body.is_some_and(|body| body.kind() == SyntaxKind::Block)
}
