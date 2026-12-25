//! The handles that read a tree, and what walks it. Each is a loop over the tree's arrays, a search
//! in them or a walk up. None recurses.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::iter::FusedIterator;

use ferrocup_java_lexer::TokenKind;
use ferrocup_text::TextRange;

use crate::tree::Node;
use crate::{NodeId, SyntaxKind, SyntaxTree, TokenId};

/// A node of a tree. It borrows the tree, and costs nothing to copy.
#[derive(Clone, Copy)]
pub struct SyntaxNode<'t> {
    tree: &'t SyntaxTree,
    id: NodeId,
}

/// A token of a tree. It borrows the tree, and costs nothing to copy.
#[derive(Clone, Copy)]
pub struct SyntaxToken<'t> {
    tree: &'t SyntaxTree,
    id: TokenId,
}

/// A child of a node: a node, or a token that the node holds itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SyntaxElement<'t> {
    /// A child node.
    Node(SyntaxNode<'t>),
    /// A token that no child node holds.
    Token(SyntaxToken<'t>),
}

/// A step of a [`Walk`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkEvent<'t> {
    /// The walk goes into this node. What is inside it comes next.
    Enter(SyntaxNode<'t>),
    /// The walk leaves this node. Everything inside it came before.
    Leave(SyntaxNode<'t>),
}

impl<'t> SyntaxNode<'t> {
    pub(crate) fn new(tree: &'t SyntaxTree, id: NodeId) -> Self {
        Self { tree, id }
    }

    fn raw(self) -> &'t Node {
        self.tree.raw(self.id)
    }

    /// The tree it is in.
    pub fn tree(self) -> &'t SyntaxTree {
        self.tree
    }

    /// Its number in its tree.
    pub fn id(self) -> NodeId {
        self.id
    }

    /// Its kind.
    pub fn kind(self) -> SyntaxKind {
        self.raw().kind
    }

    /// Whether it holds an error that the tree shows, itself or in a node inside it.
    pub fn holds_error(self) -> bool {
        self.raw().holds_error()
    }

    /// From the start of its first token to the end of its last. It is never empty, but for the root
    /// of an empty text.
    pub fn range(self) -> TextRange {
        self.tree
            .range_between(self.raw().first_token, self.raw().token_end)
    }

    /// Its text as it is written, with the comments and the whitespace inside it.
    pub fn text(self) -> &'t str {
        self.tree.text_of(self.range())
    }

    /// The node around it, or `None` for the root.
    pub fn parent(self) -> Option<Self> {
        (self.id != NodeId::ROOT).then(|| Self::new(self.tree, self.raw().parent))
    }

    /// The node itself, then the node around it, and so on up to the root.
    pub fn ancestors(self) -> Ancestors<'t> {
        Ancestors { next: Some(self) }
    }

    /// Whether another node of the same tree is this node or is inside it.
    pub fn contains(self, other: Self) -> bool {
        (self.id..self.raw().subtree_end).contains(&other.id)
    }

    /// Its first child node.
    pub fn first_child(self) -> Option<Self> {
        self.children().next()
    }

    /// The next node with the same parent.
    pub fn next_sibling(self) -> Option<Self> {
        let next = self.raw().subtree_end;
        (next < self.parent()?.raw().subtree_end).then(|| Self::new(self.tree, next))
    }

    /// Its child nodes, in the order of the file.
    pub fn children(self) -> Children<'t> {
        Children {
            tree: self.tree,
            next: NodeId(self.id.0 + 1),
            end: self.raw().subtree_end,
        }
    }

    /// Its child nodes and the tokens it holds itself, the skipped ones included, in the order of the
    /// file.
    pub fn children_with_tokens(self) -> ChildrenWithTokens<'t> {
        ChildrenWithTokens {
            children: self.children(),
            next: self.raw().first_token,
            end: self.raw().token_end,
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

    /// A walk through the node, with a step on entering and on leaving each node.
    pub fn walk(self) -> Walk<'t> {
        Walk {
            start: self,
            next: Some(WalkEvent::Enter(self)),
        }
    }

    /// Every token in it, the skipped ones included, in the order of the file.
    pub fn tokens(self) -> Tokens<'t> {
        Tokens {
            tree: self.tree,
            next: self.raw().first_token,
            end: self.raw().token_end,
        }
    }

    /// Its first token. It is one that the grammar reads, but for the root's.
    pub fn first_token(self) -> SyntaxToken<'t> {
        SyntaxToken::new(self.tree, self.raw().first_token)
    }

    /// Its last token. It is one that the grammar reads.
    pub fn last_token(self) -> SyntaxToken<'t> {
        // No node is empty.
        let last = self.raw().token_end.0.saturating_sub(1);
        SyntaxToken::new(self.tree, TokenId(last))
    }
}

