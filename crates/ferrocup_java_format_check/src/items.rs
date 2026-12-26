//! What is right in a node of a list of entries.

use std::ops::Range;

use ferrocup_java_syntax::SyntaxKind;

use crate::entries::Entry;

/// What is right in a node, each with all that is in it: the nodes and the tokens, comments and
/// whitespace apart.
pub(crate) fn items(entries: &[Entry<'_>], node: usize) -> Vec<Range<usize>> {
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
pub(crate) fn is_escape(entries: &[Entry<'_>], index: usize) -> bool {
    is_kind(entries, index, SyntaxKind::Whitespace)
        || is_kind(entries, index, SyntaxKind::LineTerminator)
}

/// Whether an entry is a comment, or whitespace that is an escape.
pub(crate) fn is_beside(entry: &Entry<'_>) -> bool {
    entry.kind.is_comment() || is_escape(std::slice::from_ref(entry), 0)
}

pub(crate) fn is_kind(entries: &[Entry<'_>], index: usize, kind: SyntaxKind) -> bool {
    entries.get(index).is_some_and(|entry| entry.kind == kind)
}
