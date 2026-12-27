//! The check of a whole tree, for tests and fuzz targets. It reads a finished tree from the outside,
//! and shares nothing with the builder.

use std::fmt;

use ferrocup_java_lexer::units;
use ferrocup_text::TextRange;

use crate::{DocComment, DocElement, DocPiece, DocProblem, NodeKind};

/// A promise of a tree that one breaks. It is always a mistake in Ferrocup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrokenDocComment {
    /// The texts of the pieces, joined, are not the text of the comment.
    Text,
    /// This piece is empty, or cuts a character or a Unicode escape.
    Piece(TextRange),
    /// The first node is not a comment that holds every piece and every node, or another node is a
    /// comment.
    Root,
    /// The numbers that the tree keeps cannot be read: this node's ends are not after its start and
    /// inside the node around it, or, with no node, there is not one kind for each piece.
    Numbers(Option<usize>),
    /// The node with this kind at this range does not hold what is in it: a child is empty, reaches
    /// outside it, overlaps the one before it or names another parent, or there is a gap.
    Node(NodeKind, TextRange),
    /// This problem is not inside the comment, or its range is empty.
    Problem(DocProblem),
}

impl fmt::Display for BrokenDocComment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text => f.write_str("the pieces are not the text of the comment"),
            Self::Piece(range) => write!(f, "the piece at {range} is empty or cuts a character"),
            Self::Numbers(Some(node)) => write!(f, "node {node} has a wrong end"),
            Self::Numbers(None) => f.write_str("the pieces and their kinds are not as many"),
            Self::Root => f.write_str("the root is not one comment around everything"),
            Self::Node(kind, range) => {
                write!(f, "the {kind:?} at {range} does not hold what is in it")
            }
            Self::Problem(problem) => {
                write!(
                    f,
                    "the problem at {} is empty or not in the comment",
                    problem.range
                )
            }
        }
    }
}

impl std::error::Error for BrokenDocComment {}

/// Checks all that the tree of a comment promises. Its work grows with the length of the comment and
/// with the number of its nodes.
///
/// - The numbers that the tree keeps are in bounds, and the nodes are in pre-order.
/// - Joining the texts of the pieces gives the text of the comment.
/// - No piece is empty, cuts a character or cuts a Unicode escape.
/// - The root is the first node, is the only comment, and holds every piece.
/// - What a node holds is inside it, in order, with no gap and no overlap.
/// - Each problem is inside the comment, and its range is not empty.
///
/// # Errors
///
/// Gives the first promise that the tree breaks.
pub fn check(comment: &DocComment) -> Result<(), BrokenDocComment> {
    // The handles rely on this, so it is looked at before any is made.
    check_numbers(comment)?;

    let range = comment.range();
    let written = comment.source().as_str().get(range.to_usize());
    let joined: String = comment.pieces().map(DocPiece::text).collect();
    if written != Some(joined.as_str()) {
        return Err(BrokenDocComment::Text);
    }

    // Each piece ends where a character of the comment does.
    let mut read = units(comment.source(), range).ok_or(BrokenDocComment::Text)?;
    for piece in comment.pieces() {
        let end = piece.range().end();
        let reached = read
            .by_ref()
            .map(|unit| unit.range.end())
            .find(|&at| at >= end);
        if reached != Some(end) {
            return Err(BrokenDocComment::Piece(piece.range()));
        }
    }

    let is_comment = |kind| kind == NodeKind::Comment;
    if comment.root().range() != range
        || !is_comment(comment.root().kind())
        || comment.nodes().skip(1).any(|node| is_comment(node.kind()))
    {
        return Err(BrokenDocComment::Root);
    }
    let mut held = 1;
    for node in comment.nodes() {
        let broken = BrokenDocComment::Node(node.kind(), node.range());
        let mut at = node.range().start();
        for child in node.children_with_pieces() {
            if let DocElement::Node(child) = child {
                held += 1;
                if child.parent() != Some(node) {
                    return Err(broken);
                }
            }
            if child.range().start() != at || child.range().is_empty() {
                return Err(broken);
            }
            at = child.range().end();
        }
        if at != node.range().end() || node.range().is_empty() {
            return Err(broken);
        }
    }
    // A node that none of the others holds would be passed over.
    if held != comment.nodes.len() {
        return Err(BrokenDocComment::Root);
    }

    let is_wrong = |problem: &&DocProblem| {
        problem.range.start() < range.start()
            || problem.range.end() > range.end()
            || problem.range.is_empty()
    };
    match comment.problems().iter().find(is_wrong) {
        Some(&problem) => Err(BrokenDocComment::Problem(problem)),
        None => Ok(()),
    }
}

