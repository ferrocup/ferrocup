//! Fields, methods, constructors and initializers. `docs/design/format-style.md` has the layout, under
//! "Members".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::annotations::{Modifiers, first_of_type, is_of_type, with_type};
use super::lists::parameters;
use super::variables::{part_of_name, value_after, variables};
use super::{add, add_continued, children, comments_continued, first_token};
use crate::document::{GroupId, IndentKind};
use crate::formatter::{Formatter, is_parted_by_a_line_comment};

/// Takes the first part if it is of a kind.
fn take<'t>(parts: &mut &[SyntaxElement<'t>], kind: SyntaxKind) -> Option<SyntaxElement<'t>> {
    let (first, rest) = parts.split_first()?;
    if first.kind() != kind {
        return None;
    }
    *parts = rest;
    Some(*first)
}

/// Lays out a field. Its annotations are on its line if it fits there and none has an argument.
pub(super) fn field<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let mut rest = parts.as_slice();
    let modifiers = take(&mut rest, SyntaxKind::Modifiers);
    let [declared_type, declarators @ .., semicolon] = rest else {
        return;
    };
    let modifiers = modifiers.map(|modifiers| Modifiers::before_type(f, modifiers));
    let of_type = Modifiers::of_type(modifiers.as_ref());
    let rest = |f: &mut Formatter<'t>| {
        variables(f, of_type, *declared_type, declarators, Some(*semicolon));
    };
    let mut deciding = None;
    if let Some(modifiers) = &modifiers
        && modifiers.are_placed()
        && !modifiers.have_arguments()
    {
        f.comments_before(node.first_token());
        let (group, ends_in_comment) = f.group(|f| {
            let ends_in_comment = modifiers.on_one_line(f);
            rest(f);
            ends_in_comment
        });
        deciding = (declarators.len() == 1 && !ends_in_comment).then_some(group);
    } else {
        if let Some(modifiers) = &modifiers {
            modifiers.on_lines(f, first_token(*declared_type));
        }
        rest(f);
    }
    f.set_field_group(deciding);
}

/// Whether an empty line is always around a field, because it has one name and an annotation with an
/// argument, which is on a line of its own.
pub(super) fn is_apart(f: &Formatter<'_>, field: SyntaxElement<'_>) -> bool {
    let children: Vec<_> = field.node().into_iter().flat_map(children).collect();
    match children.as_slice() {
        [modifiers, _, _, _] if modifiers.kind() == SyntaxKind::Modifiers => {
            let modifiers = Modifiers::before_type(f, *modifiers);
            modifiers.are_placed() && modifiers.have_arguments()
        }
        _ => false,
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
    let mut placed = None;
    if let Some(modifiers) = take(&mut rest, SyntaxKind::Modifiers)
        && let Some(next) = rest.first()
    {
        let modifiers = if node.kind() == SyntaxKind::MethodDecl {
            Modifiers::before_type(f, modifiers)
        } else {
            Modifiers::before_name(modifiers)
        };
        modifiers.on_lines(f, first_token(*next));
        placed = Some(modifiers);
    }
    let mut of_type = Modifiers::of_type(placed.as_ref());
    let type_parameters = take(&mut rest, SyntaxKind::TypeParameters);
    // Before type parameters, the annotations are not beside the type, and stay where they are.
    if type_parameters.is_some() {
        for annotation in of_type {
            add(f, *annotation);
            f.space();
        }
        of_type = &[];
    }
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
            let name = type_and_name(f, of_type, named);
            f.end();
            name
        });
        broken = [Some(group), name];
    } else {
        broken[1] = type_and_name(f, of_type, named);
    }
    for group in broken.into_iter().flatten() {
        f.start_indent_if_broken(group);
    }
    // The `[` after the parameters starts a line before a default value that ends in a `,`.
    let parts_brackets = body.iter().any(|part| is_ended_by_a_comma(*part))
        && !has_line_comment_before_the_value(header);
    after_name(f, header, parts_brackets);
    for _ in broken.into_iter().flatten() {
        f.end();
    }
    for part in body {
        if part.kind() != SyntaxKind::Semi {
            f.space();
        }
        if part.kind() == SyntaxKind::Block {
            // So is a `{` that a line comment after the parameters puts on a line of its own.
            if !named.is_empty() && !rest.is_empty() {
                f.continue_after_comments(first_token(*part));
            }
            add(f, *part);
        } else {
            add_continued(f, *part);
        }
    }
}

/// Adds the name of a method or a constructor, with the type before it. Gives the group of the two,
/// which is broken when the name is on a line of its own.
fn type_and_name<'t>(
    f: &mut Formatter<'t>,
    of_type: &[SyntaxElement<'t>],
    parts: &[SyntaxElement<'t>],
) -> Option<GroupId> {
    let (name, before) = parts.split_last()?;
    let Some((returned, mut annotations)) = before.split_last() else {
        add(f, *name);
        return None;
    };
    // After type parameters, those that are taken for a part of the type are before it here.
    let mut of_type = of_type;
    if of_type.is_empty() {
        let count = annotations.iter().rev();
        let count = count.take_while(|part| is_of_type(f, **part)).count();
        (annotations, of_type) = annotations.split_at(annotations.len() - count);
    }
    for annotation in annotations {
        add(f, *annotation);
        f.space();
    }
    f.comments_before(first_of_type(of_type, *returned));
    let (group, ()) = f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            with_type(f, of_type, |f| add(f, *returned));
            f.line();
            add(f, *name);
        });
    });
    Some(group)
}

