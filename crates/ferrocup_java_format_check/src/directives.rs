//! What is allowed of the directives of a module: that they are in the guide's order.
//!
//! `docs/design/format-style.md` says when, under "The order of a module's directives".

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{SyntaxKind, SyntaxTree};
use ferrocup_text::TextRange;

use crate::entries::Entry;
use crate::imports::{is_comment, is_doc_block, is_space, line_breaks, top_level};
use crate::regions::touches_region;

/// A directive of the file, with the comments that go with it.
struct Group<'e, 't> {
    place: usize,
    /// The first is the directive or a comment before it, and the last is it or a comment after it.
    items: Vec<&'e [Entry<'t>]>,
}

/// Puts the directives of `before`, the entries of a file, in the guide's order, when `after`, those
/// of the result, has them in it.
///
/// Where the style allows no such change, `before` stays as it is, and is not like `after`.
pub(crate) fn allow<'t>(
    tree: &SyntaxTree,
    before: &mut Vec<Entry<'t>>,
    after: &[Entry<'t>],
    settings: &FormatterSettings,
) {
    if settings.sort_module_directives
        && is_in_order(after)
        && !is_in_order(before)
        && let Some((start, entries)) = in_order(tree, before, settings)
    {
        let end = start + entries.len();
        before.splice(start..end, entries);
    }
}

/// The body of the module of a file, with the index of its first entry.
fn body<'e, 't>(entries: &'e [Entry<'t>]) -> Option<(usize, &'e [Entry<'t>])> {
    let start = entries
        .iter()
        .position(|entry| entry.kind == SyntaxKind::ModuleBody)?;
    let body = entries.get(start..)?;
    Some((start, body.get(..=body.first()?.beneath)?))
}

/// The place of a directive in the guide's order, or `None` for anything else.
fn place(item: &[Entry<'_>]) -> Option<usize> {
    let kinds = [
        SyntaxKind::RequiresDirective,
        SyntaxKind::ExportsDirective,
        SyntaxKind::OpensDirective,
        SyntaxKind::UsesDirective,
        SyntaxKind::ProvidesDirective,
    ];
    let kind = item.first()?.kind;
    kinds.iter().position(|&directive| directive == kind)
}

fn is_in_order(entries: &[Entry<'_>]) -> bool {
    body(entries).is_none_or(|(_, body)| {
        let places = top_level(body).into_iter().filter_map(place);
        places.is_sorted()
    })
}

/// The entries between the braces of a module, with its directives in the guide's order, and the index
/// of the first. It is `None` when they have to stay as they are.
fn in_order<'t>(
    tree: &SyntaxTree,
    entries: &[Entry<'t>],
    settings: &FormatterSettings,
) -> Option<(usize, Vec<Entry<'t>>)> {
    let (start, body) = body(entries)?;
    let items = top_level(body);
    let (open, items) = items.split_first()?;
    let (_, items) = items.split_last()?;
    if body
        .iter()
        .any(|entry| is_space(std::slice::from_ref(entry)))
    {
        return None;
    }
    let mut groups: Vec<Group<'_, 't>> = Vec::new();
    // The comments that go with nothing yet.
    let mut comments = Vec::new();
    let mut head = Vec::new();
    let mut previous = *open;
    let mut is_on_line = true;
    for &item in items {
        let lines = line_breaks(tree, previous, item);
        previous = item;
        if let Some(place) = place(item) {
            if groups.is_empty() {
                let count = goes_with_first(tree, &comments, item);
                head.extend(comments.drain(..comments.len() - count));
            }
            comments.push(item);
            let items = std::mem::take(&mut comments);
            groups.push(Group { place, items });
            is_on_line = true;
            continue;
        }
        if !is_comment(item) {
            return None;
        }
        is_on_line &= lines == 0 && !is_documentation(item);
        match groups.last_mut() {
            Some(group) if is_on_line => group.items.push(item),
            None if is_on_line => head.push(item),
            _ => comments.push(item),
        }
    }
    let first = groups.first()?.items.first()?.first()?;
    let last = groups.last()?.items.last()?.first()?;
    let range = TextRange::new(first.range.start(), last.range.end())?;
    if touches_region(tree, range, settings) {
        return None;
    }
    groups.sort_by_key(|group| group.place);
    let ordered = groups.into_iter().flat_map(|group| group.items);
    let items = head.into_iter().chain(ordered).chain(comments);
    let first = start + 1 + open.len();
    Some((first, items.flatten().cloned().collect()))
}

/// How many of the comments before the first directive go with it: all from the last on that is no
/// documentation and has an empty line after it.
fn goes_with_first(tree: &SyntaxTree, comments: &[&[Entry<'_>]], directive: &[Entry<'_>]) -> usize {
    let mut next = directive;
    let mut count = 0;
    for comment in comments.iter().rev() {
        if !is_documentation(comment) && line_breaks(tree, comment, next) > 1 {
            break;
        }
        next = comment;
        count += 1;
    }
    count
}

/// Whether a comment is documentation: `/** */`, but not `/*** */`, or `///`.
fn is_documentation(comment: &[Entry<'_>]) -> bool {
    let is_line = comment
        .first()
        .is_some_and(|entry| entry.kind == SyntaxKind::DocLineComment);
    is_line || is_doc_block(comment)
}
