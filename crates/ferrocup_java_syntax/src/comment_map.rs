//! What each comment belongs to. `docs/design/comments.md` has the rules and the reasons.

use std::ops::Range;

use crate::doc_comment::is_documentation;
use crate::{NodeId, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, TokenId};

/// A node or a token, by its number in its tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Element {
    /// A node.
    Node(NodeId),
    /// A token.
    Token(TokenId),
}

impl Element {
    /// The node or the token with this number, or `None` when the tree has none.
    pub fn of(self, tree: &SyntaxTree) -> Option<SyntaxElement<'_>> {
        match self {
            Self::Node(id) => tree.node(id).map(SyntaxElement::Node),
            Self::Token(id) => tree.token(id).map(SyntaxElement::Token),
        }
    }
}

impl From<NodeId> for Element {
    fn from(id: NodeId) -> Self {
        Self::Node(id)
    }
}

impl From<TokenId> for Element {
    fn from(id: TokenId) -> Self {
        Self::Token(id)
    }
}

impl From<SyntaxNode<'_>> for Element {
    fn from(node: SyntaxNode<'_>) -> Self {
        Self::Node(node.id())
    }
}

impl From<SyntaxToken<'_>> for Element {
    fn from(token: SyntaxToken<'_>) -> Self {
        Self::Token(token.id())
    }
}

impl From<SyntaxElement<'_>> for Element {
    fn from(element: SyntaxElement<'_>) -> Self {
        match element {
            SyntaxElement::Node(node) => node.into(),
            SyntaxElement::Token(token) => token.into(),
        }
    }
}

/// Where a comment is, seen from what it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Placement {
    /// Before it, as `// why` on the line above `foo();`.
    Leading,
    /// After it, as in `foo(); // why`.
    Trailing,
    /// Inside a node with nothing else between its brackets, as in `{ /* nothing */ }`, or in a file
    /// that holds only comments.
    Dangling,
}

/// A comment, and what it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Comment {
    /// The comment. Each line of a run of `///` lines is a comment of its own here.
    pub token: TokenId,
    /// Where it is, seen from [`element`](Self::element).
    pub placement: Placement,
    /// What it leads or trails: a child node of [`enclosing`](Self::enclosing), or a token that
    /// `enclosing` holds itself and that is not skipped. Of nodes that start together it is the
    /// outermost. A comment that dangles has `enclosing` here.
    pub element: Element,
    /// The innermost node around it, which holds the token itself.
    pub enclosing: NodeId,
    /// The line breaks back to the nearest token that is not whitespace, another comment included, or
    /// to the start of the file. It is 0 for a comment that does not start its line, and for one at
    /// the very start of the file. It is at least 2 after a blank line, and at least 1 when the blank line
    /// is the first of the file.
    pub line_breaks_before: u32,
    /// The line breaks on to the nearest token that is not whitespace, another comment and the end of
    /// the file included.
    pub line_breaks_after: u32,
    /// The line terminators written as Unicode escapes, over the same tokens as
    /// [`line_breaks_before`](Self::line_breaks_before), which does not count them.
    pub escaped_terminators_before: u32,
    /// The same, over the tokens of [`line_breaks_after`](Self::line_breaks_after). A `//` comment can
    /// end in one of these with no line break after it.
    pub escaped_terminators_after: u32,
}

/// What each comment of a tree belongs to.
///
/// A comment leads what follows it, trails what comes before it, or dangles in the node around it. It
/// belongs to an element of its enclosing node: a child node, or a token that the node holds itself
/// and that is not skipped.
///
/// - It **dangles** when nothing but an edge is on each side. An edge is an opening `(`, `[` or `{`, or
///   the start of the file, before it, and a closing `)`, `]` or `}`, or the end of the file, after it.
/// - It **trails** the element before it, an opening bracket included, when no line break is between
///   the two, and it is a `//` comment, or has a line break between it and the next token that is not
///   skipped, or has nothing but an edge after it. A documentation comment does not do so, and neither
///   does a comment after one that leads.
/// - Otherwise it **leads** the element after it, when that is no edge.
/// - Otherwise it **trails** the element before it.
///
/// Between two elements, the comments that trail the first come before those that lead the second. A
/// line break is one in the bytes of the file, never a Unicode escape. One inside a comment counts for
/// the comments beside that one.
///
/// It is made for any tree, one with errors included. A reader that prints comments has to ask about
/// tokens as well as nodes: in `if /* c */ (x)` the comment leads the `(`.
#[derive(Clone, Debug)]
pub struct CommentMap {
    /// In the order of the file.
    comments: Vec<Comment>,
    /// The same, in the order of what they belong to, then of their placement, then of the file.
    by_element: Vec<Comment>,
}

