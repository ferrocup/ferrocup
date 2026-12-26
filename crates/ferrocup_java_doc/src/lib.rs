//! The tree of a documentation comment: every byte of the comment, cut into pieces, with the nodes
//! that group them.
//!
//! A [`DocComment`] is made by a [`DocBuilder`] and by nothing else, and never changes. The builder
//! refuses a wrong tree, so a reader can rely on what a tree promises: the pieces cover the comment,
//! and the nodes are in pre-order, nest and are not empty. A reader holds a [`DocNode`] or a
//! [`DocPiece`], which is the tree and an index. Nothing here recurses, however deep a tree is.
//!
//! The design document is `docs/design/doc-comments.md`.

mod builder;
mod check;
mod cursor;
mod kinds;
mod problems;
mod tree;

pub use builder::{BuildError, DocBuilder};
pub use check::{BrokenDocComment, check};
pub use cursor::{
    Children, ChildrenWithPieces, Descendants, DocElement, DocNode, DocPiece, Pieces,
};
pub use kinds::{NodeKind, PieceKind};
pub use problems::{DocProblem, DocProblemKind};
pub use tree::DocComment;
