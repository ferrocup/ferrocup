//! The builder: the only thing that makes a tree.

use std::fmt;
use std::sync::Arc;

use ferrocup_text::{Offset, SourceText, TextRange};

use crate::tree::Node;
use crate::{DocComment, DocProblem, NodeKind, PieceKind};

/// Makes the tree of one comment from the calls of a parser, which say where each node starts and
/// ends and what each piece is.
///
/// The calls come in the order of the text, and a node before what it holds. A piece says where it
/// starts as well as where it ends, so a parser that passes over a byte is found out.
///
/// A wrong call is a mistake in Ferrocup, and not in the comment. The builder keeps the first,
/// ignores every call after it, and [`finish`](Self::finish) gives it back, so a parser checks
/// nothing at each call.
#[derive(Debug)]
pub struct DocBuilder {
    text: Arc<SourceText>,
    range: TextRange,
    /// The end of the last piece, which is where the next one starts.
    covered: Offset,
    piece_starts: Vec<u32>,
    piece_kinds: Vec<PieceKind>,
    nodes: Vec<Node>,
    /// The nodes that are open, the innermost last.
    open: Vec<u32>,
    problems: Vec<DocProblem>,
    error: Option<BuildError>,
}

/// Why the builder refused a tree. It is always a mistake in Ferrocup, and never one in the comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// The comment is not a range of the text.
    NotInTheText(TextRange),
    /// This piece leaves a gap after the one before it, overlaps it, is empty, goes past the end of
    /// the comment, or cuts a character.
    WrongPiece(TextRange),
    /// The pieces do not reach the end of the comment. They end here.
    NotCovered(Offset),
    /// A piece was added, or a node closed, when no node was open.
    NoOpenNode,
    /// A node was closed with no piece inside it.
    EmptyNode(NodeKind),
    /// The tree was finished with this many nodes open.
    UnfinishedNodes(usize),
    /// The outermost level is not one comment, or a comment is inside another node.
    NotOneRoot,
    /// There are more nodes than a tree can number.
    TooLarge,
    /// This problem is not inside the comment.
    ProblemOutside(DocProblem),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInTheText(range) => write!(f, "{range} is not a range of the text"),
            Self::WrongPiece(range) => {
                write!(f, "the piece at {range} does not go on with the comment")
            }
            Self::NotCovered(end) => write!(f, "the pieces of the comment end at {end}"),
            Self::NoOpenNode => f.write_str("no node is open"),
            Self::EmptyNode(kind) => write!(f, "a node of kind {kind:?} is empty"),
            Self::UnfinishedNodes(count) => write!(f, "{count} nodes were never closed"),
            Self::NotOneRoot => f.write_str("the outermost level is not one comment"),
            Self::TooLarge => f.write_str("there are too many nodes for a tree"),
            Self::ProblemOutside(problem) => {
                write!(f, "the problem at {} is not in the comment", problem.range)
            }
        }
    }
}

impl std::error::Error for BuildError {}

impl DocBuilder {
    /// A builder for the tree of the comment at `range` in `text`.
    pub fn new(text: Arc<SourceText>, range: TextRange) -> Self {
        let is_in_the_text = text.as_str().get(range.to_usize()).is_some();
        Self {
            text,
            range,
            covered: range.start(),
            piece_starts: Vec::new(),
            piece_kinds: Vec::new(),
            nodes: Vec::new(),
            open: Vec::new(),
            problems: Vec::new(),
            error: (!is_in_the_text).then_some(BuildError::NotInTheText(range)),
        }
    }

    /// Opens a node. What is added up to the [`finish_node`](Self::finish_node) that closes it is
    /// inside it.
    pub fn start_node(&mut self, kind: NodeKind) {
        self.step(|builder| {
            let parent = builder.open.last().copied();
            let is_root = builder.nodes.is_empty();
            if is_root != (kind == NodeKind::Comment) || is_root != parent.is_none() {
                return Err(BuildError::NotOneRoot);
            }
            let id = number(builder.nodes.len())?;
            let first_piece = number(builder.piece_kinds.len())?;
            builder.nodes.push(Node {
                kind,
                parent: parent.unwrap_or_default(),
                first_piece,
                // Both ends are set when it is closed.
                piece_end: first_piece,
                subtree_end: id,
            });
            builder.open.push(id);
            Ok(())
        });
    }

    /// Adds the next piece to the innermost open node.
    pub fn piece(&mut self, kind: PieceKind, range: TextRange) {
        self.step(|builder| {
            if builder.open.is_empty() {
                return Err(BuildError::NoOpenNode);
            }
            if range.start() != builder.covered
                || range.is_empty()
                || range.end() > builder.range.end()
                || builder.text.as_str().get(range.to_usize()).is_none()
            {
                return Err(BuildError::WrongPiece(range));
            }
            builder.covered = range.end();
            builder.piece_starts.push(range.start().get());
            builder.piece_kinds.push(kind);
            Ok(())
        });
    }

    /// Closes the innermost open node.
    pub fn finish_node(&mut self) {
        self.step(|builder| {
            let id = builder.open.pop().ok_or(BuildError::NoOpenNode)?;
            let piece_end = number(builder.piece_kinds.len())?;
            let subtree_end = number(builder.nodes.len())?;
            let node = builder
                .nodes
                .get_mut(id as usize)
                .ok_or(BuildError::NoOpenNode)?;
            if node.first_piece == piece_end {
                return Err(BuildError::EmptyNode(node.kind));
            }
            node.piece_end = piece_end;
            node.subtree_end = subtree_end;
            Ok(())
        });
    }

    /// Adds a problem of the comment.
    pub fn problem(&mut self, problem: DocProblem) {
        self.step(|builder| {
            if problem.range.start() < builder.range.start()
                || problem.range.end() > builder.range.end()
            {
                return Err(BuildError::ProblemOutside(problem));
            }
            builder.problems.push(problem);
            Ok(())
        });
    }

    /// The tree.
    ///
    /// # Errors
    ///
    /// Gives the first thing that was wrong with a call, or what is missing at the end: a node is
    /// still open, there is no root, or the pieces do not reach the end of the comment.
    pub fn finish(mut self) -> Result<DocComment, BuildError> {
        if let Some(error) = self.error {
            return Err(error);
        }
        if !self.open.is_empty() {
            return Err(BuildError::UnfinishedNodes(self.open.len()));
        }
        if self.nodes.is_empty() {
            return Err(BuildError::NotOneRoot);
        }
        if self.covered != self.range.end() {
            return Err(BuildError::NotCovered(self.covered));
        }
        self.piece_starts.shrink_to_fit();
        self.piece_kinds.shrink_to_fit();
        self.nodes.shrink_to_fit();
        Ok(DocComment {
            text: self.text,
            range: self.range,
            piece_starts: self.piece_starts,
            piece_kinds: self.piece_kinds,
            nodes: self.nodes,
            problems: self.problems,
        })
    }

    /// Does what one call asks for, unless a call before it was wrong.
    fn step(&mut self, call: impl FnOnce(&mut Self) -> Result<(), BuildError>) {
        if self.error.is_none() {
            self.error = call(self).err();
        }
    }
}

/// An index as the number that a tree keeps.
fn number(index: usize) -> Result<u32, BuildError> {
    u32::try_from(index).map_err(|_| BuildError::TooLarge)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn an_index_that_does_not_fit_in_a_u32_is_refused() {
        let largest = usize::try_from(u32::MAX).unwrap();
        assert_eq!(number(largest), Ok(u32::MAX));
        assert_eq!(number(largest + 1), Err(BuildError::TooLarge));
    }
}
