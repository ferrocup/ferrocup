//! `switch` and `try`. `docs/design/format-style.md` has the layout, under "Switch and try".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use super::annotations::Modifiers;
use super::members::type_and_variable;
use super::{add, children, first_token};
use crate::document::IndentKind;
use crate::formatter::{EmptyLine, Formatter};
use crate::tokens::is_comment;

/// Lays out a `switch`, with or without a value, or a `catch`.
pub(super) fn with_parentheses<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    for part in children(node) {
        if matches!(
            part.kind(),
            SyntaxKind::LParen | SyntaxKind::SwitchBlock | SyntaxKind::Block
        ) {
            f.space();
        }
        add(f, part);
    }
}

/// Lays out the braces of a `switch`, which are on two lines when nothing is in them. A comment before
/// the `}` is where the statements of a label are.
pub(super) fn switch_block<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let close = node.last_token();
    let mut children = children(node);
    if let Some(open) = children.next() {
        add(f, open);
    }
    f.start_indent(IndentKind::Block);
    let mut is_empty = true;
    for case in children.filter(|child| first_token(*child) != close) {
        if is_empty {
            f.first_line_before(first_token(case), EmptyLine::Never);
        } else {
            f.line_break_before(first_token(case), EmptyLine::AsInFile);
        }
        add(f, case);
        is_empty = false;
    }
    if f.has_comments_before(close) {
        f.indent(IndentKind::Block, |f| {
            if is_empty {
                f.first_line_of_comments(close, EmptyLine::Never, EmptyLine::Never);
            } else {
                f.line_break_before(close, EmptyLine::AsInFile);
            }
            f.comments_before(close);
        });
    }
    f.end();
    f.line_break_before(close, EmptyLine::Never);
    f.token(close);
}

/// Lays out a label with a `:` and the statements after it, each on lines of its own.
pub(super) fn group<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut children = children(node);
    if let (Some(label), Some(colon)) = (children.next(), children.next()) {
        add(f, label);
        add(f, colon);
    }
    f.indent(IndentKind::Block, |f| {
        let mut empty = EmptyLine::Never;
        for statement in children {
            if f.is_removed(statement) {
                continue;
            }
            f.line_break_before(first_token(statement), empty);
            add(f, statement);
            empty = EmptyLine::AsInFile;
        }
    });
}

/// Lays out a label with a `->` and what comes after it. That goes to the next line when it does not
/// fit, unless it is a block.
pub(super) fn rule<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let [label, arrow, body] = parts.as_slice() else {
        return;
    };
    let label_and_arrow = |f: &mut Formatter<'t>| {
        f.indent(IndentKind::Continuation, |f| {
            add(f, *label);
            f.space();
            add(f, *arrow);
        });
    };
    f.comments_before(node.first_token());
    if body.kind() == SyntaxKind::Block {
        label_and_arrow(f);
        f.space();
        add(f, *body);
    } else {
        f.group(|f| {
            label_and_arrow(f);
            f.indent(IndentKind::Continuation, |f| {
                f.line();
                add(f, *body);
            });
        });
    }
}

/// Lays out a label. When it does not fit, its guard goes to the next line, and when its parts still do
/// not fit, each of them is on a line of its own.
pub(super) fn label<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let Some((keyword, mut parts)) = parts.split_first() else {
        return;
    };
    add(f, *keyword);
    let Some(first) = parts.first() else {
        return;
    };
    f.space();
    // In a rule the whole label is at a continuation already.
    let is_in_rule = node
        .parent()
        .is_some_and(|parent| parent.kind() == SyntaxKind::SwitchRule);
    if !is_in_rule {
        f.start_indent(IndentKind::Continuation);
    }
    f.comments_before(first_token(*first));
    let guard = parts
        .split_last()
        .filter(|(last, _)| last.kind() == SyntaxKind::Guard);
    if let Some((_, before)) = guard {
        parts = before;
    }
    f.group(|f| {
        f.group(|f| {
            for part in parts {
                add(f, *part);
                if part.kind() == SyntaxKind::Comma {
                    f.line();
                }
            }
        });
        if let Some((guard, _)) = guard {
            f.line();
            // A comment right after the `when` does not break before it.
            let after = guard.node().and_then(|guard| guard.children().next());
            let is_after_comment = after.is_some_and(|after| {
                let first = after.first_token();
                f.has_comments_before(first) && !is_after_block_comments_on_its_line(first)
            });
            if is_after_comment {
                f.hanging(false, |f| {
                    f.end_first_line();
                    add(f, *guard);
                });
            } else {
                add(f, *guard);
            }
        }
    });
    if !is_in_rule {
        f.end();
    }
}

