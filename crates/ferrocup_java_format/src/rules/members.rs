//! Fields, methods, constructors and initializers. `docs/design/format-style.md` has the layout, under
//! "Members".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::lists::parameters;
use super::variables::{part_of_name, value_after, variables};
use super::{add, add_continued, children, comments_continued, first_token};
use crate::document::{GroupId, IndentKind};
use crate::formatter::Formatter;

/// Takes the first part if it is of a kind.
fn take<'t>(parts: &mut &[SyntaxElement<'t>], kind: SyntaxKind) -> Option<SyntaxElement<'t>> {
    let (first, rest) = parts.split_first()?;
    if first.kind() != kind {
        return None;
    }
    *parts = rest;
    Some(*first)
}

/// Adds the modifiers of a declaration, if it has any, and the space after them.
fn modifiers<'t>(f: &mut Formatter<'t>, parts: &mut &[SyntaxElement<'t>]) {
    if let Some(modifiers) = take(parts, SyntaxKind::Modifiers) {
        add(f, modifiers);
        f.space();
    }
}

/// Lays out a field.
pub(super) fn field<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let mut rest = parts.as_slice();
    modifiers(f, &mut rest);
    if let [declared_type, declarators @ .., semicolon] = rest {
        variables(f, *declared_type, declarators, Some(*semicolon));
    }
}

/// Lays out a method or a constructor.
///
/// Its header has three places to break, and the first is used only when what it ends does not fit:
/// after the type parameters, before the name, and in the parameters. The parameters are indented from
/// the name, and the body from the first line.
pub(super) fn method<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let mut rest = parts.as_slice();
    modifiers(f, &mut rest);
    let type_parameters = take(&mut rest, SyntaxKind::TypeParameters);
    let is_list = |part: &SyntaxElement<'_>| part.kind() == SyntaxKind::Parameters;
    let (named, rest) = rest.split_at(rest.iter().position(is_list).unwrap_or(0));
    let is_body = |part: &SyntaxElement<'_>| {
        matches!(
            part.kind(),
            SyntaxKind::Block | SyntaxKind::Semi | SyntaxKind::DefaultValue
        )
    };
    let (header, body) = rest.split_at(rest.iter().position(is_body).unwrap_or(rest.len()));

    let mut broken = [None; 2];
    if let Some(type_parameters) = type_parameters {
        f.comments_before(first_token(type_parameters));
        let (group, name) = f.group(|f| {
            f.start_indent(IndentKind::Continuation);
            add(f, type_parameters);
            f.line();
            let name = type_and_name(f, named);
            f.end();
            name
        });
        broken = [Some(group), name];
    } else {
        broken[1] = type_and_name(f, named);
    }
    for group in broken.into_iter().flatten() {
        f.start_indent_if_broken(group);
    }
    after_name(f, header);
    for _ in broken.into_iter().flatten() {
        f.end();
    }
    for part in body {
        if part.kind() != SyntaxKind::Semi {
            f.space();
        }
        if part.kind() == SyntaxKind::Block {
            add(f, *part);
        } else {
            add_continued(f, *part);
        }
    }
}

/// Adds the name of a method or a constructor, with the type before it. Gives the group of the two,
/// which is broken when the name is on a line of its own.
fn type_and_name<'t>(f: &mut Formatter<'t>, parts: &[SyntaxElement<'t>]) -> Option<GroupId> {
    let (name, before) = parts.split_last()?;
    let Some((returned, annotations)) = before.split_last() else {
        add(f, *name);
        return None;
    };
    for annotation in annotations {
        add(f, *annotation);
        f.space();
    }
    f.comments_before(first_token(*returned));
    let (group, ()) = f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            add(f, *returned);
            f.line();
            add(f, *name);
        });
    });
    Some(group)
}

/// Adds the header of a method from its parameters on. Its `throws` goes to the next line when it does
/// not fit, or when there is one parameter to a line with the `)` after the last.
fn after_name<'t>(f: &mut Formatter<'t>, header: &[SyntaxElement<'t>]) {
    let mut group = None;
    for part in header {
        if part.kind() != SyntaxKind::ThrowsClause {
            // A `(` that a comment puts on a line of its own goes on with the header.
            comments_continued(f, *part);
        }
        match part {
            SyntaxElement::Node(list) if list.kind() == SyntaxKind::Parameters => {
                group = parameters(f, *list);
            }
            SyntaxElement::Node(clause) if clause.kind() == SyntaxKind::ThrowsClause => {
                let throws = |f: &mut Formatter<'t>| {
                    f.indent(IndentKind::Continuation, |f| {
                        f.line();
                        f.node(*clause);
                    });
                };
                match group {
                    Some(group) => f.group_breaking_with(group, throws),
                    None => f.group(throws),
                };
            }
            // The brackets of an array that is returned.
            _ => part_of_name(f, *part),
        }
    }
}

/// Lays out a compact constructor or an initializer, with a space between its parts.
pub(super) fn spaced<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    for (index, part) in children(node).enumerate() {
        if index > 0 {
            f.space();
        }
        add(f, part);
    }
}

/// Lays out a list of parameters or of components.
pub(super) fn parameter_list<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    parameters(f, node);
}

/// Lays out a parameter or a component of a record. Its name goes to the next line when it does not
/// fit.
pub(super) fn parameter<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let mut rest = parts.as_slice();
    modifiers(f, &mut rest);
    let Some((declared_type, mut name)) = rest.split_first() else {
        return;
    };
    let arity = take(&mut name, SyntaxKind::VariableArity);
    f.comments_before(first_token(*declared_type));
    f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            add(f, *declared_type);
            if let Some(arity) = arity {
                if first_token(arity).kind() != SyntaxKind::Ellipsis {
                    f.space();
                }
                add(f, arity);
            }
            f.line();
            for part in name {
                part_of_name(f, *part);
            }
        });
    });
}

/// Lays out the `throws` of a method. The first type stays on its line if it fits there, and the others
/// go one to a line when they do not all fit.
pub(super) fn throws<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut children = children(node);
    let (keyword, first) = (children.next(), children.next());
    f.comments_before(node.first_token());
    f.group(|f| {
        if let Some(keyword) = keyword {
            add(f, keyword);
        }
        f.indent(IndentKind::Continuation, |f| {
            if let Some(first) = first {
                f.group(|f| {
                    f.line();
                    add(f, first);
                });
            }
            super::separated(f, children);
        });
    });
}

/// Lays out the value that an element of an annotation interface has by default.
pub(super) fn default_value<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut children = children(node);
    if let (Some(keyword), Some(value)) = (children.next(), children.next()) {
        add(f, keyword);
        value_after(f, value);
    }
}
