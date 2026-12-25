//! The builder: the only thing that makes a tree.

use std::fmt;
use std::sync::Arc;

use ferrocup_java_lexer::{LexError, Lexed, Token, TokenKind, name_text};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, TextRange};

use crate::tree::Node;
use crate::{NodeId, SyntaxKind, SyntaxTree, TokenId};

/// Makes the tree of one file from the calls of a parser, which say where each node starts and ends
/// and what each token was read as.
///
/// The calls come in the order of the file, and a node before what it holds. The parser never says
/// where whitespace, a comment or text that starts no token goes: the builder puts it into the node
/// that is open when the next token is taken, so no node but the root starts or ends with one.
///
/// A wrong call is a mistake in Ferrocup, and not in the file. The builder keeps the first, ignores
/// every call after it, and [`finish`](Self::finish) gives it back, so a parser checks nothing at
/// each call.
#[derive(Debug)]
pub struct TreeBuilder {
    text: Arc<SourceText>,
    version: JavaVersion,
    tokens: Vec<Token>,
    lex_errors: std::iter::Peekable<std::vec::IntoIter<LexError>>,
    /// The kind of each token that has a place in the tree. The others follow them.
    kinds: Vec<SyntaxKind>,
    /// One past the last token that was taken, which no skipped one is.
    taken: usize,
    /// How many of the three tokens of a `non-sealed` are still to be taken.
    non_sealed_left: u8,
    nodes: Vec<Node>,
    /// The nodes that are open, the innermost last.
    open: Vec<NodeId>,
    error: Option<BuildError>,
}

/// What a tree is made of, once the builder has checked it.
pub(crate) struct Checked {
    pub(crate) text: Arc<SourceText>,
    pub(crate) version: JavaVersion,
    pub(crate) token_starts: Vec<u32>,
    pub(crate) token_kinds: Vec<SyntaxKind>,
    pub(crate) nodes: Vec<Node>,
}

/// Why the builder refused a tree. It is always a mistake in Ferrocup, and never one in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// The tokens leave a gap before this one, overlap it, or do not reach the end of the text, or
    /// it ends inside a character.
    TokensDoNotCover(TextRange),
    /// The last token is not the empty end of the file, or another token is one or is empty.
    NoEndOfFile,
    /// There are more tokens or nodes than a tree can number.
    TooLarge,
    /// A node was opened with the kind of a token.
    NotANodeKind(SyntaxKind),
    /// A token was taken as a kind that it does not have.
    WrongTokenKind {
        /// The kind it was taken as.
        kind: SyntaxKind,
        /// The token.
        range: TextRange,
    },
    /// A token was taken after the end of the file.
    NoTokenLeft,
    /// The root was closed before every token was taken.
    TokensLeftOver,
    /// A node was closed with no token taken inside it.
    EmptyNode(SyntaxKind),
    /// A node was closed, or marked, when none was open.
    NoOpenNode,
    /// The tree was finished with this many nodes open.
    UnfinishedNodes(usize),
    /// The outermost level is not one compilation unit.
    NotOneRoot,
    /// A node holds a child of a kind that its rule in the grammar description does not name.
    UnexpectedChild {
        /// The kind of the node.
        parent: SyntaxKind,
        /// The kind of the child, a node or a token.
        child: SyntaxKind,
    },
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TokensDoNotCover(range) => {
                write!(f, "the tokens do not cover the text at {range}")
            }
            Self::NoEndOfFile => f.write_str("the tokens do not end with one end of the file"),
            Self::TooLarge => f.write_str("there are too many tokens or nodes for a tree"),
            Self::NotANodeKind(kind) => write!(f, "{kind:?} is not a kind of node"),
            Self::WrongTokenKind { kind, range } => {
                write!(f, "the token at {range} cannot be read as {kind:?}")
            }
            Self::NoTokenLeft => f.write_str("a token was taken after the end of the file"),
            Self::TokensLeftOver => f.write_str("the root was closed before the end of the file"),
            Self::EmptyNode(kind) => write!(f, "a node of kind {kind:?} is empty"),
            Self::NoOpenNode => f.write_str("no node is open"),
            Self::UnfinishedNodes(count) => write!(f, "{count} nodes were never closed"),
            Self::NotOneRoot => f.write_str("the outermost level is not one compilation unit"),
            Self::UnexpectedChild { parent, child } => {
                write!(
                    f,
                    "a node of kind {parent:?} cannot hold one of kind {child:?}"
                )
            }
        }
    }
}

impl std::error::Error for BuildError {}

impl TreeBuilder {
    /// A builder for the tree of `text`, read as `version`. `lexed` is what the lexer made of that
    /// text at that version.
    pub fn new(text: Arc<SourceText>, lexed: Lexed, version: JavaVersion) -> Self {
        let error = check_tokens(&text, &lexed.tokens).err();
        Self {
            kinds: Vec::with_capacity(lexed.tokens.len()),
            text,
            version,
            tokens: lexed.tokens,
            lex_errors: lexed.errors.into_iter().peekable(),
            taken: 0,
            non_sealed_left: 0,
            nodes: Vec::new(),
            open: Vec::new(),
            error,
        }
    }