/// Whether a default value is an array whose last value has a `,` after it.
fn is_ended_by_a_comma(part: SyntaxElement<'_>) -> bool {
    let is_default = part.kind() == SyntaxKind::DefaultValue;
    let close = part
        .node()
        .map(SyntaxNode::last_token)
        .filter(|_| is_default);
    close.is_some_and(|close| {
        let before = std::iter::successors(close.previous(), |token| token.previous())
            .find(|token| !token.is_skipped());
        // The array has a value, which `{,}` does not, or a line comment in its place.
        let has_value = before
            .and_then(|before| {
                std::iter::successors(before.previous(), |token| token.previous())
                    .find(|token| !token.is_skipped())
            })
            .is_some_and(|value| value.kind() != SyntaxKind::LBrace)
            || before.is_some_and(is_parted_by_a_line_comment);
        close.kind() == SyntaxKind::RBrace
            && before.is_some_and(|before| before.kind() == SyntaxKind::Comma)
            && has_value
    })
}

/// Whether a line comment is between the last `[` of a header and the value of its default.
fn has_line_comment_before_the_value(header: &[SyntaxElement<'_>]) -> bool {
    let mut brackets = header.iter().rev().map(|part| first_token(*part));
    let Some(bracket) = brackets.find(|token| token.kind() == SyntaxKind::LBracket) else {
        return false;
    };
    // The `]`, `default` and the first token of the value.
    let mut after = std::iter::successors(bracket.next(), |token| token.next())
        .filter(|token| !token.is_skipped());
    after.by_ref().take(3).any(is_parted_by_a_line_comment)
}

/// Adds the header of a method from its parameters on. Its `throws` goes to the next line when it does
/// not fit, or when there is one parameter to a line with the `)` after the last.
fn after_name<'t>(f: &mut Formatter<'t>, header: &[SyntaxElement<'t>], parts_brackets: bool) {
    let mut group = None;
    // The brackets of the last dimension, when they start a line.
    let is_bracket = |part: &SyntaxElement<'_>| first_token(*part).kind() == SyntaxKind::LBracket;
    let parted = parts_brackets
        .then(|| header.iter().rposition(is_bracket))
        .flatten();
    for (index, part) in header.iter().enumerate() {
        if part.kind() != SyntaxKind::ThrowsClause {
            // A `(` that a comment puts on a line of its own goes on with the header.
            comments_continued(f, *part);
        }
        match part {
            SyntaxElement::Node(list) if list.kind() == SyntaxKind::Parameters => {
                group = parameters(f, *list, None);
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
            _ if parted == Some(index) => {
                f.indent(IndentKind::Continuation, |f| {
                    f.comments_before(first_token(*part));
                    f.hard_line();
                    part_of_name(f, *part);
                });
            }
            _ => part_of_name(f, *part),
        }
    }
}

/// Lays out a compact constructor or an initializer, with a space between its parts.
pub(super) fn spaced<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let mut rest = parts.as_slice();
    if let Some(modifiers) = take(&mut rest, SyntaxKind::Modifiers)
        && let Some(next) = rest.first()
    {
        Modifiers::before_name(modifiers).on_lines(f, first_token(*next));
    }
    for (index, part) in rest.iter().enumerate() {
        if index > 0 {
            f.space();
        }
        add(f, *part);
    }
}

/// Lays out a list of parameters or of components.
pub(super) fn parameter_list<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    parameters(f, node, None);
}

/// Lays out a parameter or a component of a record. Its name goes to the next line when it does not
/// fit. Its annotations go to a line before it first.
pub(super) fn parameter<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    // The lines of one of a lambda are where the other parameters start.
    let is_of_lambda = node
        .parent()
        .is_some_and(|list| list.kind() == SyntaxKind::LambdaParameters);
    let parts: Vec<_> = children(node).collect();
    let mut rest = parts.as_slice();
    let Some(modifiers) = take(&mut rest, SyntaxKind::Modifiers) else {
        return type_and_variable(f, &[], rest);
    };
    f.comments_before(node.first_token());
    let modifiers = Modifiers::before_type(f, modifiers);
    let of_type = Modifiers::of_type(Some(&modifiers));
    if modifiers.are_placed() {
        f.group(|f| {
            if is_of_lambda {
                match rest.first() {
                    Some(next) if modifiers.have_arguments() => {
                        modifiers.on_lines(f, first_token(*next));
                    }
                    _ => modifiers.before_parameter(f),
                }
                type_and_variable(f, of_type, rest);
            } else {
                f.start_indent(IndentKind::Continuation);
                modifiers.before_parameter(f);
                type_and_variable(f, of_type, rest);
                f.end();
            }
        });
    } else {
        modifiers.on_the_line(f);
        type_and_variable(f, of_type, rest);
    }
}

/// Adds the type and the name of a parameter. The name goes to the next line when it does not fit.
pub(super) fn type_and_variable<'t>(
    f: &mut Formatter<'t>,
    of_type: &[SyntaxElement<'t>],
    parts: &[SyntaxElement<'t>],
) {
    let Some((declared_type, mut name)) = parts.split_first() else {
        return;
    };
    let arity = take(&mut name, SyntaxKind::VariableArity);
    f.comments_before(first_of_type(of_type, *declared_type));
    f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            with_type(f, of_type, |f| {
                add(f, *declared_type);
                if let Some(arity) = arity {
                    if first_token(arity).kind() != SyntaxKind::Ellipsis {
                        f.space();
                    }
                    add(f, arity);
                }
            });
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