impl<'t> SyntaxToken<'t> {
    pub(crate) fn new(tree: &'t SyntaxTree, id: TokenId) -> Self {
        Self { tree, id }
    }

    /// The tree it is in.
    pub fn tree(self) -> &'t SyntaxTree {
        self.tree
    }

    /// Its number in its tree.
    pub fn id(self) -> TokenId {
        self.id
    }

    /// The kind it was parsed as: the lexer's, or that of the contextual keyword it was read as.
    pub fn kind(self) -> SyntaxKind {
        self.tree.token_kind(self.id)
    }

    /// The kind the lexer gave it.
    pub fn lexer_kind(self) -> TokenKind {
        if let Some(kind) = self.kind().to_token_kind() {
            return kind;
        }
        // Only `non-sealed` is more than one token. It is always three, with nothing between them,
        // and a word follows each of its hyphens, so two of it never touch.
        let is_part = |token: Option<Self>| {
            token.is_some_and(|token| token.kind() == SyntaxKind::NonSealedKw)
        };
        if is_part(Some(self)) && is_part(self.previous()) && is_part(self.next()) {
            TokenKind::Minus
        } else {
            TokenKind::Identifier
        }
    }

    /// Whether the grammar does not read it: whitespace, a line terminator, a comment, or text that
    /// starts no token.
    pub fn is_skipped(self) -> bool {
        self.kind().is_skipped()
    }

    /// Where it is. Only the end of the file is empty.
    pub fn range(self) -> TextRange {
        self.tree.range_between(self.id, TokenId(self.id.0 + 1))
    }

    /// Its text as it is written, Unicode escapes included.
    pub fn text(self) -> &'t str {
        self.tree.text_of(self.range())
    }

    /// The innermost node that holds it.
    pub fn parent(self) -> SyntaxNode<'t> {
        SyntaxNode::new(self.tree, self.tree.holder(self.id))
    }

    /// The token before it, a skipped one included.
    pub fn previous(self) -> Option<Self> {
        self.tree.token(TokenId(self.id.0.checked_sub(1)?))
    }

    /// The token after it, a skipped one included.
    pub fn next(self) -> Option<Self> {
        self.tree.token(TokenId(self.id.0.checked_add(1)?))
    }
}

impl<'t> SyntaxElement<'t> {
    /// The kind of the node or of the token.
    pub fn kind(self) -> SyntaxKind {
        match self {
            Self::Node(node) => node.kind(),
            Self::Token(token) => token.kind(),
        }
    }

    /// Where it is.
    pub fn range(self) -> TextRange {
        match self {
            Self::Node(node) => node.range(),
            Self::Token(token) => token.range(),
        }
    }

    /// The node, or `None` for a token.
    pub fn node(self) -> Option<SyntaxNode<'t>> {
        match self {
            Self::Node(node) => Some(node),
            Self::Token(_) => None,
        }
    }

    /// The token, or `None` for a node.
    pub fn token(self) -> Option<SyntaxToken<'t>> {
        match self {
            Self::Node(_) => None,
            Self::Token(token) => Some(token),
        }
    }
}

// Two handles are equal when they are for the same node or token of the same tree, and not of two
// trees that look alike.
impl PartialEq for SyntaxNode<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.tree, other.tree) && self.id == other.id
    }
}

impl Eq for SyntaxNode<'_> {}

impl Hash for SyntaxNode<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.tree, state);
        self.id.hash(state);
    }
}

impl PartialEq for SyntaxToken<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.tree, other.tree) && self.id == other.id
    }
}

impl Eq for SyntaxToken<'_> {}

impl Hash for SyntaxToken<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.tree, state);
        self.id.hash(state);
    }
}