/// Checks the ends of each node against those of the nodes that are open around it.
fn check_numbers(comment: &DocComment) -> Result<(), BrokenDocComment> {
    if comment.piece_starts.len() != comment.piece_kinds.len() {
        return Err(BrokenDocComment::Numbers(None));
    }
    let pieces = comment.piece_kinds.len();
    let nodes = comment.nodes.len();
    // The number, the last piece and the last node of each node that is open.
    let mut open: Vec<(usize, usize, usize)> = Vec::new();
    for (id, node) in comment.nodes.iter().enumerate() {
        while open.last().is_some_and(|&(_, _, end)| end <= id) {
            open.pop();
        }
        let (parent, piece_limit, node_limit) = open.last().copied().unwrap_or((0, pieces, nodes));
        let first = node.first_piece as usize;
        let piece_end = node.piece_end as usize;
        let subtree_end = node.subtree_end as usize;
        if node.parent as usize != parent
            || first >= piece_end
            || piece_end > piece_limit
            || subtree_end <= id
            || subtree_end > node_limit
        {
            return Err(BrokenDocComment::Numbers(Some(id)));
        }
        open.push((id, piece_end, subtree_end));
    }
    if comment.nodes.is_empty() {
        return Err(BrokenDocComment::Root);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ferrocup_text::{Offset, SourceText};

    use super::*;
    use crate::{DocBuilder, DocProblemKind, PieceKind};

    fn range(start: u32, end: u32) -> TextRange {
        TextRange::new(Offset::new(start), Offset::new(end)).unwrap()
    }

    /// A right tree of `/** a */`, with a description around the `a`.
    fn right() -> DocComment {
        let text = Arc::new(SourceText::from_string("/** a */".to_owned()).unwrap());
        let mut builder = DocBuilder::new(text, range(0, 8));
        builder.start_node(NodeKind::Comment);
        builder.piece(PieceKind::Open, range(0, 3));
        builder.piece(PieceKind::Whitespace, range(3, 4));
        builder.start_node(NodeKind::Description);
        builder.piece(PieceKind::Text, range(4, 5));
        builder.finish_node();
        builder.piece(PieceKind::Whitespace, range(5, 6));
        builder.piece(PieceKind::Close, range(6, 8));
        builder.finish_node();
        builder.finish().unwrap()
    }

    /// What the check says when a right tree is changed by hand.
    fn broken(change: impl FnOnce(&mut DocComment)) -> BrokenDocComment {
        let mut comment = right();
        assert_eq!(check(&comment), Ok(()));
        change(&mut comment);
        check(&comment).unwrap_err()
    }

    #[test]
    fn each_promise_that_is_broken_is_found() {
        assert_eq!(
            broken(|comment| comment.piece_starts[0] = 1),
            BrokenDocComment::Text
        );
        assert_eq!(
            broken(|comment| comment.piece_starts[2] = 3),
            BrokenDocComment::Piece(range(3, 3))
        );
        for (node, end) in [(0, 0), (0, 3), (1, 1), (1, 3)] {
            assert_eq!(
                broken(|comment| comment.nodes[node].subtree_end = end),
                BrokenDocComment::Numbers(Some(node))
            );
        }
        for (node, end) in [(0, 6), (1, 2), (1, 9)] {
            assert_eq!(
                broken(|comment| comment.nodes[node].piece_end = end),
                BrokenDocComment::Numbers(Some(node))
            );
        }
        assert_eq!(
            broken(|comment| comment.piece_kinds.truncate(4)),
            BrokenDocComment::Numbers(None)
        );
        assert_eq!(
            broken(|comment| comment.nodes.clear()),
            BrokenDocComment::Root
        );
        let overlap = |comment: &mut DocComment| {
            let twin = comment.nodes[1];
            comment.nodes.push(crate::tree::Node {
                subtree_end: 3,
                ..twin
            });
            comment.nodes[0].subtree_end = 3;
        };
        assert_eq!(broken(overlap), BrokenDocComment::Root);
        assert_eq!(
            broken(|comment| comment.nodes[0].kind = NodeKind::Description),
            BrokenDocComment::Root
        );
        assert_eq!(
            broken(|comment| comment.nodes[1].kind = NodeKind::Comment),
            BrokenDocComment::Root
        );
        assert_eq!(
            broken(|comment| comment.nodes[0].subtree_end = 1),
            BrokenDocComment::Root
        );
        assert_eq!(
            broken(|comment| comment.nodes[1].parent = 1),
            BrokenDocComment::Numbers(Some(1))
        );
        for range in [range(8, 9), range(4, 4)] {
            let problem = DocProblem {
                kind: DocProblemKind::MissingTagName,
                range,
            };
            assert_eq!(
                broken(|comment| comment.problems.push(problem)),
                BrokenDocComment::Problem(problem)
            );
        }
    }

    #[test]
    fn a_piece_that_cuts_a_unicode_escape_is_found() {
        let written = "/**§0061*/".replace('§', "\\u");
        let text = Arc::new(SourceText::from_string(written).unwrap());
        let mut builder = DocBuilder::new(text, range(0, 11));
        builder.start_node(NodeKind::Comment);
        builder.piece(PieceKind::Open, range(0, 3));
        builder.piece(PieceKind::Text, range(3, 5));
        builder.piece(PieceKind::Text, range(5, 9));
        builder.piece(PieceKind::Close, range(9, 11));
        builder.finish_node();
        assert_eq!(
            check(&builder.finish().unwrap()),
            Err(BrokenDocComment::Piece(range(3, 5)))
        );
    }
}
