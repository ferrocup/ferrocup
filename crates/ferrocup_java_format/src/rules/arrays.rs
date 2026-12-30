//! The values of arrays, and the creation of arrays. `docs/design/format-style.md` has the layout, under
//! "Lambdas, method references, arrays and patterns".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::lists::are_short;
use super::rows::{add_rows, follows_line_comment, has_long_comment, is_split, rows_of};
use super::{add, children, first_token, separated};
use crate::document::IndentKind;
use crate::formatter::{EmptyLine, Formatter};

/// Lays out `{a, b}`.
///
/// It is on one line if it fits, unless a comma ends it. Otherwise the values are on lines between those
/// of the braces: on one line, as many to a line as fit when each is short, or else one to a line. Rows
/// of the file stay.
pub(super) fn values<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let (open, close) = (node.first_token(), node.last_token());
    let is_item = |child: &SyntaxElement<'t>| ![open, close].contains(&first_token(*child));
    let items: Vec<_> = children(node).filter(is_item).collect();
    let nodes: Vec<_> = items.iter().filter_map(|item| item.node()).collect();
    f.token(open);
    let Some(first) = nodes.first() else {
        if f.has_comments_before(close) && items.is_empty() {
            f.indent(IndentKind::Block, |f| {
                f.first_line_of_comments(close, EmptyLine::Never, EmptyLine::Never);
                f.comments_before(close);
            });
            f.hard_line();
        }
        for comma in items {
            add(f, comma);
        }
        return f.token(close);
    };
    let ends_in_comma = items
        .last()
        .is_some_and(|last| last.kind() == SyntaxKind::Comma);
    // An annotation has a line for each value, but for the value that a method gives when none is set.
    let is_in_annotation = node.kind() == SyntaxKind::ElementArray
        && node
            .parent()
            .is_none_or(|parent| parent.kind() != SyntaxKind::DefaultValue);
    f.group(|f| {
        f.indent(IndentKind::Block, |f| {
            if ends_in_comma {
                f.hard_line();
            } else {
                f.soft_line();
            }
            let is_short = nodes.len() > 1
                && are_short(f, nodes.iter().copied())
                && f.has_only_line_comments_before(close);
            // What a region hides of a list says nothing of its rows.
            let has_region = f.has_region(node);
            let rows = if has_region { None } else { rows_of(f, node) };
            if rows.is_none() {
                f.comments_before(first.first_token());
            }
            let items = items.iter().copied();
            if let Some(rows) = rows {
                add_rows(f, node, items, rows);
            } else if !has_region && is_split(node) {
                let add_split = |f: &mut Formatter<'t>| {
                    separated(f, items);
                    if has_long_comment(f, node) {
                        f.break_groups();
                    } else {
                        f.break_at_long_comment();
                    }
                };
                if is_in_annotation {
                    add_split(f);
                } else {
                    f.group(add_split);
                }
            } else if is_short {
                add_filled(f, items);
            } else if is_in_annotation {
                separated(f, items);
            } else {
                f.group(|f| separated(f, items));
            }
            f.comments_before(close);
        });
        if ends_in_comma {
            f.hard_line();
        } else {
            f.soft_line();
        }
        f.token(close);
    });
}

/// Adds values and the commas between them, as many to a line as fit. One after an array that takes several
/// lines starts a line. Beside the `}` it would look like a part of a row the next time.
fn add_filled<'t>(f: &mut Formatter<'t>, items: impl Iterator<Item = SyntaxElement<'t>>) {
    let mut is_first = true;
    // The group of the value before, if that is an array.
    let mut array = None;
    for part in items {
        if part.kind() == SyntaxKind::Comma {
            // One after a line comment starts a line itself, and the values are in no rows then.
            if follows_line_comment(first_token(part)) {
                array = None;
            }
            add(f, part);
            continue;
        }
        let add_value = |f: &mut Formatter<'t>| {
            if !is_first {
                f.line();
            }
            f.group(|f| add(f, part)).0
        };
        let (_, value) = match array {
            Some(array) => f.group_breaking_with(array, add_value),
            None => f.group(add_value),
        };
        is_first = false;
        // Any other value ends further in than it starts when it takes several lines.
        let is_array = matches!(
            part.kind(),
            SyntaxKind::ArrayInitializer | SyntaxKind::ElementArray
        );
        let has_values = part
            .node()
            .is_some_and(|value| value.children().next().is_some());
        array = (is_array && has_values).then_some(value);
    }
}

/// Lays out `new int[a][] {b}`. The lengths go to the next line when they do not fit, as many to a line as
/// fit. One after another that takes several lines starts a line.
pub(super) fn creation<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let is_length = |part: &SyntaxElement<'t>| part.kind() == SyntaxKind::DimensionExpr;
    let is_values = |part: &SyntaxElement<'t>| part.kind() == SyntaxKind::ArrayInitializer;
    let lengths = parts.iter().position(is_length).unwrap_or(parts.len());
    let (before, rest) = parts.split_at(lengths);
    let after = rest
        .iter()
        .position(|part| !is_length(part))
        .unwrap_or(rest.len());
    let (lengths, after) = rest.split_at(after);
    let (values, brackets): (Vec<_>, Vec<_>) = after.iter().copied().partition(is_values);
    f.comments_before(node.first_token());
    for (index, part) in before.iter().enumerate() {
        if index == 1 || is_values(part) || has_annotation(*part) {
            f.space();
        }
        add(f, *part);
    }
    if !lengths.is_empty() {
        f.indent(IndentKind::Continuation, |f| {
            // The group of the brackets before, after which a line starts when those take several.
            let mut before = None;
            for part in lengths.iter().copied().chain(brackets) {
                let add_part = |f: &mut Formatter<'t>| {
                    if has_annotation(part) {
                        f.line();
                    } else {
                        f.comments_joined(first_token(part));
                        f.soft_line();
                    }
                    f.comments_before(first_token(part));
                    f.group(|f| add(f, part)).0
                };
                let (_, lines) = match before {
                    Some(before) => f.group_breaking_with(before, add_part),
                    None => f.group(add_part),
                };
                before = Some(lines);
            }
        });
    }
    for values in values {
        f.space();
        add(f, values);
    }
}

/// Lays out `[a]`, with a space after each annotation before it.
pub(super) fn length<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    for part in children(node) {
        add(f, part);
        if part.kind() == SyntaxKind::Annotation {
            f.space();
        }
    }
}

/// Whether brackets have an annotation.
fn has_annotation(brackets: SyntaxElement<'_>) -> bool {
    matches!(
        brackets.kind(),
        SyntaxKind::Dimension | SyntaxKind::DimensionExpr
    ) && first_token(brackets).kind() == SyntaxKind::At
}