impl CommentMap {
    /// Places every comment of a tree. It is one pass over the tokens and the nodes, and a sort of the
    /// comments.
    pub fn new(tree: &SyntaxTree) -> Self {
        Self::without(tree, &[])
    }

    /// Places every comment of a tree as if some other tokens were not in the file, for a reader that
    /// leaves them out of what it writes.
    ///
    /// `left_out` has the ranges of their indexes, in order and apart. A comment in one of them is not
    /// left out. A node with no token left is none, and one whose first or last tokens are left out
    /// starts or ends with the next that is not.
    pub fn without(tree: &SyntaxTree, left_out: &[Range<u32>]) -> Self {
        let comments = Pass::new(tree).run(left_out);
        let mut by_element = comments.clone();
        by_element.sort_by_key(|comment| (comment.element, comment.placement, comment.token));
        Self {
            comments,
            by_element,
        }
    }

    /// Every comment, in the order of the file.
    pub fn comments(&self) -> &[Comment] {
        &self.comments
    }

    /// The comment that a token is, or `None` when the token is no comment.
    pub fn get(&self, token: TokenId) -> Option<&Comment> {
        let place = self
            .comments
            .binary_search_by_key(&token, |comment| comment.token);
        self.comments.get(place.ok()?)
    }

    /// The comments that lead a node or a token, in the order of the file.
    pub fn leading(&self, of: impl Into<Element>) -> &[Comment] {
        self.find(of.into(), Placement::Leading)
    }

    /// The comments that trail a node or a token, in the order of the file.
    pub fn trailing(&self, of: impl Into<Element>) -> &[Comment] {
        self.find(of.into(), Placement::Trailing)
    }

    /// The comments that dangle in a node, in the order of the file.
    pub fn dangling(&self, in_node: NodeId) -> &[Comment] {
        self.find(Element::Node(in_node), Placement::Dangling)
    }

    fn find(&self, element: Element, placement: Placement) -> &[Comment] {
        let key = (element, placement);
        let of = |comment: &Comment| (comment.element, comment.placement);
        let start = self.by_element.partition_point(|comment| of(comment) < key);
        let end = self
            .by_element
            .partition_point(|comment| of(comment) <= key);
        self.by_element.get(start..end).unwrap_or_default()
    }
}

/// A node that the pass is in.
struct Open<'t> {
    node: SyntaxNode<'t>,
    /// The last of its elements that ended.
    last: Option<SyntaxElement<'t>>,
}

/// The line terminators since the last token that is not whitespace.
#[derive(Clone, Copy, Default)]
struct Terminators {
    written: u32,
    escaped: u32,
}

/// A comment that waits for the next token that is not skipped, which says what follows it.
struct Waiting<'t> {
    token: SyntaxToken<'t>,
    before: Terminators,
    after: Terminators,
    /// Whether no line break is between it and the last token that is not skipped.
    is_beside: bool,
}

/// One pass over the tokens of a tree.
struct Pass<'t> {
    tree: &'t SyntaxTree,
    /// The nodes that the last token is in, the innermost last. The root stays.
    open: Vec<Open<'t>>,
    /// The comments since the last token that is not skipped.
    waiting: Vec<Waiting<'t>>,
    /// Whether a line break came since then.
    has_break: bool,
    /// How many of the comments that wait have a line break after them.
    before_break: usize,
    comments: Vec<Comment>,
}

impl<'t> Pass<'t> {
    fn new(tree: &'t SyntaxTree) -> Self {
        let node = tree.root();
        Self {
            tree,
            open: vec![Open { node, last: None }],
            waiting: Vec::new(),
            has_break: false,
            before_break: 0,
            comments: Vec::new(),
        }
    }