/// Lays out a `try`, a `finally` or the guard of a label, with a space between its parts.
pub(super) fn spaced<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    for (index, part) in children(node).enumerate() {
        if index > 0 {
            f.space();
        }
        add(f, part);
    }
}

/// Lays out the resources of a `try`. A single one is on the line of the `try`, and several go one to a
/// line.
pub(super) fn resources<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let is_single = node.children().nth(1).is_none();
    let mut children = children(node).peekable();
    if let Some(open) = children.next() {
        add(f, open);
    }
    let mut resources = |f: &mut Formatter<'t>| {
        while let Some(part) = children.next() {
            add(f, part);
            if part.kind() == SyntaxKind::Semi {
                match children.peek() {
                    Some(SyntaxElement::Node(next)) => {
                        f.line_break_before(next.first_token(), EmptyLine::Never);
                    }
                    _ => f.space(),
                }
            }
        }
    };
    if is_single {
        resources(f);
    } else {
        f.indent(IndentKind::Continuation, resources);
    }
}

/// Lays out the parameter of a `catch`. One of a single type goes to the next line when it does not
/// fit. One of several stays, and has one type to a line.
pub(super) fn catch_parameter<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let (modifiers, rest) = match parts.as_slice() {
        [first, rest @ ..] if first.kind() == SyntaxKind::Modifiers => (Some(*first), rest),
        all => (None, all),
    };
    let Some(declared_type) = rest.first() else {
        return;
    };
    let modifiers = modifiers.map(|modifiers| Modifiers::before_type(f, modifiers));
    let of_type = Modifiers::of_type(modifiers.as_ref());
    if rest.iter().any(|part| part.kind() == SyntaxKind::Pipe) {
        f.indent(IndentKind::Continuation, |f| {
            // A comment before the types does not break them.
            f.comments_before(node.first_token());
            f.group(|f| {
                if let Some(modifiers) = &modifiers {
                    if modifiers.are_placed() {
                        modifiers.on_one_line(f);
                    } else {
                        modifiers.on_the_line(f);
                    }
                }
                several_types(f, of_type, rest);
            });
        });
        return;
    }
    f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            f.soft_line();
            f.comments_before(node.first_token());
            f.group(|f| {
                if let Some(modifiers) = &modifiers {
                    if modifiers.have_arguments() {
                        modifiers.on_lines(f, first_token(*declared_type));
                    } else if modifiers.are_placed() {
                        modifiers.on_one_line(f);
                    } else {
                        modifiers.on_the_line(f);
                    }
                }
                type_and_variable(f, of_type, rest);
            });
        });
    });
}

/// Adds the types of a `catch` and its name. A line can break before each `|`, and before the name when
/// the last type and the name do not fit on one line.
fn several_types<'t>(
    f: &mut Formatter<'t>,
    of_type: &[SyntaxElement<'t>],
    parts: &[SyntaxElement<'t>],
) {
    let is_pipe = |part: &SyntaxElement<'t>| part.kind() == SyntaxKind::Pipe;
    let last_type = parts
        .iter()
        .rposition(is_pipe)
        .map_or(0, |last_pipe| last_pipe + 1);
    let (types, last) = parts.split_at(last_type);
    // Those that are taken for a part of the type are before the first one.
    for annotation in of_type {
        add(f, *annotation);
        f.space();
    }
    for part in types {
        if is_pipe(part) {
            f.line();
        }
        add(f, *part);
        if is_pipe(part) {
            f.space();
        }
    }
    type_and_variable(f, &[], last);
}

/// Whether only block comments are between `token` and the code before it, all on its line.
fn is_after_block_comments_on_its_line(token: SyntaxToken<'_>) -> bool {
    std::iter::successors(token.previous(), |before| before.previous())
        .take_while(|before| before.is_skipped())
        .all(|before| {
            before.kind() == SyntaxKind::BlockComment
                || !is_comment(before.kind()) && !before.text().contains(['\n', '\r'])
        })
}
