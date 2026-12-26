//! The lines between declarations. `docs/design/format-style.md` has the layout, under "The file".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::first_token;
use crate::formatter::{EmptyLine, Formatter};

/// What stands in a list of declarations, as far as the lines around it go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Import,
    Field,
    /// A `;`, which declares nothing.
    Semicolon,
    /// Anything else, which has an empty line on both sides.
    Other,
}

impl Item {
    fn of(child: SyntaxElement<'_>) -> Self {
        match child.kind() {
            SyntaxKind::ImportDecl => Self::Import,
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
        }
    }

    /// Ends the line before the next child of the list, and leaves a line empty where the style has
    /// one. Before the first child it does nothing.
    pub(super) fn start(&mut self, formatter: &mut Formatter<'t>, child: SyntaxElement<'t>) {
        let item = Item::of(child);
        let previous = self.previous.replace(child);
        if let Some(previous) = previous
            && !(item == Item::Semicolon && holds_semicolon(previous.kind()))
        {
            formatter.line_break_before(first_token(child), self.empty(previous, item));
        }
        if item != Item::Semicolon {
            self.declared = Some(item);
        }
    }

    /// Whether a line is empty between the child `previous` and an item.
    fn empty(&self, previous: SyntaxElement<'t>, item: Item) -> EmptyLine {
        if item == Item::Semicolon {
            return match Item::of(previous) {
                Item::Field => EmptyLine::AsInFile,
                _ => EmptyLine::Never,
            };
        }
        match self.declared {
            Some(declared) if declared != item || item == Item::Other => EmptyLine::Always,
            _ => EmptyLine::AsInFile,
        }
    }
}

/// Whether a `;` after a declaration of this kind is on its line.
fn holds_semicolon(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::EnumDecl | SyntaxKind::AnnotationInterfaceDecl
    )
}