    fn run(mut self, left_out: &[Range<u32>]) -> Vec<Comment> {
        let mut left_out = left_out.iter().peekable();
        let mut nodes = self.tree.root().descendants().skip(1).peekable();
        let mut terminators = Terminators::default();
        let mut is_after_comment = false;
        for token in self.tree.tokens() {
            let kind = token.kind();
            if matches!(kind, SyntaxKind::Whitespace | SyntaxKind::LineTerminator) {
                if holds_line_break(token) {
                    terminators.written += 1;
                    self.line_break();
                } else if kind == SyntaxKind::LineTerminator {
                    terminators.escaped += 1;
                }
                continue;
            }
            let index = token.id().get();
            while left_out.next_if(|range| range.end <= index).is_some() {}
            if !kind.is_comment() && left_out.peek().is_some_and(|range| range.contains(&index)) {
                continue;
            }
            let since = std::mem::take(&mut terminators);
            if let Some(comment) = self.waiting.last_mut().filter(|_| is_after_comment) {
                comment.after = since;
            }
            is_after_comment = kind.is_comment();
            if token.is_skipped() {
                let is_beside = !self.has_break;
                if holds_line_break(token) {
                    self.line_break();
                }
                if is_after_comment {
                    self.waiting.push(Waiting {
                        token,
                        before: since,
                        after: Terminators::default(),
                        is_beside,
                    });
                }
                continue;
            }

            // No node but the root starts or ends with a skipped token, so the comments that wait are
            // all in the innermost node that goes on up to here.
            while let Some(ended) = self
                .open
                .pop_if(|open| open.node.last_token().id() < token.id())
            {
                self.ended(SyntaxElement::Node(ended.node));
            }
            // One that ends before the token has none that is left.
            while nodes
                .next_if(|node| node.last_token().id() < token.id())
                .is_some()
            {}
            let starts = |node: &SyntaxNode<'_>| node.first_token().id() <= token.id();
            let outermost = nodes.peek().copied().filter(starts);
            self.place(outermost.map_or(SyntaxElement::Token(token), SyntaxElement::Node));
            while let Some(node) = nodes.next_if(starts) {
                self.open.push(Open { node, last: None });
            }
            self.ended(SyntaxElement::Token(token));
        }
        self.comments
    }

    fn line_break(&mut self) {
        self.has_break = true;
        self.before_break = self.waiting.len();
    }

    /// Notes that an element of the innermost open node ended.
    fn ended(&mut self, element: SyntaxElement<'t>) {
        if let Some(open) = self.open.last_mut() {
            open.last = Some(element);
        }
    }

    /// Places the comments that wait, before the next element of the innermost open node.
    fn place(&mut self, next: SyntaxElement<'t>) {
        use SyntaxKind::{Eof, LBrace, LBracket, LParen, RBrace, RBracket, RParen};

        let before_break = std::mem::take(&mut self.before_break);
        self.has_break = false;
        let Some(&Open { node, last }) = self.open.last() else {
            return;
        };
        let follows = !matches!(next.kind(), RParen | RBracket | RBrace | Eof);
        let precedes = last.is_some_and(|last| !matches!(last.kind(), LParen | LBracket | LBrace));
        let mut leads = false;
        for (index, comment) in self.waiting.drain(..).enumerate() {
            let token = comment.token;
            let is_line = matches!(
                token.kind(),
                SyntaxKind::LineComment | SyntaxKind::DocLineComment
            );
            let trails = comment.is_beside
                && !leads
                && !is_documentation(token)
                && (is_line || index < before_break || !follows);
            let (placement, element) = match last {
                _ if !precedes && !follows => (Placement::Dangling, node.into()),
                Some(last) if trails || !follows => (Placement::Trailing, last.into()),
                _ => {
                    leads = true;
                    (Placement::Leading, next.into())
                }
            };
            self.comments.push(Comment {
                token: token.id(),
                placement,
                element,
                enclosing: node.id(),
                line_breaks_before: comment.before.written,
                line_breaks_after: comment.after.written,
                escaped_terminators_before: comment.before.escaped,
                escaped_terminators_after: comment.after.escaped,
            });
        }
    }
}

/// Whether a token has a line ending of the file's bytes in it.
fn holds_line_break(token: SyntaxToken<'_>) -> bool {
    token.text().contains(['\n', '\r'])
}
