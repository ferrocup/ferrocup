//! What the declarations of variables share: the type with the name after it, and the value after a
//! `=`. `docs/design/format-style.md` has the layout, under "Members".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::annotations::{first_of_type, with_type};
use super::{add, add_continued, children, first_token, separated};
use crate::document::IndentKind;
use crate::formatter::Formatter;

/// Adds a type and the variables that are declared with it, and the `;` after them if there is one.
///
/// After a comment, the `;` is on a line of its own, which goes on with the one variable.
pub(super) fn variables<'t>(
    f: &mut Formatter<'t>,
    of_type: &[SyntaxElement<'t>],
    declared_type: SyntaxElement<'t>,
    declarators: &[SyntaxElement<'t>],
    semicolon: Option<SyntaxElement<'t>>,
) {
    if let [SyntaxElement::Node(declarator)] = declarators {
        one_variable(f, of_type, declared_type, *declarator);
        if let Some(semicolon) = semicolon {
            add_continued(f, semicolon);
        }
    } else {
        several_variables(f, of_type, declared_type, declarators);
        if let Some(semicolon) = semicolon {
            add(f, semicolon);
        }
    }
}

/// Adds a type and its one variable. The name goes to the next line when it does not fit with its
/// `=`, and the value is then indented from the name, but for the value of an array.
fn one_variable<'t>(
    f: &mut Formatter<'t>,
    of_type: &[SyntaxElement<'t>],
    declared_type: SyntaxElement<'t>,
    declarator: SyntaxNode<'t>,
) {
    let parts: Vec<_> = children(declarator).collect();
    let equals = parts.iter().position(|part| part.kind() == SyntaxKind::Eq);
    let (name, value) = parts.split_at(equals.unwrap_or(parts.len()));
    f.comments_before(first_of_type(of_type, declared_type));
    f.start_indent(IndentKind::Continuation);
    let (group, ()) = f.group(|f| {
        with_type(f, of_type, |f| add(f, declared_type));
        f.line();
        for part in name {
            part_of_name(f, *part);
        }
    });
    // A `=` after a line comment is at the indent of the name.
    if let Some((equals, _)) = value.split_first() {
        f.space();
        add(f, *equals);
    }
    f.end();
    if let [_, value] = value {
        if value.kind() == SyntaxKind::ArrayInitializer {
            // Its lines are indented from the type, also after a name that is on the next line.
            return value_after(f, *value);
        }
        f.indent_if_broken(group, |f| value_after(f, *value));
    }
}

/// Adds a type and its variables, which go one to a line when they do not all fit on that of the type.
/// The first stays there if it fits.
fn several_variables<'t>(
    f: &mut Formatter<'t>,
    of_type: &[SyntaxElement<'t>],
    declared_type: SyntaxElement<'t>,
    declarators: &[SyntaxElement<'t>],
) {
    let Some((first, rest)) = declarators.split_first() else {
        return with_type(f, of_type, |f| add(f, declared_type));
    };
    f.comments_before(first_of_type(of_type, declared_type));
    // A comment after the annotations would break every line of the declaration, so they are added
    // before it starts.
    let mut of_type = of_type;
    if !of_type.is_empty() && f.has_comments_before(first_token(declared_type)) {
        for annotation in of_type {
            add(f, *annotation);
            f.space();
        }
        f.comments_before(first_token(declared_type));
        of_type = &[];
    }
    f.indent(IndentKind::Continuation, |f| {
        f.group(|f| {
            f.group(|f| {
                with_type(f, of_type, |f| add(f, declared_type));
                f.line();
                add(f, *first);
            });
            separated(f, rest.iter().copied());
        });
    });
}

/// Lays out one of several variables: its name and its value.
pub(super) fn declarator<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut is_value = false;
    for part in children(node) {
        if is_value {
            value_after(f, part);
        } else if part.kind() == SyntaxKind::Eq {
            f.space();
            add(f, part);
            is_value = true;
        } else {
            part_of_name(f, part);
        }
    }
}

/// Adds the name of a variable or of a parameter, or brackets after it.
pub(super) fn part_of_name<'t>(f: &mut Formatter<'t>, part: SyntaxElement<'t>) {
    let has_annotation = part.kind() == SyntaxKind::Dimension
        && children_of(part).any(|child| child.kind() == SyntaxKind::Annotation);
    if has_annotation {
        f.space();
    }
    add(f, part);
}

fn children_of(part: SyntaxElement<'_>) -> impl Iterator<Item = SyntaxElement<'_>> {
    part.node().into_iter().flat_map(children)
}

/// Adds a value after what gives it, a `=` or a `default`. It goes to the next line when it does not
/// fit. The value of an array stays, because its braces are where the line breaks.
pub(super) fn value_after<'t>(f: &mut Formatter<'t>, value: SyntaxElement<'t>) {
    if matches!(
        value.kind(),
        SyntaxKind::ArrayInitializer | SyntaxKind::ElementArray
    ) {
        f.space();
        add_continued(f, value);
    } else {
        f.group(|f| {
            f.indent(IndentKind::Continuation, |f| {
                f.line();
                add(f, value);
            });
        });
    }
}
