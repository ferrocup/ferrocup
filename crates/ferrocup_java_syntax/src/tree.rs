//! The tree: a text, two arrays of tokens and one array of nodes.

use std::sync::Arc;

use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

use crate::cursor::{Descendants, SyntaxNode, SyntaxToken, Tokens};
use crate::{SyntaxKind, builder, printed};

/// The number of a node in its tree. The numbers of a tree are dense, start at 0 with the root, and
/// follow the order of the file, so a table with an entry for each node can be a `Vec`. A number
/// means nothing in another tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub(crate) u32);

/// The number of a token in its tree, which is also its place in what the lexer gave. A number means
/// nothing in another tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TokenId(pub(crate) u32);

impl NodeId {
    /// The number of the root.
    pub const ROOT: Self = Self(0);

    /// The number as an index into a table with an entry for each node.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl TokenId {
    /// The number of the token at an index of what the lexer gave. A tree may have no such token.
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    /// The number itself.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The number as an index into a table with an entry for each token.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// What a tree holds of a node.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Node {
    pub(crate) kind: SyntaxKind,
    pub(crate) flags: u16,
    /// The node around it. The root's is the root.
    pub(crate) parent: NodeId,
    pub(crate) first_token: TokenId,
    /// One past its last token.
    pub(crate) token_end: TokenId,
    /// One past the last node inside it.
    pub(crate) subtree_end: NodeId,
}

impl Node {
    /// The flag of a node that holds an error, itself or in a node inside it.
    pub(crate) const HOLDS_ERROR: u16 = 1;

    pub(crate) fn holds_error(&self) -> bool {
        self.flags & Self::HOLDS_ERROR != 0
    }
}

/// The syntax tree of one file.
///
/// Every byte of the text is in exactly one token, and every token is in the root. [`check`] lists
/// all that holds of a tree. Its `Debug` form is the one that tests compare: a line for each node
/// and each token, indented by its depth.
///
/// [`check`]: crate::check
#[derive(Clone)]
pub struct SyntaxTree {
    text: Arc<SourceText>,
    version: JavaVersion,
    token_starts: Vec<u32>,
    token_kinds: Vec<SyntaxKind>,
    nodes: Vec<Node>,
}

// A node is as small as its fields, and a tree can be shared between threads.
const _: () = {
    const fn shared<T: Send + Sync>() {}
    shared::<SyntaxTree>();
    assert!(size_of::<Node>() == 20);
};

impl SyntaxTree {
    /// The tree of what the builder checked.
    pub(crate) fn new(checked: builder::Checked) -> Self {
        let builder::Checked {
            text,
            version,
            token_starts,
            mut token_kinds,
            mut nodes,
        } = checked;
        token_kinds.shrink_to_fit();
        nodes.shrink_to_fit();
        Self {
            text,
            version,
            token_starts,
            token_kinds,
            nodes,
        }
    }

    /// The text it was parsed from.
    pub fn text(&self) -> &Arc<SourceText> {
        &self.text
    }

    /// The Java version it was read as.
    pub fn version(&self) -> JavaVersion {
        self.version
    }

    /// Whether the tree shows an error: a token the lexer could not read, a token the parser could
    /// not place, or something missing. A file can have an error that its tree does not show, so
    /// only the parser's list of errors says that a file has none.
    pub fn has_errors(&self) -> bool {
        self.root().holds_error()
    }

    /// The node that holds the whole file.
    pub fn root(&self) -> SyntaxNode<'_> {
        SyntaxNode::new(self, NodeId::ROOT)
    }

    /// The node with a number, or `None` when the tree has no such node.
    pub fn node(&self, id: NodeId) -> Option<SyntaxNode<'_>> {
        (id.index() < self.nodes.len()).then(|| SyntaxNode::new(self, id))
    }

    /// The token with a number, or `None` when the tree has no such token.
    pub fn token(&self, id: TokenId) -> Option<SyntaxToken<'_>> {
        (id.index() < self.token_starts.len()).then(|| SyntaxToken::new(self, id))
    }

    /// Every node, in the order of the file, each before what it holds.
    pub fn nodes(&self) -> Descendants<'_> {
        self.root().descendants()
    }

    /// Every token, in the order of the file, the skipped ones and the end of the file included.
    pub fn tokens(&self) -> Tokens<'_> {
        self.root().tokens()
    }

    /// The token that holds the byte at an offset. At the length of the text it is the end of the
    /// file, and after that `None`.
    pub fn token_at(&self, offset: Offset) -> Option<SyntaxToken<'_>> {
        if offset > self.text_end() {
            return None;
        }
        let after = self
            .token_starts
            .partition_point(|&start| start <= offset.get());
        let id = u32::try_from(after.checked_sub(1)?).ok()?;
        self.token(TokenId(id))
    }

    /// The innermost node whose range holds all of a range, or `None` when the range goes past the
    /// end of the text. An empty range is held by what holds the token that starts or goes on there.
    pub fn covering_node(&self, range: TextRange) -> Option<SyntaxNode<'_>> {
        if range.end() > self.text_end() {
            return None;
        }
        self.token_at(range.start())?
            .parent()
            .ancestors()
            .find(|node| node.range().end() >= range.end())
    }

    /// The offset of the end of the text.
    pub(crate) fn text_end(&self) -> Offset {
        // A text is never longer than an offset can say.
        Offset::from_usize(self.text.as_str().len()).unwrap_or_default()
    }

    /// Where the token with a number starts, or the end of the text when there is no such token.
    pub(crate) fn token_start(&self, id: TokenId) -> Offset {
        self.token_starts
            .get(id.index())
            .map_or_else(|| self.text_end(), |&start| Offset::new(start))
    }

    /// The range from the start of one token to the start of another.
    pub(crate) fn range_between(&self, first: TokenId, end: TokenId) -> TextRange {
        let start = self.token_start(first);
        TextRange::new(start, self.token_start(end)).unwrap_or(TextRange::empty(start))
    }

    pub(crate) fn text_of(&self, range: TextRange) -> &str {
        self.text.as_str().get(range.to_usize()).unwrap_or_default()
    }

    /// What the tree holds of a node, by the number in one of its own handles.
    #[expect(
        clippy::indexing_slicing,
        reason = "a handle is only made for a node that its tree has"
    )]
    pub(crate) fn raw(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    /// The number of its tokens, the skipped ones and the end of the file included.
    pub fn token_count(&self) -> u32 {
        // The builder makes no tree with more tokens than a number can say.
        u32::try_from(self.token_starts.len()).unwrap_or(u32::MAX)
    }

    pub(crate) fn raw_nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The kind of a token, by the number in one of the tree's own handles.
    #[expect(
        clippy::indexing_slicing,
        reason = "a handle is only made for a token that its tree has"
    )]
    pub(crate) fn token_kind(&self, id: TokenId) -> SyntaxKind {
        self.token_kinds[id.index()]
    }

    /// The innermost node that holds a token.
    ///
    /// The nodes that hold a token are one another's ancestors. The last node that starts at or
    /// before the token is in the innermost one, or is it.
    pub(crate) fn holder(&self, token: TokenId) -> NodeId {
        let after = self.nodes.partition_point(|node| node.first_token <= token);
        let last = u32::try_from(after.saturating_sub(1)).unwrap_or_default();
        let mut id = NodeId(last);
        while id != NodeId::ROOT && self.raw(id).token_end <= token {
            id = self.raw(id).parent;
        }
        id
    }
}

impl std::fmt::Debug for SyntaxTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        printed::print(self, f)
    }
}
