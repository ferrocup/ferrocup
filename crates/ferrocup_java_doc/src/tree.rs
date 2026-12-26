//! The tree: a stretch of a text, two arrays of pieces and one array of nodes.

use std::fmt;
use std::sync::Arc;

use ferrocup_text::{Offset, SourceText, TextRange};

use crate::cursor::{Descendants, DocNode, Pieces};
use crate::{ChildrenWithPieces, DocElement, DocProblem, NodeKind, PieceKind};

/// What a tree holds of a node. The numbers are indexes into the tree's arrays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) kind: NodeKind,
    /// The node around it. The root's is the root.
    pub(crate) parent: u32,
    pub(crate) first_piece: u32,
    /// One past its last piece.
    pub(crate) piece_end: u32,
    /// One past the last node inside it.
    pub(crate) subtree_end: u32,
}

/// The tree of one documentation comment, with the problems found in it.
///
/// Every byte of the comment is in exactly one piece, and every piece is in the root. Every place in
/// it is an offset into the text of the whole file. Its `Debug` form is the one that tests compare: a
/// line for each node and each piece, indented by its depth, and then a line for each problem.
#[derive(Clone)]
pub struct DocComment {
    pub(crate) text: Arc<SourceText>,
    pub(crate) range: TextRange,
    pub(crate) piece_starts: Vec<u32>,
    pub(crate) piece_kinds: Vec<PieceKind>,
    pub(crate) nodes: Vec<Node>,
    pub(crate) problems: Vec<DocProblem>,
}

// A comment can be shared between threads.
const _: () = {
    const fn shared<T: Send + Sync>() {}
    shared::<DocComment>();
};

impl DocComment {
    /// The text of the file that the comment is in.
    pub fn source(&self) -> &Arc<SourceText> {
        &self.text
    }

    /// Where the comment is in the file.
    pub fn range(&self) -> TextRange {
        self.range
    }

    /// The node that holds the whole comment.
    pub fn root(&self) -> DocNode<'_> {
        DocNode::new(self, 0)
    }

    /// Every node, in the order of the file, each before what it holds.
    pub fn nodes(&self) -> Descendants<'_> {
        self.root().descendants()
    }

    /// Every piece, in the order of the file.
    pub fn pieces(&self) -> Pieces<'_> {
        self.root().pieces()
    }

    /// What is wrong in the comment, in the order in which it was found.
    pub fn problems(&self) -> &[DocProblem] {
        &self.problems
    }

    /// Where the piece with a number starts, or the end of the comment when there is no such piece.
    pub(crate) fn piece_start(&self, piece: u32) -> Offset {
        self.piece_starts
            .get(piece as usize)
            .map_or(self.range.end(), |&start| Offset::new(start))
    }

    /// The range from the start of one piece to the start of another.
    pub(crate) fn range_between(&self, first: u32, end: u32) -> TextRange {
        let start = self.piece_start(first);
        TextRange::new(start, self.piece_start(end)).unwrap_or(TextRange::empty(start))
    }

    pub(crate) fn text_of(&self, range: TextRange) -> &str {
        self.text.as_str().get(range.to_usize()).unwrap_or_default()
    }

    /// What the tree holds of a node, by the number in one of its own handles.
    #[expect(
        clippy::indexing_slicing,
        reason = "a handle is only made for a node that its tree has"
    )]
    pub(crate) fn raw(&self, node: u32) -> &Node {
        &self.nodes[node as usize]
    }

    /// The kind of a piece, by the number in one of the tree's own handles.
    #[expect(
        clippy::indexing_slicing,
        reason = "a handle is only made for a piece that its tree has"
    )]
    pub(crate) fn piece_kind(&self, piece: u32) -> PieceKind {
        self.piece_kinds[piece as usize]
    }
}

impl fmt::Debug for DocComment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The nodes that are open, each with the part of it that is not written yet.
        let mut open: Vec<ChildrenWithPieces<'_>> = Vec::new();
        writeln!(f, "{:?}", self.root())?;
        open.push(self.root().children_with_pieces());
        while let Some(rest) = open.last_mut() {
            let next = rest.next();
            if next.is_some() {
                // A width given to a format has at most 16 bits, and a tree may be deeper.
                for _ in &open {
                    f.write_str("  ")?;
                }
            }
            match next {
                Some(DocElement::Node(node)) => {
                    writeln!(f, "{node:?}")?;
                    open.push(node.children_with_pieces());
                }
                Some(DocElement::Piece(piece)) => writeln!(f, "{piece:?}")?,
                None => {
                    open.pop();
                }
            }
        }
        for problem in &self.problems {
            writeln!(f, "{:?}@{}", problem.kind, problem.range)?;
        }
        Ok(())
    }
}
