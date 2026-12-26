//! The frame of a file: its package declaration, its imports, and what stands between its parts.
//! `docs/design/format-style.md` has the layout, under "The file".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::declarations::Lines;
use super::{add, children, first_token};
use crate::document::IndentKind;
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
    let mut children = children(node).peekable();
    while let Some(annotation) = children.next_if(|child| child.kind() == SyntaxKind::Annotation) {
        add(formatter, annotation);
        if let Some(next) = children.peek() {
            formatter.line_break_before(first_token(*next), EmptyLine::Never);
        }
    }
    on_one_line(formatter, children);
}

/// Lays out an import, on one line.
pub(super) fn import<'t>(formatter: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    on_one_line(formatter, children(node));
}

/// Adds the keywords, the name and the signs of a declaration on one line. Only a comment can break
/// it, and the later lines are then indented.
fn on_one_line<'t>(
    formatter: &mut Formatter<'t>,
    children: impl Iterator<Item = SyntaxElement<'t>>,
) {
    let mut children = children.peekable();
    if let Some(first) = children.peek() {
        formatter.comments_before(first_token(*first));
    }
    formatter.start_indent(IndentKind::Continuation);
    while let Some(child) = children.next() {
        if children.peek().is_none() {
            // What trails the last token is no part of the declaration.
            formatter.end();
        }
        add(formatter, child);
        if matches!(
            child.kind(),
            SyntaxKind::PackageKw
                | SyntaxKind::ImportKw
                | SyntaxKind::StaticKw
                | SyntaxKind::ModuleKw
        ) {
            formatter.space();
        }
    }
}

/// Lays out a name with nothing between its parts.
pub(super) fn name<'t>(formatter: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    children(node).for_each(|child| add(formatter, child));
}
