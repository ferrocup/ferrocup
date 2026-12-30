//! What is allowed to be new in a file: braces around the statement that an `if`, an `else` or a loop
//! is for.
//!
//! `docs/design/format-style.md` says when, under "Rewrites the guide asks for".

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{SyntaxKind, SyntaxTree};

use crate::entries::Entry;
use crate::items::{is_beside, is_kind, items};
use crate::markdown::DocLine;

/// A statement of the file that is in braces in the result.
#[derive(Debug)]
struct Body {
    /// Where the `{` goes: before the statement and the comments before it.
    start: usize,
    /// How many of the comments and the escapes after the statement go before the `}`.
    after: usize,
    /// Whether the statement is a `;`, which is gone.
    is_empty: bool,
}

/// Puts into `before`, the entries of a file, the braces that `after`, those of the result, has and the
/// style lets it have.
pub(crate) fn allow(
    tree: &SyntaxTree,
    before: &mut Vec<Entry<'_>>,
    after: &[Entry<'_>],
    settings: &FormatterSettings,
) {
    if !settings.add_braces {
        return;
    }
    let mut found = Vec::new();
    let mut pairs = vec![(0, 0)];
    while let Some((node, other)) = pairs.pop() {
        if let Some((statement, block)) = body(before, node).zip(body(after, other))
            && !(is_kind(before, node, SyntaxKind::DoStmt)
                && can_introduce_a_variable(before, statement))
            && let Some(body) = braced(before, statement, after, block)
        {
            found.push((statement, body));
        }
        pairs.extend(inside(before, node, after, other));
    }
    // One in another is after it, and has the first of the comments that are after both.
    found.sort_unstable_by_key(|(statement, _)| std::cmp::Reverse(*statement));
    let mut bodies = HashMap::new();
    let mut ends = HashMap::new();
    for (statement, body) in found {
        let end = before.get(statement).map_or(0, |entry| entry.beneath) + statement + 1;
        let taken = ends.entry(end).or_insert(end);
        if are_beside(tree, before, *taken..*taken + body.after) {
            *taken += body.after;
            bodies.insert(statement, body);
        }
    }
    if !bodies.is_empty() {
        put(before, &bodies);
    }
}

/// Whether a pattern variable of a statement can be in scope after it: when a pattern is in the condition
/// of an `if` or a loop. javac lets one out of the body of a `do`, where braces would keep it in.
fn can_introduce_a_variable(entries: &[Entry<'_>], statement: usize) -> bool {
    let is_pattern = |entry: &Entry<'_>| {
        matches!(
            entry.kind,
            SyntaxKind::TypePattern | SyntaxKind::RecordPattern
        )
    };
    // What is in a node, but for the statement that it is for.
    let has_pattern = |node| {
        let body = body(entries, node);
        let mut items = items(entries, node).into_iter();
        items.any(|item| {
            Some(item.start) != body
                && entries
                    .get(item)
                    .is_some_and(|part| part.iter().any(is_pattern))
        })
    };
    let mut statement = Some(statement);
    while let Some(node) = statement {
        let kind = entries.get(node).map(|entry| entry.kind);
        statement = match kind {
            Some(SyntaxKind::IfStmt) => {
                return items(entries, node).into_iter().any(|item| {
                    is_kind(entries, item.start, SyntaxKind::IfClause) && has_pattern(item.start)
                });
            }
            Some(SyntaxKind::WhileStmt | SyntaxKind::ForStmt) => return has_pattern(node),
            Some(SyntaxKind::LabeledStmt) => items(entries, node).last().map(|item| item.start),
            Some(SyntaxKind::DoStmt) if has_pattern(node) => return true,
            Some(SyntaxKind::DoStmt) => body(entries, node),
            _ => None,
        };
    }
    false
}

/// The nodes right in the node at `node`, each with the one of the result that it became. For a
/// statement that is in braces there, it is the one in them.
pub(crate) fn inside(
    before: &[Entry<'_>],
    node: usize,
    after: &[Entry<'_>],
    other: usize,
) -> Vec<(usize, usize)> {
    let nodes = |entries: &[Entry<'_>], node| -> Vec<usize> {
        let nodes = items(entries, node).into_iter();
        nodes
            .filter(|item| {
                // The imports have rules of their own, and a semicolon can be gone.
                item.len() > 1
                    && !is_kind(entries, item.start, SyntaxKind::EmptyStmt)
                    && !is_kind(entries, item.start, SyntaxKind::ImportDecl)
            })
            .map(|item| item.start)
            .collect()
    };
    let (mut nodes, mut others) = (nodes(before, node), nodes(after, other));
    // The last one can be a `;` that became a block with nothing in it.
    let is_empty = |entries: &[Entry<'_>], node| {
        body(entries, node).is_some_and(|body| is_kind(entries, body, SyntaxKind::EmptyStmt))
    };
    if is_empty(before, node) != is_empty(after, other) {
        let (longer, body) = if is_empty(before, node) {
            (&mut others, body(after, other))
        } else {
            (&mut nodes, body(before, node))
        };
        longer.retain(|node| Some(*node) != body);
    }
    let pairs = nodes.into_iter().zip(others);
    pairs
        .map(|(node, other)| {
            let is_new = is_kind(after, other, SyntaxKind::Block)
                && !is_kind(before, node, SyntaxKind::Block);
            let statement = is_new.then(|| statement_in(after, other)).flatten();
            (node, statement.unwrap_or(other))
        })
        .collect()
}

/// The statement that the node at `node` is for, if it is an `if`, an `else` or a loop.
fn body(entries: &[Entry<'_>], node: usize) -> Option<usize> {
    let items = items(entries, node);
    let item = match entries.get(node)?.kind {
        SyntaxKind::DoStmt => items.get(1),
        SyntaxKind::IfStmt => items
            .last()
            .filter(|last| !is_kind(entries, last.start, SyntaxKind::IfClause)),
        SyntaxKind::IfClause
        | SyntaxKind::WhileStmt
        | SyntaxKind::ForStmt
        | SyntaxKind::ForEachStmt => items.last(),
        _ => None,
    };
    item.map(|item| item.start)
}

/// The only statement in the block at `block`.
fn statement_in(entries: &[Entry<'_>], block: usize) -> Option<usize> {
    match items(entries, block).as_slice() {
        [_, statement, _] => Some(statement.start),
        _ => None,
    }
}

/// How the statement at `statement` came to be in the block of the result at `block`, or `None` when it
/// was in one, is in none, or is one that the style leaves as it is.
fn braced(
    before: &[Entry<'_>],
    statement: usize,
    after: &[Entry<'_>],
    block: usize,
) -> Option<Body> {
    let is_block = |entries, index| is_kind(entries, index, SyntaxKind::Block);
    if is_block(before, statement) || !is_block(after, block) {
        return None;
    }
    let is_empty = is_kind(before, statement, SyntaxKind::EmptyStmt);
    let held_there = after.get(block)?.beneath.checked_sub(2)?;
    let inside = statement_in(after, block);
    let held = match inside {
        Some(inside) if !is_empty => after.get(inside)?.beneath + 1,
        None if is_empty && items(after, block).len() == 2 => 0,
        _ => return None,
    };
    // All comments between the header and the statement.
    let comments = before.get(..statement)?.iter().rev();
    let comments = comments.take_while(|entry| is_beside(entry)).enumerate();
    let first = comments.filter(|(_, entry)| entry.kind.is_comment()).last();
    let start = statement - first.map_or(0, |(count, _)| count + 1);
    let end = statement + before.get(statement)?.beneath + 1;
    let after = held_there.checked_sub(held + (statement - start))?;
    // Nothing that a region touches.
    if before
        .get(start..end + after)?
        .iter()
        .any(|entry| entry.is_off)
    {
        return None;
    }
    Some(Body {
        start,
        after,
        is_empty,
    })
}

/// Whether each entry of a range is a comment on the line of what is before the range, or an escape there,
/// and none can be of a declaration after it or is one that a region touches.
fn are_beside(tree: &SyntaxTree, entries: &[Entry<'_>], range: Range<usize>) -> bool {
    let text = tree.text().as_str();
    let pairs = entries.get(range.start - 1..range.end).unwrap_or_default();
    pairs.len() == range.len() + 1
        && pairs.windows(2).all(|pair| {
            let [previous, entry] = pair else {
                return false;
            };
            let between = previous.range.end().to_usize()..entry.range.start().to_usize();
            is_beside(entry)
                && !entry.is_off
                && text
                    .get(between)
                    .is_some_and(|between| !between.contains(['\r', '\n']))
                && !matches!(
                    previous.kind,
                    SyntaxKind::LineComment
                        | SyntaxKind::DocLineComment
                        | SyntaxKind::LineTerminator
                )
                && entry.kind != SyntaxKind::DocComment
                && !entry.documents()
        })
}

/// Puts braces around statements, which `bodies` has by their indexes.
fn put(entries: &mut Vec<Entry<'_>>, bodies: &HashMap<usize, Body>) {
    let starts: HashMap<usize, usize> = bodies
        .iter()
        .map(|(statement, body)| (body.start, *statement))
        .collect();
    let old = std::mem::take(entries);
    // The blocks that are open, by the statements in them, each with the index of its new entry.
    let mut blocks = HashMap::new();
    // The nodes that are open: the index of the new entry, the index of the old one, and its end.
    let mut open: Vec<(usize, usize, usize)> = Vec::new();
    let mut index = 0;
    loop {
        // A node ends before the comments after it, but one that holds a new `}` ends after that.
        while let Some((new, node, _)) = open.pop_if(|(_, _, end)| *end <= index) {
            close(entries, new);
            if let Some(body) = bodies.get(&node) {
                end_block(entries, &old, &mut index, body, blocks.remove(&node));
            }
        }
        let Some(entry) = old.get(index) else {
            break;
        };
        if let Some(statement) = starts.get(&index) {
            blocks.insert(*statement, entries.len());
            entries.push(made(SyntaxKind::Block, "", entry));
            entries.push(made(SyntaxKind::LBrace, "{", entry));
        }
        let end = index + 1 + entry.beneath;
        if let Some(body) = bodies.get(&index).filter(|body| body.is_empty) {
            let block = blocks.remove(&index);
            index = end;
            end_block(entries, &old, &mut index, body, block);
            continue;
        }
        if entry.beneath > 0 {
            open.push((entries.len(), index, end));
        }
        entries.push(entry.clone());
        index += 1;
    }
}

/// Ends a block, whose new entry is at `block`, after the comments from the old entry at `index` on
/// that go into it.
fn end_block<'t>(
    entries: &mut Vec<Entry<'t>>,
    old: &[Entry<'t>],
    index: &mut usize,
    body: &Body,
    block: Option<usize>,
) {
    let comments = old.get(*index..*index + body.after).unwrap_or_default();
    entries.extend(comments.iter().cloned());
    *index += comments.len();
    if let Some(last) = entries.last() {
        entries.push(made(SyntaxKind::RBrace, "}", last));
    }
    if let Some(block) = block {
        close(entries, block);
    }
}

/// Ends the node whose entry is at `node`.
fn close(entries: &mut [Entry<'_>], node: usize) {
    let beneath = entries.len() - node - 1;
    if let Some(entry) = entries.get_mut(node) {
        entry.beneath = beneath;
    }
}

/// An entry that is not in the file, at the place of another.
fn made<'t>(kind: SyntaxKind, text: &'static str, place: &Entry<'t>) -> Entry<'t> {
    Entry {
        kind,
        text: Cow::Borrowed(text),
        content: None,
        written: None,
        rewritten: None,
        line: DocLine::Other,
        lacks_space: false,
        beneath: 0,
        range: place.range,
        is_off: false,
    }
}
