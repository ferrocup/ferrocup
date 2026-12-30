//! Patterns. `docs/design/format-style.md` has the layout, under "Lambdas, method references, arrays and
//! patterns".

use ferrocup_java_syntax::{SyntaxKind, SyntaxNode};

use super::members::type_and_variable;
use super::{add, children};
use crate::formatter::Formatter;

/// Lays out `final A b` or `_`. The name goes to the next line when it does not fit.
pub(super) fn typed<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let mut rest = parts.as_slice();
    if let [modifiers, after @ ..] = rest
        && modifiers.kind() == SyntaxKind::Modifiers
    {
        add(f, *modifiers);
        f.space();
        rest = after;
    }
    if let [name] = rest {
        add(f, *name);
    } else {
        type_and_variable(f, &[], rest);
    }
}
