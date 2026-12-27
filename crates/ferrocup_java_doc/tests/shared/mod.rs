//! What the tests of both parsers share.

use std::thread;

use ferrocup_java_doc::{DocComment, NESTING_LIMIT, NodeKind, PieceKind, check};
use ferrocup_text::TextRange;
use proptest::prelude::*;

/// Checks what a parser promises of the comment at `range`, whatever is in it.
pub(crate) fn check_promises(comment: &DocComment, range: TextRange) -> Result<(), TestCaseError> {
    prop_assert_eq!(check(comment), Ok(()));
    let mut end = range.start();
    let mut written = String::new();
    let is_markdown = comment.source().as_str()[range.to_usize()].starts_with("//");
    for piece in comment.pieces() {
        prop_assert_eq!(piece.range().start(), end);
        prop_assert!(!piece.text().is_empty());
        end = piece.range().end();
        written.push_str(piece.text());
        // Text that is read as white space would be missed by nothing else.
        let is_star = |c| c == '*' && !is_markdown && piece.kind() == PieceKind::Margin;
        let is_space = |c: char| c.is_whitespace() || is_star(c);
        let is_frame = match piece.kind() {
            PieceKind::Margin | PieceKind::Whitespace | PieceKind::LineBreak => {
                piece.text().contains("\\u") || piece.text().chars().all(is_space)
            }
            PieceKind::LineMarker => piece.text() == "///",
            _ => true,
        };
        prop_assert!(is_frame, "{:?} is {:?}", piece.text(), piece.kind());
    }
    prop_assert_eq!(end, range.end());
    prop_assert_eq!(
        written,
        &comment.source().as_str()[range.to_usize()],
        "the pieces are the comment"
    );

    prop_assert!(
        comment
            .problems()
            .is_sorted_by_key(|problem| problem.range.start())
    );
    for problem in comment.problems() {
        prop_assert!(!problem.range.is_empty(), "{problem:?}");
        prop_assert!(range.start() <= problem.range.start() && problem.range.end() <= range.end());
    }
    let mut tags = comment
        .nodes()
        .filter(|node| node.kind() == NodeKind::InlineTag);
    let levels = |tag: ferrocup_java_doc::DocNode<'_>| {
        let around = std::iter::successors(tag.parent(), |node| node.parent());
        around
            .filter(|node| node.kind() == NodeKind::InlineTag)
            .count()
    };
    prop_assert!(tags.all(|tag| levels(tag) < NESTING_LIMIT));
    Ok(())
}

/// Runs on a thread with an eighth of the stack that a thread of Rust has when nothing else is asked.
pub(crate) fn on_a_small_stack(test: fn()) {
    let thread = thread::Builder::new().stack_size(256 * 1024);
    thread.spawn(test).unwrap().join().unwrap();
}
