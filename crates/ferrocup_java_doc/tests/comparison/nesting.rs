//! How deep a comment nests, counted as the limit on nesting counts it.

use ferrocup_java_doc::{DocComment, DocNode, NodeKind, PieceKind};

/// The most levels in a comment of what each has a limit of its own: inline tags in one another, type
/// arguments in one another, and in one description what holds Markdown.
pub(crate) fn levels(comment: &DocComment) -> usize {
    let mut deepest = 0;
    let mut open = vec![(comment.root(), 0, 0)];
    while let Some((node, mut tags, mut markdown)) = open.pop() {
        match node.kind() {
            NodeKind::InlineTag => tags += 1,
            NodeKind::Description => markdown = 0,
            NodeKind::BlockQuote
            | NodeKind::ListItem
            | NodeKind::Emphasis
            | NodeKind::Strong
            | NodeKind::Link
            | NodeKind::Image => markdown += 1,
            NodeKind::Reference => deepest = deepest.max(type_arguments(node)),
            _ => {}
        }
        deepest = deepest.max(tags).max(markdown);
        open.extend(node.children().map(|child| (child, tags, markdown)));
    }
    deepest
}

fn type_arguments(reference: DocNode<'_>) -> usize {
    let mut deepest = 0;
    let mut depth: usize = 0;
    for piece in reference.pieces() {
        match (piece.kind(), piece.text()) {
            (PieceKind::Mark, "<") => depth += 1,
            (PieceKind::Mark, ">") => depth = depth.saturating_sub(1),
            _ => {}
        }
        deepest = deepest.max(depth);
    }
    deepest
}