impl fmt::Debug for SyntaxNode<'_> {
    /// Writes the node as a tree's printed form has it, without what is inside it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mark = if self.holds_error() { "!" } else { "" };
        write!(f, "{:?}{mark}@{}", self.kind(), self.range())
    }
}

impl fmt::Debug for SyntaxToken<'_> {
    /// Writes the token as a tree's printed form has it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}@{} {:?}", self.kind(), self.range(), self.text())
    }
}

/// See [`SyntaxNode::ancestors`].
#[derive(Clone, Debug)]
pub struct Ancestors<'t> {
    next: Option<SyntaxNode<'t>>,
}

impl<'t> Iterator for Ancestors<'t> {
    type Item = SyntaxNode<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.next?;
        self.next = node.parent();
        Some(node)
    }
}

impl FusedIterator for Ancestors<'_> {}

/// See [`SyntaxNode::children`].
#[derive(Clone)]
pub struct Children<'t> {
    tree: &'t SyntaxTree,
    next: NodeId,
    end: NodeId,
}

impl<'t> Iterator for Children<'t> {
    type Item = SyntaxNode<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        let node = SyntaxNode::new(self.tree, self.next);
        self.next = node.raw().subtree_end;
        Some(node)
    }
}

impl FusedIterator for Children<'_> {}

/// See [`SyntaxNode::children_with_tokens`].
#[derive(Clone)]
pub struct ChildrenWithTokens<'t> {
    children: Children<'t>,
    next: TokenId,
    end: TokenId,
}

impl<'t> Iterator for ChildrenWithTokens<'t> {
    type Item = SyntaxElement<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        let tree = self.children.tree;
        if self.children.next < self.children.end
            && tree.raw(self.children.next).first_token == self.next
        {
            let node = self.children.next()?;
            self.next = node.raw().token_end;
            return Some(SyntaxElement::Node(node));
        }
        let token = SyntaxToken::new(tree, self.next);
        self.next = TokenId(self.next.0 + 1);
        Some(SyntaxElement::Token(token))
    }
}

impl FusedIterator for ChildrenWithTokens<'_> {}

/// See [`SyntaxNode::descendants`].
#[derive(Clone)]
pub struct Descendants<'t> {
    tree: &'t SyntaxTree,
    next: NodeId,
    end: NodeId,
}

impl<'t> Iterator for Descendants<'t> {
    type Item = SyntaxNode<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        let node = SyntaxNode::new(self.tree, self.next);
        self.next = NodeId(self.next.0 + 1);
        Some(node)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.end.index() - self.next.index();
        (left, Some(left))
    }
}

impl ExactSizeIterator for Descendants<'_> {}
impl FusedIterator for Descendants<'_> {}

/// See [`SyntaxNode::walk`].
#[derive(Clone, Debug)]
pub struct Walk<'t> {
    start: SyntaxNode<'t>,
    next: Option<WalkEvent<'t>>,
}

impl<'t> Iterator for Walk<'t> {
    type Item = WalkEvent<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        let event = self.next?;
        self.next = match event {
            WalkEvent::Enter(node) => Some(
                node.first_child()
                    .map_or(WalkEvent::Leave(node), WalkEvent::Enter),
            ),
            WalkEvent::Leave(node) if node == self.start => None,
            WalkEvent::Leave(node) => match node.next_sibling() {
                Some(sibling) => Some(WalkEvent::Enter(sibling)),
                None => node.parent().map(WalkEvent::Leave),
            },
        };
        Some(event)
    }
}

impl FusedIterator for Walk<'_> {}

/// See [`SyntaxNode::tokens`].
#[derive(Clone)]
pub struct Tokens<'t> {
    tree: &'t SyntaxTree,
    next: TokenId,
    end: TokenId,
}

impl<'t> Iterator for Tokens<'t> {
    type Item = SyntaxToken<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        let token = SyntaxToken::new(self.tree, self.next);
        self.next = TokenId(self.next.0 + 1);
        Some(token)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.end.index() - self.next.index();
        (left, Some(left))
    }
}

impl DoubleEndedIterator for Tokens<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        self.end = TokenId(self.end.0 - 1);
        Some(SyntaxToken::new(self.tree, self.end))
    }
}

impl ExactSizeIterator for Tokens<'_> {}
impl FusedIterator for Tokens<'_> {}