    /// Opens a node. What is taken up to the [`finish_node`](Self::finish_node) that closes it is
    /// inside it.
    pub fn start_node(&mut self, kind: SyntaxKind) {
        self.step(|builder| builder.open_node(kind));
    }

    /// Takes the next token that is not skipped, as the kind given: the one that the lexer gave, or
    /// that of the contextual keyword that it spells. `non-sealed` is taken by three calls.
    pub fn token(&mut self, kind: SyntaxKind) {
        self.step(|builder| builder.take_token(kind));
    }

    /// Closes the innermost open node.
    pub fn finish_node(&mut self) {
        self.step(Self::close_node);
    }

    /// Marks the innermost open node as one that holds an error, such as something missing.
    pub fn mark_error(&mut self) {
        self.step(|builder| {
            let node = builder.innermost().ok_or(BuildError::NoOpenNode)?;
            node.flags |= Node::HOLDS_ERROR;
            Ok(())
        });
    }

    /// The tree.
    ///
    /// # Errors
    ///
    /// Gives the first thing that was wrong with the tokens or with a call.
    pub fn finish(self) -> Result<SyntaxTree, BuildError> {
        if let Some(error) = self.error {
            return Err(error);
        }
        if !self.open.is_empty() {
            return Err(BuildError::UnfinishedNodes(self.open.len()));
        }
        if self.nodes.is_empty() {
            return Err(BuildError::NotOneRoot);
        }
        Ok(SyntaxTree::new(Checked {
            text: self.text,
            version: self.version,
            token_starts: self
                .tokens
                .iter()
                .map(|token| token.range.start().get())
                .collect(),
            token_kinds: self.kinds,
            nodes: self.nodes,
        }))
    }

    /// Does what one call asks for, unless a call before it was wrong.
    fn step(&mut self, call: impl FnOnce(&mut Self) -> Result<(), BuildError>) {
        if self.error.is_none() {
            self.error = call(self).err();
        }
    }

    fn innermost(&mut self) -> Option<&mut Node> {
        let id = self.open.last()?;
        self.nodes.get_mut(id.index())
    }

    fn open_node(&mut self, kind: SyntaxKind) -> Result<(), BuildError> {
        if !kind.is_node() {
            return Err(BuildError::NotANodeKind(kind));
        }
        self.refuse_inside_non_sealed(kind)?;
        let is_root = kind == SyntaxKind::CompilationUnit;
        let parent = match self.innermost().map(|node| node.kind) {
            None if is_root && self.nodes.is_empty() => NodeId::ROOT,
            None => return Err(BuildError::NotOneRoot),
            Some(parent) => {
                // An error node may be anywhere, and the root nowhere.
                if is_root || !(kind == SyntaxKind::Error || parent.may_hold(kind)) {
                    return Err(BuildError::UnexpectedChild {
                        parent,
                        child: kind,
                    });
                }
                // The skipped tokens before a node go to the node around it.
                self.place_skipped();
                self.open.last().copied().unwrap_or(NodeId::ROOT)
            }
        };
        let id = NodeId(number(self.nodes.len())?);
        let first_token = TokenId(number(self.kinds.len())?);
        self.nodes.push(Node {
            kind,
            flags: if kind == SyntaxKind::Error {
                Node::HOLDS_ERROR
            } else {
                0
            },
            parent,
            first_token,
            // Both ends are set when it is closed.
            token_end: first_token,
            subtree_end: id,
        });
        self.open.push(id);
        Ok(())
    }

    fn take_token(&mut self, kind: SyntaxKind) -> Result<(), BuildError> {
        if self.kinds.len() == self.tokens.len() {
            return Err(BuildError::NoTokenLeft);
        }
        let Some(holder) = self.innermost().map(|node| node.kind) else {
            return Err(BuildError::NotOneRoot);
        };
        self.place_skipped();
        // The end of the file is never skipped, so there is a token.
        let Some(&token) = self.tokens.get(self.kinds.len()) else {
            return Err(BuildError::NoTokenLeft);
        };
        self.check_kind(token, kind)?;
        // An error node holds any token but the end of the file.
        if kind == SyntaxKind::Eof && holder == SyntaxKind::Error || !holder.may_hold(kind) {
            return Err(BuildError::UnexpectedChild {
                parent: holder,
                child: kind,
            });
        }
        self.place(token, kind);
        self.taken = self.kinds.len();
        Ok(())
    }

    fn close_node(&mut self) -> Result<(), BuildError> {
        self.refuse_inside_non_sealed(SyntaxKind::NonSealedKw)?;
        let Some(id) = self.open.pop() else {
            return Err(BuildError::NoOpenNode);
        };
        let subtree_end = NodeId(number(self.nodes.len())?);
        let token_end = TokenId(number(self.taken)?);
        let Some(node) = self.nodes.get_mut(id.index()) else {
            return Err(BuildError::NoOpenNode);
        };
        if token_end <= node.first_token {
            return Err(BuildError::EmptyNode(node.kind));
        }
        node.token_end = token_end;
        node.subtree_end = subtree_end;
        let holds_error = node.holds_error();
        if let Some(parent) = self.innermost() {
            if holds_error {
                parent.flags |= Node::HOLDS_ERROR;
            }
        } else if self.taken != self.tokens.len() {
            return Err(BuildError::TokensLeftOver);
        }
        Ok(())
    }

