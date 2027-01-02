//! Declarations of classes, interfaces, enums, records and annotation interfaces.
//! `docs/design/format-style.md` has the layout, under "Type declarations".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use super::annotations::Modifiers;
use super::declarations::Lines;
use super::lists::{parameters, type_list};
use super::{add, children, comments_continued, first_token, separated};
use crate::document::{GroupId, IndentKind};
use crate::formatter::{
    EmptyLine, Formatter, is_followed_by_a_line_comment, is_parted_by_a_line_comment,
};

/// Lays out the declaration of a type.
///
/// Each clause of the header goes to a line of its own when it does not fit where it is, or when the
/// clause before it did not fit on one line.
pub(super) fn type_declaration<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    f.comments_before(node.first_token());
    let mut previous: Option<SyntaxKind> = None;
    let mut type_parameters = None;
    // The type parameters of a record, once they are added.
    let mut of_record = None;
    // The last clause, or the components of a record, once there is one.
    let mut clause = None;
    // Whether the `@` of an annotation interface is before.
    let mut has_at_sign = false;
    let mut children = children(node).peekable();
    while let Some(child) = children.next() {
        match child.kind() {
            SyntaxKind::Modifiers => {
                if let Some(next) = children.peek() {
                    Modifiers::before_name(child).on_lines(f, first_token(*next));
                }
                continue;
            }
            // They break inside the first clause's indent, so they are added with it.
            SyntaxKind::TypeParameters if node.kind() != SyntaxKind::RecordDecl => {
                type_parameters = Some(child);
                continue;
            }
            SyntaxKind::TypeParameters => {
                // Components go to a line of their own once the type parameters break.
                if let Some(list) = child.node() {
                    f.comments_before(list.first_token());
                    // A comment on the line of the `<` does not part the components, unless the
                    // type parameters break all the same.
                    let is_after_comment = is_followed_by_a_line_comment(list.first_token());
                    let group = f.start_group();
                    let of_items = type_list(f, list);
                    of_record = if is_after_comment {
                        of_items
                    } else {
                        Some(group)
                    };
                }
            }
            SyntaxKind::RecordHeader => {
                // Nor does one before the `(`.
                if is_parted_by_a_line_comment(first_token(child)) {
                    of_record = None;
                }
                comments_continued(f, child);
                clause = child
                    .node()
                    .and_then(|header| parameters(f, header, of_record));
            }
            SyntaxKind::ExtendsClause
            | SyntaxKind::ImplementsClause
            | SyntaxKind::PermitsClause => {
                let type_parameters = type_parameters.take();
                clause = Some(header_clause(f, clause, type_parameters, child));
            }
            _ => {
                if let Some(type_parameters) = type_parameters.take() {
                    add(f, type_parameters);
                }
                // A line break can be before `class`, `interface` or `record` when something is
                // before it on its line, and before the name of an `enum` or of an annotation type.
                // google-java-format 2.0.0 has each so.
                match (previous, child.kind()) {
                    (
                        None,
                        SyntaxKind::ClassKw | SyntaxKind::InterfaceKw | SyntaxKind::RecordKw,
                    ) if !f.starts_line() => {
                        let name = children.next();
                        f.group(|f| {
                            f.line();
                            add(f, child);
                            if let Some(name) = name {
                                f.space();
                                add(f, name);
                            }
                        });
                    }
                    (Some(SyntaxKind::EnumKw), _) => {
                        f.group(|f| {
                            f.indent(IndentKind::Continuation, |f| {
                                f.line();
                                add(f, child);
                            });
                        });
                    }
                    (Some(SyntaxKind::InterfaceKw), _) if has_at_sign => {
                        f.group(|f| {
                            f.line();
                            add(f, child);
                        });
                    }
                    // The `@interface` of an annotation interface is written as one word.
                    (Some(SyntaxKind::At), _) => {
                        has_at_sign = true;
                        add(f, child);
                    }
                    (previous, _) => {
                        if previous.is_some() {
                            f.space();
                        }
                        add(f, child);
                    }
                }
            }
        }
        previous = Some(child.kind());
    }
}

/// Adds a clause of a header after a line break that is made when the clause does not fit, or when
/// `previous` is broken. Gives the group of the clause.
fn header_clause<'t>(
    f: &mut Formatter<'t>,
    previous: Option<GroupId>,
    type_parameters: Option<SyntaxElement<'t>>,
    clause: SyntaxElement<'t>,
) -> GroupId {
    let contents = |f: &mut Formatter<'t>| {
        f.start_indent(IndentKind::Continuation);
        if let Some(type_parameters) = type_parameters {
            add(f, type_parameters);
        }
        f.line();
        let (clause, ()) = f.group(|f| add(f, clause));
        f.end();
        clause
    };
    match previous {
        Some(previous) => f.group_breaking_with(previous, contents).1,
        None => f.group(contents).1,
    }
}

