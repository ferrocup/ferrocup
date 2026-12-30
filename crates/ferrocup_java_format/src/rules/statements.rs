//! Blocks, local variables and expression statements. `docs/design/format-style.md` has the layout,
//! under "Blocks and local variables".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::annotations::Modifiers;
use super::control_flow::{goes_on_after, is_one_of_several};
use super::type_declarations::end_body;
use super::variables::variables;
use super::{add, children, first_token};
use crate::document::IndentKind;
use crate::formatter::{EmptyLine, Formatter};

/// How the braces of a block are laid out, which depends on what it belongs to.
pub(super) struct BlockStyle {
    /// Whether the braces of an empty block are on one line.
    pub(super) is_kept_together: bool,
    /// Whether an empty line after the `{` stays.
    first_line: EmptyLine,
    /// Whether an empty line before the `}` stays.
    last_line: EmptyLine,
}

impl BlockStyle {
    /// The style of a block, or of a statement that is put in braces.
    pub(super) fn of(block: SyntaxNode<'_>) -> Self {
        let (is_kept_together, first_line) = match block.parent().map(SyntaxNode::kind) {
            Some(
                SyntaxKind::MethodDecl
                | SyntaxKind::ConstructorDecl
                | SyntaxKind::CompactConstructorDecl
                | SyntaxKind::WhileStmt
                | SyntaxKind::DoStmt
                | SyntaxKind::ForStmt
                | SyntaxKind::ForEachStmt,
            ) => (true, EmptyLine::AsInFile),
            Some(
                SyntaxKind::IfStmt
                | SyntaxKind::IfClause
                | SyntaxKind::TryStmt
                | SyntaxKind::CatchClause
                | SyntaxKind::FinallyClause,
            ) => (!is_one_of_several(block), EmptyLine::AsInFile),
            Some(SyntaxKind::SwitchRule | SyntaxKind::LambdaExpr) => (true, EmptyLine::Never),
            _ => (false, EmptyLine::Never),
        };
        let last_line = if goes_on_after(block) {
            EmptyLine::AsInFile
        } else {
            EmptyLine::Never
        };
        Self {
            is_kept_together,
            first_line,
            last_line,
        }
    }
}

/// Lays out a block: each statement on lines of its own, and the empty lines between them as they are
/// in the file, but no more than one.
pub(super) fn block<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let style = BlockStyle::of(node);
    let close = node.last_token();
    let mut children = children(node);
    if let Some(open) = children.next() {
        add(f, open);
    }
    f.start_indent(IndentKind::Block);
    let mut is_empty = true;
    for statement in children.filter(|child| first_token(*child) != close) {
        if f.is_removed(statement) {
            continue;
        }
        if is_empty {
            f.first_line_before(first_token(statement), style.first_line);
        } else {
            f.line_break_before(first_token(statement), EmptyLine::AsInFile);
        }
        add(f, statement);
        is_empty = false;
    }
    if is_empty && !style.is_kept_together && !f.has_comments_before(close) {
        f.end();
        f.line_break_before(close, style.first_line);
        f.token(close);
    } else {
        let after_comments = if style.is_kept_together {
            EmptyLine::Never
        } else {
            style.first_line
        };
        end_body(
            f,
            close,
            is_empty,
            [style.first_line, after_comments, style.last_line],
        );
    }
}

/// Lays out a statement that is one part, or none, and a `;`.
pub(super) fn simple<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    children(node).for_each(|child| add(f, child));
}

/// Lays out the declaration of local variables.
///
/// Its annotations go one to a line when there are several or one has an argument. A single one is on
/// the line of the variable if it fits there.
pub(super) fn local_variables<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut parts = children(node);
    let (Some(declaration), Some(semicolon)) = (parts.next(), parts.next()) else {
        return;
    };
    let parts: Vec<_> = declaration.node().into_iter().flat_map(children).collect();
    let (modifiers, rest) = match parts.as_slice() {
        [first, rest @ ..] if first.kind() == SyntaxKind::Modifiers => (Some(*first), rest),
        all => (None, all),
    };
    let Some((declared_type, declarators)) = rest.split_first() else {
        return;
    };
    let Some(modifiers) = modifiers else {
        return variables(f, &[], *declared_type, declarators, Some(semicolon));
    };
    let is_one = has_one_annotation(modifiers);
    let modifiers = Modifiers::before_type(f, modifiers);
    let of_type = Modifiers::of_type(Some(&modifiers));
    let rest = |f: &mut Formatter<'t>| {
        variables(f, of_type, *declared_type, declarators, Some(semicolon));
    };
    if modifiers.are_placed() && is_one && !modifiers.have_arguments() {
        f.comments_before(node.first_token());
        f.group(|f| {
            modifiers.on_one_line(f);
            rest(f);
        });
    } else {
        modifiers.on_lines(f, first_token(*declared_type));
        rest(f);
    }
}

/// Whether modifiers have a single annotation.
fn has_one_annotation(modifiers: SyntaxElement<'_>) -> bool {
    let modifiers = modifiers.node().into_iter().flat_map(children);
    modifiers
        .filter(|part| part.kind() == SyntaxKind::Annotation)
        .count()
        == 1
}
