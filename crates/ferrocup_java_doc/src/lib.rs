//! The parser of traditional documentation comments, and the tree of a comment: every byte of it, cut
//! into pieces, with the nodes that group them.
//!
//! [`parse_traditional`] reads a `/** */` comment as the JDK of a Java version does. Any comment gives a
//! tree, and what is wrong in it is a list of [`DocProblem`]s beside the tree.
//!
//! A [`DocComment`] is made by a [`DocBuilder`] and by nothing else, and never changes. The builder
//! refuses a wrong tree, so a reader can rely on what a tree promises: the pieces cover the comment,
//! and the nodes are in pre-order, nest and are not empty. A reader holds a [`DocNode`] or a
//! [`DocPiece`], which is the tree and an index. Nothing here recurses, however deep a tree
//! is, but for the parser, which stops at [`NESTING_LIMIT`].
//!
//! The design document is `docs/design/doc-comments.md`.

mod builder;
mod check;
mod content;
mod cursor;
mod kinds;
mod problems;
mod readings;
mod reference;
mod traditional;
mod tree;

pub use builder::{BuildError, DocBuilder};
pub use check::{BrokenDocComment, check};
pub use cursor::{
    Children, ChildrenWithPieces, Descendants, DocElement, DocNode, DocPiece, Pieces,
};
pub use kinds::{NodeKind, PieceKind};
pub use problems::{DocProblem, DocProblemKind};
pub use traditional::{DocError, NESTING_LIMIT, parse_traditional};
pub use tree::DocComment;
