//! The syntax tree of a Java file: every byte of its text, cut into tokens, with the nodes that
//! group them.
//!
//! A [`SyntaxTree`] is made by a [`TreeBuilder`] and by nothing else, and never changes. The builder
//! refuses a wrong tree, so a reader can rely on what a tree promises: the tokens cover the text,
//! the nodes are in pre-order and nest, and a node other than the root starts and ends on a token
//! that the grammar reads. A reader holds a [`SyntaxNode`] or a [`SyntaxToken`], which is the tree
//! and an index, or a typed view from [`ast`], which names a child by its role. Nothing here
//! recurses, however deep a tree is.
//!
//! A comment is a token of the node around it, and the tree does not say what it is about. A
//! [`CommentMap`] says what each one belongs to. [`doc_comments`] gives the documentation comments of
//! a tree, and [`doc_comment`] the one that documents a declaration.
//!
//! The kinds are generated from the grammar description, `java.grammar` in this crate. The design
//! documents are `docs/design/syntax-tree.md` and, for comments, `docs/design/comments.md`.

pub mod ast;
mod builder;
mod check;
mod check_comments;
mod comment_map;
mod cursor;
mod doc_comment;
mod generated {
    #[expect(
        clippy::too_many_lines,
        reason = "a generated function has a line for each kind"
    )]
    pub(crate) mod kinds;
    pub(crate) mod views;
}
mod kind;
mod printed;
mod token_set;
mod tree;

pub use builder::{BuildError, TreeBuilder};
pub use check::{BrokenTree, check};
pub use check_comments::{MisplacedComment, check_comments};
pub use comment_map::{Comment, CommentMap, Element, Placement};
pub use cursor::{
    Ancestors, Children, ChildrenWithTokens, Descendants, SyntaxElement, SyntaxNode, SyntaxToken,
    Tokens, Walk, WalkEvent,
};
pub use doc_comment::{DocCommentForm, DocCommentTokens, doc_comment, doc_comments};
pub use generated::kinds::{SyntaxKind, token_sets};
pub use token_set::TokenSet;
pub use tree::{NodeId, SyntaxTree, TokenId};

/// The size of the stack, in bytes, of every thread that runs code which recurses over nested Java:
/// the parser, and a reader of a tree that recurses.
///
/// The parser uses about a tenth of it on code at the limit on nesting, in a build with no
/// optimization on macOS and Linux. `docs/design/parser.md` has the rules that set the two together.
/// Windows is not measured yet.
pub const STACK_SIZE: usize = 64 * 1024 * 1024;
