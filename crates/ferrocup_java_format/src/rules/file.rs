//! The frame of a file: its package declaration, its imports, and what stands between its parts.
//! `docs/design/format-style.md` has the layout, under "The file".

use ferrocup_java_syntax::{SyntaxKind, SyntaxNode};

use super::declarations::Lines;
use super::{add, children, first_token};
use crate::formatter::{EmptyLine, Formatter};

/// Lays out a file, with an empty line between its parts.
pub(super) fn compilation_unit<'t>(formatter: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut lines = Lines::of_file(node);
    for child in children(node) {
        if child.kind() != SyntaxKind::Eof {
            lines.start(formatter, child);
        }
        add(formatter, child);
    }
}

/// Lays out a package declaration: each annotation on a line of its own, and the rest on one line.
pub(super) fn package<'t>(formatter: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut previous = None;
    for child in children(node) {
        match previous.replace(child.kind()) {
            Some(SyntaxKind::Annotation) => {
                formatter.line_break_before(first_token(child), EmptyLine::Never);
            }
            Some(SyntaxKind::PackageKw) => formatter.space(),
            _ => {}
        }
        add(formatter, child);
    }
}

/// Lays out an import, on one line.
pub(super) fn import<'t>(formatter: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    for child in children(node) {
        add(formatter, child);
        if matches!(
            child.kind(),
            SyntaxKind::ImportKw | SyntaxKind::StaticKw | SyntaxKind::ModuleKw
        ) {
            formatter.space();
        }
    }
}

/// Lays out a name with nothing between its parts.
pub(super) fn name<'t>(formatter: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    children(node).for_each(|child| add(formatter, child));
}
