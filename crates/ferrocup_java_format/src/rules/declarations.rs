//! The lines between declarations. `docs/design/format-style.md` has the layout, under "The file".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::first_token;
use super::members::is_apart;
use crate::document::{EmptyLineId, GroupId};
use crate::formatter::{EmptyLine, Formatter};

/// What stands in a list of declarations, as far as the lines around it go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Import,
    Field,
    /// A field with an annotation on a line of its own.
    AnnotatedField,
    /// A `;`, which declares nothing.
    Semicolon,
    /// Anything else, which has an empty line on both sides.
    Other,
}

impl Item {
    fn of(f: &Formatter<'_>, child: SyntaxElement<'_>) -> Self {
        match child.kind() {
            SyntaxKind::ImportDecl => Self::Import,
            SyntaxKind::FieldDecl if has_documentation(child) => Self::Other,
            SyntaxKind::FieldDecl if is_apart(f, child) => Self::AnnotatedField,
            SyntaxKind::FieldDecl => Self::Field,
            SyntaxKind::Semi => Self::Semicolon,
            _ => Self::Other,
        }
    }
}

/// Where a list of declarations is, while it is laid out.
#[derive(Debug)]
pub(super) struct Lines<'t> {
    /// The last child.
    previous: Option<SyntaxElement<'t>>,
    /// The last one that is no `;`.
    declared: Option<Item>,
    /// Whether the list is in braces.
    is_body: bool,
    /// The empty line before the last child, if a group of that child decides about it.
    before: Option<EmptyLineId>,
}

impl<'t> Lines<'t> {
    /// The lines of a file. When it is a class of its own (JLS 7.3), a `;` that comes first in it is
    /// as one in the body of a class. In any other it stands apart from what follows.
    pub(super) fn of_file(file: SyntaxNode<'t>) -> Self {
        let is_class = file
            .children()
            .any(|child| matches!(child.kind(), SyntaxKind::FieldDecl | SyntaxKind::MethodDecl));
        Self {
            previous: None,
            declared: (!is_class).then_some(Item::Other),
            is_body: false,
            before: None,
        }
    }

    /// The lines of the body of a class.
    pub(super) fn of_body() -> Self {
        Self {
            previous: None,
            declared: None,
            is_body: true,
            before: None,
        }
    }

    /// The lines of the body of an enum after the `;` that ends its constants.
    pub(super) fn after(semicolon: SyntaxElement<'t>) -> Self {
        Self {
            previous: Some(semicolon),
            declared: Some(Item::Field),
            is_body: true,
            before: None,
        }
    }

    /// Whether no child was started.
    pub(super) fn is_empty(&self) -> bool {
        self.previous.is_none()
    }

    /// Ends the line before the next child of the list, and leaves a line empty where the style has
    /// one. Before the first child of a file it does nothing.
    pub(super) fn start(&mut self, f: &mut Formatter<'t>, child: SyntaxElement<'t>) {
        let item = Item::of(f, child);
        let after = self.finish(f);
        let previous = self.previous.replace(child);
        let first = first_token(child);
        match previous {
            Some(previous) if item == Item::Semicolon && holds_semicolon(previous.kind()) => {}
            Some(previous) => {
                f.line_break_before(first, self.empty(f, previous, item));
                if let Some(group) = after {
                    f.empty_line_if_broken(group);
                }
                let has_line = item == Item::Field && self.declared.is_some();
                self.before = has_line.then(|| f.empty_line_if_next_broken());
            }
            None if self.is_body && item == Item::Semicolon => {
                f.first_line_before(first, EmptyLine::Never);
            }
            None if self.is_body => f.first_line_before(first, EmptyLine::AsInFile),
            None => {}
        }
        if item != Item::Semicolon {
            self.declared = Some(item);
        } else if self.declared == Some(Item::AnnotatedField) {
            // The empty line after the field is before the `;`.
            self.declared = Some(Item::Field);
        }
    }

    /// Ends the last child. Gives the group that decides whether a line is empty after it, if one
    /// does.
    pub(super) fn finish(&mut self, f: &mut Formatter<'t>) -> Option<GroupId> {
        let before = self.before.take();
        let is_field = |previous: SyntaxElement<'t>| previous.kind() == SyntaxKind::FieldDecl;
        let group = f
            .field_group()
            .filter(|_| self.previous.is_some_and(is_field))?;
        if let Some(before) = before {
            f.set_group(before, group);
        }
        Some(group)
    }

    /// Whether a line is empty between the child `previous` and an item.
    fn empty(&self, f: &Formatter<'t>, previous: SyntaxElement<'t>, item: Item) -> EmptyLine {
        if item == Item::Semicolon {
            return match previous.kind() {
                SyntaxKind::FieldDecl if is_apart(f, previous) => EmptyLine::Always,
                SyntaxKind::FieldDecl => EmptyLine::AsInFile,
                _ if Item::of(f, previous) == Item::Field => EmptyLine::AsInFile,
                _ => EmptyLine::Never,
            };
        }
        match self.declared {
            Some(declared)
                if declared != item || matches!(item, Item::Other | Item::AnnotatedField) =>
            {
                EmptyLine::Always
            }
            _ => EmptyLine::AsInFile,
        }
    }
}

/// Whether a documentation comment is before a child.
fn has_documentation(child: SyntaxElement<'_>) -> bool {
    std::iter::successors(first_token(child).previous(), |token| token.previous())
        .take_while(|token| token.is_skipped())
        .any(|token| {
            matches!(
                token.kind(),
                SyntaxKind::DocComment | SyntaxKind::DocLineComment
            )
        })
}

/// Whether a `;` after a declaration of this kind is on its line.
fn holds_semicolon(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::EnumDecl | SyntaxKind::AnnotationInterfaceDecl
    )
}