    /// Puts the skipped tokens that come next into the innermost open node.
    fn place_skipped(&mut self) {
        while let Some(&token) = self.tokens.get(self.kinds.len()) {
            let kind = SyntaxKind::from_token_kind(token.kind);
            if !kind.is_skipped() {
                break;
            }
            self.place(token, kind);
        }
    }

    /// Puts the next token into the innermost open node, and marks that node when the token holds an
    /// error of the lexer's.
    fn place(&mut self, token: Token, kind: SyntaxKind) {
        self.kinds.push(kind);
        let mut is_wrong = kind == SyntaxKind::ErrorToken;
        // The errors are in order of where they start. One at the end of the text is in the end of
        // the file, which is empty.
        while self
            .lex_errors
            .next_if(|error| {
                error.range.start() < token.range.end() || token.kind == TokenKind::Eof
            })
            .is_some()
        {
            is_wrong = true;
        }
        if is_wrong && let Some(node) = self.innermost() {
            node.flags |= Node::HOLDS_ERROR;
        }
    }

    /// Checks that a token, which is the next one, may be taken as a kind.
    fn check_kind(&mut self, token: Token, kind: SyntaxKind) -> Result<(), BuildError> {
        let is_right = if self.non_sealed_left > 0 {
            kind == SyntaxKind::NonSealedKw
        } else if kind == SyntaxKind::NonSealedKw {
            self.at_non_sealed()
        } else {
            kind == SyntaxKind::from_token_kind(token.kind)
                || kind.is_contextual_keyword()
                    && kind
                        .fixed_text()
                        .is_some_and(|word| self.is_name(token, word))
        };
        if !is_right {
            return Err(BuildError::WrongTokenKind {
                kind,
                range: token.range,
            });
        }
        if kind == SyntaxKind::NonSealedKw {
            self.non_sealed_left = self.non_sealed_left.checked_sub(1).unwrap_or(2);
        }
        Ok(())
    }

    /// Whether the next three tokens are those of `non-sealed`. Whitespace is a token, so there is
    /// none between them.
    fn at_non_sealed(&self) -> bool {
        let next = self.kinds.len();
        matches!(
            self.tokens.get(next..next + 3),
            Some(&[non, minus, sealed])
                if self.is_name(non, "non")
                    && minus.kind == TokenKind::Minus
                    && self.is_name(sealed, "sealed")
        )
    }

    /// Whether a token is a name that spells a word.
    fn is_name(&self, token: Token, word: &str) -> bool {
        let written = self.text.as_str().get(token.range.to_usize());
        token.kind == TokenKind::Identifier
            && written.is_some_and(|written| name_text(written, self.version) == word)
    }

    /// Refuses to open or close a node between the tokens of a `non-sealed`.
    fn refuse_inside_non_sealed(&self, kind: SyntaxKind) -> Result<(), BuildError> {
        match self.tokens.get(self.kinds.len()) {
            Some(token) if self.non_sealed_left > 0 => Err(BuildError::WrongTokenKind {
                kind,
                range: token.range,
            }),
            _ => Ok(()),
        }
    }
}

/// A place in an array as a number of a tree, whose ends are numbers too.
fn number(index: usize) -> Result<u32, BuildError> {
    u32::try_from(index).map_err(|_| BuildError::TooLarge)
}

/// Checks that the tokens cover the text, and that only the last is empty.
fn check_tokens(text: &SourceText, tokens: &[Token]) -> Result<(), BuildError> {
    let text = text.as_str();
    number(tokens.len())?;
    let Some((eof, others)) = tokens.split_last() else {
        return Err(BuildError::NoEndOfFile);
    };
    let mut end = 0;
    for token in others {
        let range = token.range.to_usize();
        if token.kind == TokenKind::Eof || range.is_empty() {
            return Err(BuildError::NoEndOfFile);
        }
        // No text is found between two offsets when one is inside a character or past the end.
        if range.start != end || text.get(range.clone()).is_none() {
            return Err(BuildError::TokensDoNotCover(token.range));
        }
        end = range.end;
    }
    if eof.kind != TokenKind::Eof || !eof.range.is_empty() {
        return Err(BuildError::NoEndOfFile);
    }
    if end != text.len() || eof.range.start().to_usize() != end {
        return Err(BuildError::TokensDoNotCover(eof.range));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn a_count_that_a_tree_has_no_number_for_is_refused() {
        let last = usize::try_from(u32::MAX).unwrap();
        assert_eq!(number(last), Ok(u32::MAX));
        assert_eq!(number(last + 1), Err(BuildError::TooLarge));
    }
}
