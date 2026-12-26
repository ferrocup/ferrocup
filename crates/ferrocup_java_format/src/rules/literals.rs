//! Literals.

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::{add, children, copied};
use crate::formatter::Formatter;

/// A literal, which is one token.
pub(super) fn literal<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    // A text block has lines of its own.
    if children(node).any(|child| child.kind() == SyntaxKind::TextBlock) {
        return copied(f, node);
    }
    children(node).for_each(|child: SyntaxElement<'t>| add(f, child));
}
