//! Types. `docs/design/format-style.md` has the layout, under "Types and lists".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::lists::type_list;
use super::variables::part_of_name;
use super::{add, children, first_token, last_token};
use crate::document::IndentKind;
use crate::formatter::Formatter;

/// Lays out a type that is a word, a dimension, the `...` of a parameter, or one name of the type of a
/// class: its annotations with a space after each, and what is after them, which goes to the next line
/// when all does not fit.
pub(super) fn annotated<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let is_annotation = |part: &&SyntaxElement<'t>| part.kind() == SyntaxKind::Annotation;
    let (annotations, rest) = parts.split_at(parts.iter().take_while(is_annotation).count());
    // A comment can break the lines, and those would then not be the same the next time.
    // In a `new` or a cast, type arguments break instead, as google-java-format 2.0.0 has it.
    let has_arguments = rest
        .iter()
        .any(|part| part.kind() == SyntaxKind::TypeArguments);
    let is_in_expression = || {
        let is_type = |kind| matches!(kind, SyntaxKind::ClassType | SyntaxKind::ClassTypePart);
        let mut above = std::iter::successors(node.parent(), |node| node.parent());
        above
            .find(|node| !is_type(node.kind()))
            .is_some_and(|node| matches!(node.kind(), SyntaxKind::NewExpr | SyntaxKind::CastExpr))
    };
    if annotations.is_empty()
        || rest.is_empty()
        || has_arguments && is_in_expression()
        || f.has_comments_before(node.last_token())
    {
        return spaced(f, parts.into_iter());
    }
    after_annotations(f, node, annotations, |f| spaced(f, rest.iter().copied()));
}

/// Lays out an array type. A dimension with an annotation has a space before it.
pub(super) fn array<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    children(node).for_each(|part| part_of_name(f, part));
}

/// Lays out type parameters or type arguments.
pub(super) fn list<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    f.comments_before(node.first_token());
    f.start_group();
    type_list(f, node);
}

/// Lays out a type parameter. Its name goes to the next line when it does not fit after its
/// annotations.
pub(super) fn parameter<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let is_annotation = |part: &&SyntaxElement<'t>| part.kind() == SyntaxKind::Annotation;
    let (annotations, rest) = parts.split_at(parts.iter().take_while(is_annotation).count());
    after_annotations(f, node, annotations, |f| {
        for (index, part) in rest.iter().enumerate() {
            if index > 0 {
                f.space();
            }
            add(f, *part);
        }
    });
}

/// Adds annotations and what they are before, which goes to the next line when all does not fit.
fn after_annotations<'t>(
    f: &mut Formatter<'t>,
    node: SyntaxNode<'t>,
    annotations: &[SyntaxElement<'t>],
    contents: impl FnOnce(&mut Formatter<'t>),
) {
    let Some((last, before)) = annotations.split_last() else {
        return contents(f);
    };
    f.comments_before(node.first_token());
    f.group(|f| {
        for annotation in before {
            add(f, *annotation);
            f.space();
        }
        add(f, *last);
        f.line();
        contents(f);
    });
}

/// Lays out what a type parameter extends.
pub(super) fn bound<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut children = children(node);
    let Some(keyword) = children.next() else {
        return;
    };
    f.comments_before(node.first_token());
    f.group(|f| {
        add(f, keyword);
        f.indent(IndentKind::Continuation, |f| {
            f.line();
            joined(f, children.collect());
        });
    });
}

/// Lays out the types of a cast that are joined by `&`.
pub(super) fn intersection<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    joined(f, children(node).collect());
}

/// Adds types with a `&` between each two: as many to a line as fit, each `&` before its type.
fn joined<'t>(f: &mut Formatter<'t>, parts: Vec<SyntaxElement<'t>>) {
    let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
        return;
    };
    f.comments_before(first_token(*first));
    // A comment can break the lines, and those would then not be the same the next time.
    let before_and = if f.has_comments_before(last_token(*last)) {
        Formatter::space
    } else {
        Formatter::line
    };
    let add_parts = |f: &mut Formatter<'t>| {
        for part in parts {
            if part.kind() == SyntaxKind::Amp {
                before_and(f);
                add(f, part);
                f.space();
            } else {
                add(f, part);
            }
        }
    };
    f.indent(IndentKind::Continuation, |f| f.fill(add_parts));
}

/// Lays out a wildcard. What bounds it goes to the next line when it does not fit.
pub(super) fn wildcard<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let is_annotation = |part: &&SyntaxElement<'t>| part.kind() == SyntaxKind::Annotation;
    let (annotations, rest) = parts.split_at(parts.iter().take_while(is_annotation).count());
    after_annotations(f, node, annotations, |f| {
        if let Some(question) = rest.first() {
            add(f, *question);
        }
        if let [_, keyword, bound] = rest {
            f.space();
            f.comments_before(first_token(*keyword));
            f.group(|f| {
                add(f, *keyword);
                f.indent(IndentKind::Continuation, |f| {
                    f.line();
                    add(f, *bound);
                });
            });
        }
    });
}

/// Lays out the type of a class. When a qualified one does not fit, it breaks before a `.`, with as many
/// names to a line as fit. When the last name has type arguments, they break with the names.
pub(super) fn class<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let Some((first, rest)) = parts.split_first() else {
        return;
    };
    f.comments_before(node.first_token());
    if rest.is_empty() {
        return add(f, *first);
    }
    // A comment can break the lines, and those would then not be the same the next time.
    if f.has_comments_before(node.last_token()) {
        return f.indent(IndentKind::Continuation, |f| {
            for part in &parts {
                add(f, *part);
            }
        });
    }
    let arguments = last_arguments(node);
    let last = node.children().last();
    let name = |f: &mut Formatter<'t>, part: SyntaxElement<'t>| match part {
        SyntaxElement::Node(part) if Some(part) == last => {
            let parts = children(part);
            let parts: Vec<_> = parts
                .filter(|part| part.kind() != SyntaxKind::TypeArguments)
                .collect();
            spaced(f, parts.into_iter());
        }
        _ => add(f, part),
    };
    f.start_group();
    f.start_indent(IndentKind::Continuation);
    if arguments.is_some() {
        f.start_indent(IndentKind::Continuation);
    }
    f.fill(|f| {
        add(f, *first);
        for part in rest {
            if part.kind() == SyntaxKind::Dot {
                f.soft_line();
            }
            name(f, *part);
        }
    });
    f.end();
    if let Some(arguments) = arguments {
        f.end();
        type_list(f, arguments);
    } else {
        f.end();
    }
}

/// Adds the annotations and the name of a part of a type.
fn spaced<'t>(f: &mut Formatter<'t>, parts: impl Iterator<Item = SyntaxElement<'t>>) {
    for part in parts {
        add(f, part);
        if part.kind() == SyntaxKind::Annotation {
            f.space();
        }
    }
}

/// The type arguments of the last name of a type.
fn last_arguments(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let last = node.children().last()?.children().last()?;
    (last.kind() == SyntaxKind::TypeArguments).then_some(last)
}
