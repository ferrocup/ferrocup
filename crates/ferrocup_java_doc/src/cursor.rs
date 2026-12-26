//! The handles that read a tree, and what walks it. None recurses.

use std::fmt;
use std::iter::FusedIterator;

use ferrocup_text::TextRange;

use crate::tree::Node;
use crate::{DocComment, NodeKind, PieceKind};

/// A node of a comment's tree. It borrows the tree, and costs nothing to copy.
#[derive(Clone, Copy)]
pub struct DocNode<'t> {
    tree: &'t DocComment,
    id: u32,
}

/// A piece of a comment. It borrows the tree, and costs nothing to copy.
#[derive(Clone, Copy)]
pub struct DocPiece<'t> {
    tree: &'t DocComment,
    id: u32,
}

/// A child of a node: a node, or a piece that the node holds itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocElement<'t> {
    /// A child node.
    Node(DocNode<'t>),
    /// A piece that no child node holds.
    Piece(DocPiece<'t>),
}

impl<'t> DocNode<'t> {
    pub(crate) fn new(tree: &'t DocComment, id: u32) -> Self {
        Self { tree, id }
    }

    fn raw(self) -> &'t Node {
        self.tree.raw(self.id)
    }

    /// Its kind.
    pub fn kind(self) -> NodeKind {
        self.raw().kind
    }

    /// From the start of its first piece to the end of its last. It is never empty.
    pub fn range(self) -> TextRange {
        self.tree
            .range_between(self.raw().first_piece, self.raw().piece_end)
    }

    /// Its text as it is written, with the margins of its lines.
    pub fn text(self) -> &'t str {
        self.tree.text_of(self.range())
    }

    /// The node around it, or `None` for the root.
    pub fn parent(self) -> Option<Self> {
        (self.id != 0).then(|| Self::new(self.tree, self.raw().parent))
    }

    /// Its child nodes, in the order of the file.
    pub fn children(self) -> Children<'t> {
        Children {
            tree: self.tree,
            next: self.id + 1,
            end: self.raw().subtree_end,
        }
    }

    /// Its child nodes and the pieces it holds itself, in the order of the file.
    pub fn children_with_pieces(self) -> ChildrenWithPieces<'t> {
        ChildrenWithPieces {
            children: self.children(),
            next: self.raw().first_piece,
            end: self.raw().piece_end,
        }
    }

    /// The node itself and every node inside it, each before what it holds.
    pub fn descendants(self) -> Descendants<'t> {
        Descendants {
            tree: self.tree,
            next: self.id,
            end: self.raw().subtree_end,
        }
    }

    /// Every piece in it, in the order of the file.
    pub fn pieces(self) -> Pieces<'t> {
        Pieces {
            tree: self.tree,
            next: self.raw().first_piece,
            end: self.raw().piece_end,
        }
    }
}

impl<'t> DocPiece<'t> {
    /// Its kind.
    pub fn kind(self) -> PieceKind {
        self.tree.piece_kind(self.id)
    }

    /// Where it is. It is never empty.
    pub fn range(self) -> TextRange {
        self.tree.range_between(self.id, self.id + 1)
    }

    /// Its text as it is written, Unicode escapes included.
    pub fn text(self) -> &'t str {
        self.tree.text_of(self.range())
    }
}

impl DocElement<'_> {
    /// Where it is.
    pub fn range(self) -> TextRange {
        match self {
            Self::Node(node) => node.range(),
            Self::Piece(piece) => piece.range(),
        }
    }
}

// Two handles are equal when they are for the same node or piece of the same tree, and not of two
// trees that look alike.
impl PartialEq for DocNode<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.tree, other.tree) && self.id == other.id
    }
}

impl Eq for DocNode<'_> {}

impl PartialEq for DocPiece<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.tree, other.tree) && self.id == other.id
    }
}

impl Eq for DocPiece<'_> {}

impl fmt::Debug for DocNode<'_> {
    /// Writes the node as a tree's printed form has it, without what is inside it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}@{}", self.kind(), self.range())
    }
}

impl fmt::Debug for DocPiece<'_> {
    /// Writes the piece as a tree's printed form has it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}@{} {:?}", self.kind(), self.range(), self.text())
    }
}

/// See [`DocNode::children`].
#[derive(Clone)]
pub struct Children<'t> {
    tree: &'t DocComment,
    next: u32,
    end: u32,
}

impl<'t> Iterator for Children<'t> {
    type Item = DocNode<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        let node = DocNode::new(self.tree, self.next);
        self.next = node.raw().subtree_end;
        Some(node)
    }
}

impl FusedIterator for Children<'_> {}

/// See [`DocNode::children_with_pieces`].
#[derive(Clone)]
pub struct ChildrenWithPieces<'t> {
    children: Children<'t>,
    next: u32,
    end: u32,
}

impl<'t> Iterator for ChildrenWithPieces<'t> {
    type Item = DocElement<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        let mut after = self.children.clone();
        if let Some(node) = after.next()
            && node.raw().first_piece == self.next
        {
            self.children = after;
            self.next = node.raw().piece_end;
            return Some(DocElement::Node(node));
        }
        let piece = DocPiece {
            tree: self.children.tree,
            id: self.next,
        };
        self.next += 1;
        Some(DocElement::Piece(piece))
    }
}

impl FusedIterator for ChildrenWithPieces<'_> {}

/// See [`DocNode::descendants`].
#[derive(Clone)]
pub struct Descendants<'t> {
    tree: &'t DocComment,
    next: u32,
    end: u32,
}

impl<'t> Iterator for Descendants<'t> {
    type Item = DocNode<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        let node = DocNode::new(self.tree, self.next);
        self.next += 1;
        Some(node)
    }
}

impl FusedIterator for Descendants<'_> {}

/// See [`DocNode::pieces`].
#[derive(Clone)]
pub struct Pieces<'t> {
    tree: &'t DocComment,
    next: u32,
    end: u32,
}

impl<'t> Iterator for Pieces<'t> {
    type Item = DocPiece<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        let piece = DocPiece {
            tree: self.tree,
            id: self.next,
        };
        self.next += 1;
        Some(piece)
    }
}

impl FusedIterator for Pieces<'_> {}