/// Lays out an `extends`, an `implements` or a `permits` with its types, which go one to a line when
/// they do not fit. Those of an enum go to a line of their own together, and fill it.
pub(super) fn clause<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut children = children(node);
    if let Some(keyword) = children.next() {
        add(f, keyword);
    }
    let is_of_enum = node
        .parent()
        .is_some_and(|parent| parent.kind() == SyntaxKind::EnumDecl);
    if is_of_enum {
        f.group(|f| {
            f.indent(IndentKind::Continuation, |f| {
                f.line();
                if let Some(first) = node.children().next() {
                    f.comments_before(first.first_token());
                }
                // The lines of a fill with a block comment in it could be others the next time.
                if f.has_only_comments_to_fill_with(node.last_token()) {
                    f.fill(|f| separated(f, children));
                } else {
                    f.group(|f| separated(f, children));
                }
            });
        });
    } else {
        f.space();
        if node.children().nth(1).is_some() {
            f.group(|f| f.indent(IndentKind::Continuation, |f| separated(f, children)));
        } else {
            children.for_each(|child| add(f, child));
        }
    }
}

/// Lays out the body of a class, with each member on lines of its own.
pub(super) fn class_body<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut children = children(node);
    if let Some(open) = children.next() {
        add(f, open);
    }
    let close = node.last_token();
    let mut lines = Lines::of_body();
    f.start_indent(IndentKind::Block);
    for child in children.filter(|child| first_token(*child) != close) {
        if f.is_removed(child) {
            continue;
        }
        lines.start(f, child);
        add(f, child);
    }
    lines.finish(f);
    end_body(f, close, lines.is_empty(), [EmptyLine::Never; 3]);
}

/// Ends the indent of a body and adds its `}`, on a line of its own unless nothing is in the body.
///
/// The empty lines are the one before the first comment of a body that has nothing else, the one after
/// such comments when all of them follow the `{` on its line, and the one before the `}`. None is right
/// after a `/** */`.
pub(super) fn end_body<'t>(
    f: &mut Formatter<'t>,
    close: SyntaxToken<'t>,
    is_empty: bool,
    [first_line, after_comments, mut last_line]: [EmptyLine; 3],
) {
    let has_comments = f.has_comments_before(close);
    if has_comments {
        if is_empty {
            if f.first_line_of_comments(close, first_line, after_comments) {
                last_line = after_comments;
            }
        } else {
            f.line_break_before(close, EmptyLine::AsInFile);
        }
        f.comments_before(close);
        if f.is_after_documentation(close) {
            last_line = EmptyLine::Never;
        }
    }
    f.end();
    if has_comments || !is_empty {
        f.line_break_before(close, last_line);
    }
    f.token(close);
}

/// Lays out the body of an enum: each constant on lines of its own, and what comes after the `;` that
/// ends them as in the body of a class.
pub(super) fn enum_body<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut children = children(node);
    if let Some(open) = children.next() {
        add(f, open);
    }
    let close = node.last_token();
    f.start_indent(IndentKind::Block);
    let mut previous = None;
    let mut members: Option<Lines<'t>> = None;
    // Whether the last constant has arguments, and an empty line between them and the `,` after it.
    let mut has_arguments = false;
    let mut is_parted = false;
    // The group of that constant. The empty line goes after the `,` only when it is not broken.
    let mut constant = None;
    for child in children.filter(|child| first_token(*child) != close) {
        if f.is_removed(child) {
            continue;
        }
        let kind = child.kind();
        if let Some(members) = &mut members {
            members.start(f, child);
        } else if previous.is_none() {
            f.first_line_before(first_token(child), EmptyLine::Never);
        } else if kind == SyntaxKind::EnumConstant {
            f.line_break_before(first_token(child), EmptyLine::AsInFile);
            if let Some(group) = constant.filter(|_| is_parted) {
                f.empty_line_if_flat(group);
            }
        } else if kind == SyntaxKind::Semi && previous == Some(SyntaxKind::Comma) {
            f.line_break_before(first_token(child), EmptyLine::Never);
        }
        is_parted = has_arguments
            && kind == SyntaxKind::Comma
            && !f.has_comments_before(first_token(child))
            && !f.ends_in_line_comment()
            && f.is_after_empty_line(first_token(child).id().get());
        has_arguments = child.node().is_some_and(|constant| {
            let arguments = constant
                .children()
                .find(|part| part.kind() == SyntaxKind::Arguments);
            arguments.is_some_and(|list| list.children().next().is_some())
        });
        f.constant_group = None;
        add(f, child);
        if kind == SyntaxKind::EnumConstant {
            constant = f.constant_group;
        }
        if members.is_none() && kind == SyntaxKind::Semi {
            members = Some(Lines::after(child));
        }
        previous = Some(kind);
    }
    if let Some(mut members) = members {
        members.finish(f);
    }
    end_body(f, close, previous.is_none(), [EmptyLine::Never; 3]);
}

/// Lays out an enum constant.
pub(super) fn enum_constant<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut children = children(node).peekable();
    // The group of the arguments and the body, which the annotations and the name are not in.
    let mut group = None;
    while let Some(child) = children.next() {
        if child.kind() == SyntaxKind::Arguments {
            group = Some(f.start_group());
        }
        if child.kind() == SyntaxKind::Modifiers
            && let Some(next) = children.peek()
        {
            Modifiers::before_name(child).on_lines(f, first_token(*next));
            continue;
        }
        if child.kind() == SyntaxKind::ClassBody {
            f.space();
        }
        add(f, child);
    }
    if group.is_some() {
        f.end();
        f.constant_group = group;
    }
}
