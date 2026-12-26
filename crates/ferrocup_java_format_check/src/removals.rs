//! What is allowed to be gone from the inside of a file: semicolons that declare and do nothing, and
//! the empty parentheses of an annotation.
//!
//! `docs/design/format-style.md` says when, under "Further rewrites the tool makes".

use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::SyntaxKind;

use crate::entries::Entry;

/// Takes out of `before`, the entries of a file, what `after`, those of the result, does not have and
/// the style lets go.
///
/// The nodes of the two are gone through side by side. Semicolons next to each other are all there, or
/// just those that have to stay. Anything else leaves `before` as it is there, and unlike `after`.
pub(crate) fn allow(
    before: &mut Vec<Entry<'_>>,
    after: &[Entry<'_>],
    settings: &FormatterSettings,
) {
    let mut gone = Vec::new();
    let mut pairs = vec![(0, 0)];
    while let Some((node, other)) = pairs.pop() {
        if settings.remove_empty_annotation_parentheses {
            gone.extend(parentheses(before, node, after, other));
        }
        let (items, others) = (items(before, node), items(after, other));
        if settings.remove_redundant_semicolons {
            gone.extend(semicolons(before, node, &items, after, &others));
        }
        // The imports have rules of their own, and hold neither.
        let nodes = |entries: &[Entry<'_>], items: Vec<Range<usize>>| -> Vec<usize> {
            let nodes = items.into_iter().filter(|item| {
                item.len() > 1
                    && !is_semicolon(entries, item)
                    && !is_kind(entries, item.start, SyntaxKind::ImportDecl)
            });
            nodes.map(|item| item.start).collect()
        };
        let (nodes, others) = (nodes(before, items), nodes(after, others));
        pairs.extend(nodes.into_iter().zip(others));
    }
    gone.sort_by_key(|range| range.start);
    take_out(before, &gone);
}

/// Takes entries out, and out of the counts of the nodes that they are in.
fn take_out(entries: &mut Vec<Entry<'_>>, gone: &[Range<usize>]) {
    if gone.is_empty() {
        return;
    }
    // How many are gone before each entry, and before the end.
    let mut before = Vec::with_capacity(entries.len() + 1);
    let mut count = 0;
    let mut rest = gone.iter().peekable();
    for index in 0..=entries.len() {
        while rest.next_if(|range| range.end <= index).is_some() {}
        before.push(count);
        count += usize::from(rest.peek().is_some_and(|range| range.contains(&index)));
    }
    let gone_at = |index: usize| before.get(index).copied().unwrap_or(count);
    let mut index = 0;
    entries.retain_mut(|entry| {
        let (start, end) = (index + 1, index + 1 + entry.beneath);
        let is_gone = gone_at(index) != gone_at(start);
        entry.beneath -= gone_at(end) - gone_at(start);
        index += 1;
        !is_gone
    });
    // No node ends in a comment. One at the end of a group without the last `;` is after the group.
    for index in 0..entries.len() {
        let group = entries
            .get(index..)
            .filter(|entries| is_kind(entries, 0, SyntaxKind::SwitchGroup))
            .and_then(|entries| entries.get(..=entries.first()?.beneath));
        let Some(group) = group else {
            continue;
        };
        let after = group.iter().rev().take_while(|entry| is_beside(entry));
        let after = after.count();
        if let Some(group) = entries.get_mut(index) {
            group.beneath -= after;
        }
    }
}

/// What is right in a node, each with all that is in it: the nodes and the tokens, comments and
/// whitespace apart.
fn items(entries: &[Entry<'_>], node: usize) -> Vec<Range<usize>> {
    let end = entries.get(node).map_or(0, |node| node.beneath) + node + 1;
    let mut items = Vec::new();
    let mut start = node + 1;
    while let Some(entry) = entries.get(start).filter(|_| start < end) {
        let item = start..start + entry.beneath + 1;
        start = item.end;
        if !is_beside(entry) {
            items.push(item);
        }
    }
    items
}

/// Whether an entry is whitespace, which is listed only when it is an escape.
fn is_escape(entries: &[Entry<'_>], index: usize) -> bool {
    is_kind(entries, index, SyntaxKind::Whitespace)
        || is_kind(entries, index, SyntaxKind::LineTerminator)
}

/// Whether an entry is a comment, or whitespace that is an escape.
fn is_beside(entry: &Entry<'_>) -> bool {
    entry.kind.is_comment() || is_escape(std::slice::from_ref(entry), 0)
}

fn is_kind(entries: &[Entry<'_>], index: usize, kind: SyntaxKind) -> bool {
    entries.get(index).is_some_and(|entry| entry.kind == kind)
}

/// Whether an item is a `;` that is a declaration or a statement of its own, or that ends the constants
/// of an enum.
fn is_semicolon(entries: &[Entry<'_>], item: &Range<usize>) -> bool {
    is_kind(entries, item.start, SyntaxKind::Semi)
        || is_kind(entries, item.start, SyntaxKind::EmptyStmt)
}

/// The parentheses of the annotation at `node`, if it has empty ones and the one at `other` has none.
fn parentheses(
    before: &[Entry<'_>],
    node: usize,
    after: &[Entry<'_>],
    other: usize,
) -> Option<Range<usize>> {
    let is_annotation = |entries, index| is_kind(entries, index, SyntaxKind::Annotation);
    if !is_annotation(before, node) || !is_annotation(after, other) {
        return None;
    }
    let has_arguments = |entries: &[Entry<'_>], item: &Range<usize>| {
        is_kind(entries, item.start, SyntaxKind::AnnotationArguments)
    };
    let items = items(before, node);
    let arguments = items.last().filter(|item| has_arguments(before, item))?;
    // Nothing but the two, and nothing between them and the name.
    let is_empty = arguments.len() == 3
        && !before.get(arguments.start)?.is_off
        && !is_beside(before.get(arguments.start - 1)?);
    let is_gone = !self::items(after, other)
        .iter()
        .any(|item| has_arguments(after, item));
    (is_empty && is_gone).then(|| arguments.clone())
}

/// The semicolons of the node at `node` that are gone from the one that it became. The items are what
/// is right in the two.
fn semicolons(
    before: &[Entry<'_>],
    node: usize,
    items: &[Range<usize>],
    after: &[Entry<'_>],
    others: &[Range<usize>],
) -> Vec<Range<usize>> {
    let Some(kind) = before.get(node).map(|node| node.kind) else {
        return Vec::new();
    };
    // Anywhere else a `;` is the end of something, or the whole body of a statement.
    if !matches!(
        kind,
        SyntaxKind::CompilationUnit
            | SyntaxKind::ClassBody
            | SyntaxKind::EnumBody
            | SyntaxKind::Block
            | SyntaxKind::SwitchGroup
    ) {
        return Vec::new();
    }
    // The runs of semicolons, one before each other item. The imports can have changed places.
    let runs = |entries: &[Entry<'_>], items: &[Range<usize>]| {
        let mut runs = vec![Vec::new()];
        for item in items {
            if is_kind(entries, item.start, SyntaxKind::ImportDecl) {
                continue;
            }
            match runs.last_mut() {
                Some(run) if is_semicolon(entries, item) => run.push(item.clone()),
                _ => runs.push(Vec::new()),
            }
        }
        runs
    };
    let kinds: Vec<SyntaxKind> = items
        .iter()
        .filter(|item| !is_semicolon(before, item))
        .filter_map(|item| Some(before.get(item.start)?.kind))
        .collect();
    let needed = match kind {
        // Something is there besides the two braces.
        SyntaxKind::EnumBody if kinds.len() > 2 => true,
        // Only the label is, and its colon.
        SyntaxKind::SwitchGroup if kinds.len() == 2 => true,
        _ => false,
    };
    let first = items.iter().find(|item| is_semicolon(before, item));
    let first = first.filter(|_| needed);
    // What comes after each run, which a documentation comment before it could come to be of.
    let mut next = kinds.iter().filter(|kind| **kind != SyntaxKind::ImportDecl);
    let mut gone = Vec::new();
    let others = runs(after, others);
    for (index, run) in runs(before, items).into_iter().enumerate() {
        let next = next.next();
        if run.is_empty() {
            continue;
        }
        let can_be_documented = next.is_some_and(|next| match kind {
            SyntaxKind::Block | SyntaxKind::SwitchGroup => is_declaration(*next),
            _ => !matches!(next, SyntaxKind::RBrace | SyntaxKind::Eof),
        });
        let (stay, go): (Vec<_>, Vec<_>) = run.into_iter().partition(|item| {
            Some(item) == first
                || before.get(item.start).is_none_or(|entry| entry.is_off)
                || [item.start - 1, item.end]
                    .iter()
                    .any(|&beside| is_escape(before, beside))
                || (can_be_documented && is_after_documentation(before, item.start))
        });
        if others.get(index).is_some_and(|run| run.len() == stay.len()) {
            gone.extend(go);
        }
    }
    gone
}

/// Whether a kind of statement declares something.
fn is_declaration(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::LocalVariableStmt
            | SyntaxKind::ClassDecl
            | SyntaxKind::InterfaceDecl
            | SyntaxKind::EnumDecl
            | SyntaxKind::RecordDecl
            | SyntaxKind::AnnotationInterfaceDecl
    )
}

/// Whether a documentation comment is before the entry at `index`, with only comments between.
fn is_after_documentation(entries: &[Entry<'_>], index: usize) -> bool {
    let before = entries.get(..index).unwrap_or_default().iter().rev();
    let mut beside = before.take_while(|entry| is_beside(entry));
    beside.any(|entry| {
        matches!(
            entry.kind,
            SyntaxKind::DocComment | SyntaxKind::DocLineComment
        )
    })
}
