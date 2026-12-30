//! What is allowed to be gone from the inside of a file: semicolons that declare and do nothing, the
//! empty parentheses of an annotation, and the parentheses around the one parameter of a lambda.
//!
//! `docs/design/format-style.md` says when, under "Further rewrites the tool makes".

use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::SyntaxKind;
use ferrocup_java_version::JavaVersion;

use crate::braces::inside;
use crate::entries::Entry;
use crate::items::{is_beside, is_escape, is_kind, items};

/// Takes out of `before`, the entries of a file, what `after`, those of the result, does not have and
/// the style lets go.
///
/// The nodes of the two are gone through side by side. Semicolons next to each other are all there, or
/// just those that have to stay. Anything else leaves `before` as it is there, and unlike `after`.
pub(crate) fn allow(
    version: JavaVersion,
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
        if settings.remove_lambda_parameter_parentheses {
            gone.extend(
                around_a_name(before, node, after, other)
                    .into_iter()
                    .flatten(),
            );
        }
        let (items, others) = (items(before, node), items(after, other));
        if settings.remove_redundant_semicolons {
            gone.extend(semicolons(version, before, node, &items, after, &others));
        }
        pairs.extend(inside(before, node, after, other));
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

/// The node and the two tokens that are the parentheses around the one name before the arrow of the
/// lambda at `node`, if the one at `other` has the name alone.
fn around_a_name(
    before: &[Entry<'_>],
    node: usize,
    after: &[Entry<'_>],
    other: usize,
) -> Option<[Range<usize>; 2]> {
    let is_lambda = |entries, index| is_kind(entries, index, SyntaxKind::LambdaExpr);
    if !is_lambda(before, node) || !is_lambda(after, other) {
        return None;
    }
    let parameters = items(before, node).into_iter().next()?;
    let bare = items(after, other).into_iter().next()?;
    // The node, the `(`, the parameter with its name, and the `)`. A comment would be one more.
    let is_name = parameters.len() == 5
        && is_kind(before, parameters.start, SyntaxKind::LambdaParameters)
        && is_kind(before, parameters.start + 2, SyntaxKind::InferredParameter)
        && !before.get(parameters.start)?.is_off;
    let is_bare = is_kind(after, bare.start, SyntaxKind::InferredParameter);
    let (start, end) = (parameters.start, parameters.end);
    (is_name && is_bare).then(|| [start..start + 2, end - 1..end])
}

/// The semicolons of the node at `node` that are gone from the one that it became. The items are what
/// is right in the two.
fn semicolons(
    version: JavaVersion,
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
    // The runs of semicolons, one before each other item. The imports can have changed places. While they are
    // as they were, a range can have been formatted, and the semicolons beside each import go on their own.
    let are_imports_same = imports(before, items).eq(imports(after, others));
    let runs = |entries: &[Entry<'_>], items: &[Range<usize>]| {
        let mut runs = vec![Vec::new()];
        for item in items {
            let is_import = is_kind(entries, item.start, SyntaxKind::ImportDecl);
            if is_import && !are_imports_same {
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
    // What comes after each run and is no import, which a documentation comment before it could come to be of.
    let is_import = |kind: &SyntaxKind| *kind == SyntaxKind::ImportDecl;
    let mut rest = kinds.as_slice();
    let mut gone = Vec::new();
    let others = runs(after, others);
    for (index, run) in runs(before, items).into_iter().enumerate() {
        if !are_imports_same {
            while let Some((_, after)) = rest.split_first().filter(|(kind, _)| is_import(kind)) {
                rest = after;
            }
        }
        let next = rest.iter().find(|kind| !is_import(kind));
        rest = rest.get(1..).unwrap_or_default();
        if run.is_empty() {
            continue;
        }
        let can_be_documented = next.is_some_and(|next| match kind {
            SyntaxKind::Block | SyntaxKind::SwitchGroup => is_declaration(*next),
            _ => !matches!(next, SyntaxKind::RBrace | SyntaxKind::Eof),
        });
        let (mut stay, mut go): (Vec<_>, Vec<_>) = run.into_iter().partition(|item| {
            Some(item) == first
                || before.get(item.start).is_none_or(|entry| entry.is_off)
                || [item.start - 1, item.end]
                    .iter()
                    .any(|&beside| is_escape(before, beside))
                || (can_be_documented && is_after_documentation(version, before, item.start))
        });
        if kind == SyntaxKind::CompilationUnit
            && can_be_documented
            && opens_the_file(before, items, &go)
        {
            // What the first token would be in the place of this one, and a comment that is new before it.
            let same = items.iter().zip(&go).take_while(|(item, go)| item == go);
            let end = items.get(same.count());
            let end = end.map_or(before.len(), |item| item.start);
            if is_after_documentation(version, before, end) {
                stay.push(go.remove(0));
            }
        }
        if others.get(index).is_some_and(|run| run.len() == stay.len()) {
            gone.extend(go);
        }
    }
    gone
}

/// Whether the first of the semicolons that can go is the first token of a file with neither a package nor
/// an import. From JDK 21, what is documented by the comment before that token is the first declaration.
fn opens_the_file(entries: &[Entry<'_>], items: &[Range<usize>], go: &[Range<usize>]) -> bool {
    let is_head = |item: &Range<usize>| {
        is_kind(entries, item.start, SyntaxKind::PackageDecl)
            || is_kind(entries, item.start, SyntaxKind::ImportDecl)
    };
    go.first().is_some_and(|first| items.first() == Some(first)) && !items.iter().any(is_head)
}

/// What each import among some items says, in order.
fn imports<'e>(
    entries: &'e [Entry<'_>],
    items: &'e [Range<usize>],
) -> impl Iterator<Item = Vec<&'e str>> {
    let imports = items
        .iter()
        .filter(|item| is_kind(entries, item.start, SyntaxKind::ImportDecl));
    imports.map(|item| {
        let entries = entries.get(item.clone()).unwrap_or_default().iter();
        entries.map(Entry::written_text).collect()
    })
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

/// Whether a documentation comment is before the entry at `index`, with only comments between. A `///` line
/// is one from Java 23 (JEP 467).
fn is_after_documentation(version: JavaVersion, entries: &[Entry<'_>], index: usize) -> bool {
    let before = entries.get(..index).unwrap_or_default().iter().rev();
    let mut beside = before.take_while(|entry| is_beside(entry));
    beside.any(|entry| {
        entry.kind == SyntaxKind::DocComment
            || entry.kind == SyntaxKind::DocLineComment && version >= JavaVersion::JAVA_23
    })
}
