//! Lists in brackets, with commas between their items. `docs/design/format-style.md` has the layout,
//! under "Types and lists".

use ferrocup_java_syntax::{SyntaxElement, SyntaxNode, SyntaxToken};

use super::{children, first_token, separated};
use crate::document::{GroupId, IndentKind};
use crate::formatter::Formatter;

/// Lays out the parameters of a method or the components of a record, and gives the group of the
/// items, which is broken when there is one to a line. It gives none when a comment puts the `)` on a
/// line of its own, because there is room after that for what follows.
///
/// They are all on the line of the `(` if they fit, or else all on the next line, or else one to a
/// line. The `)` is outside the group, so that a line comment before it does not break the list.
pub(super) fn parameters<'t>(f: &mut Formatter<'t>, list: SyntaxNode<'t>) -> Option<GroupId> {
    let (open, close) = (list.first_token(), list.last_token());
    let is_item = |child: &SyntaxElement<'t>| !matches!(child, SyntaxElement::Token(token) if [open, close].contains(token));
    f.token(open);
    let mut items = children(list).filter(is_item).peekable();
    let Some(first) = items.peek() else {
        end_empty(f, close);
        return None;
    };
    let first = first_token(*first);
    f.start_indent(IndentKind::Continuation);
    let (_, (group, ())) = f.group(|f| {
        f.soft_line();
        // One on a line of its own does not break the items.
        f.comments_before(first);
        f.group(|f| separated(f, items))
    });
    f.comments_before(close);
    let is_alone = f.starts_line();
    f.token(close);
    f.end();
    (!is_alone).then_some(group)
}

/// Lays out the arguments of an annotation, which go one to a line when they do not fit, and always
/// when `is_broken`. The `)` is in their group, so that a line comment before it breaks them.
pub(super) fn annotation_arguments<'t>(
    f: &mut Formatter<'t>,
    list: SyntaxNode<'t>,
    is_broken: bool,
) {
    let (open, close) = (list.first_token(), list.last_token());
    let is_item = |child: &SyntaxElement<'t>| !matches!(child, SyntaxElement::Token(token) if [open, close].contains(token));
    f.token(open);
    let mut items = children(list).filter(is_item).peekable();
    let Some(first) = items.peek() else {
        return end_empty(f, close);
    };
    let first = first_token(*first);
    f.indent(IndentKind::Continuation, |f| {
        f.group(|f| {
            if is_broken {
                f.hard_line();
            } else {
                f.soft_line();
            }
            f.comments_before(first);
            separated(f, items);
            f.token(close);
        });
    });
}

/// Adds the bracket that ends a list without an item. A comment in the list stays there, with a space
/// after it.
fn end_empty<'t>(f: &mut Formatter<'t>, close: SyntaxToken<'t>) {
    if f.has_comments_before(close) {
        f.indent(IndentKind::Continuation, |f| {
            f.comments_before(close);
            f.space();
            f.token(close);
        });
    } else {
        f.token(close);
    }
}
