//! The check of what is said of the comments of a tree, for tests and fuzz targets. It reads the rules
//! of `docs/design/comments.md` one comment at a time, and shares nothing with the pass that places
//! them.

use std::fmt;
use std::iter::successors;

use ferrocup_java_version::JavaVersion;

use crate::{
    Comment, CommentMap, Element, NodeId, Placement, SyntaxElement, SyntaxKind, SyntaxNode,
    SyntaxToken, SyntaxTree, TokenId, doc_comment, doc_comments,
};

/// Something that is said wrongly of a comment. It is always a mistake in Ferrocup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MisplacedComment {
    /// The map does not have this comment in its place, or has something else there.
    Missing(TokenId),
    /// The map places this comment wrongly, or counts the lines around it wrongly.
    Placement(TokenId),
    /// The map does not find this comment by what it belongs to.
    Lookup(TokenId),
    /// The documentation comment of this declaration is not the last of the tree's before it, or does
    /// not lead what starts where the declaration does.
    Documentation(NodeId),
}

impl fmt::Display for MisplacedComment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(TokenId(id)) => write!(f, "token {id} is not in its place in the map"),
            Self::Placement(TokenId(id)) => write!(f, "the comment at token {id} is misplaced"),
            Self::Lookup(TokenId(id)) => write!(f, "the comment at token {id} is not found"),
            Self::Documentation(NodeId(id)) => {
                write!(f, "node {id} has a wrong documentation comment")
            }
        }
    }
}

impl std::error::Error for MisplacedComment {}

/// Checks a tree's map of comments and its documentation comments against the rules. The tree is one
/// that [`check`](crate::check) finds right. The work grows with the size of the tree, with the depth
/// of each comment, and with the square of how many comments are side by side.
///
/// - Each comment token is in the map once, in the order of the file.
/// - Each has the placement, the element and the counts that the rules give it.
/// - The map finds each by its token, and by what it belongs to.
/// - The documentation comment that a declaration has is one of the tree's, no other of those is between
///   the two, and each of its tokens leads the outermost node that starts where the declaration does.
///
/// It does not check that a declaration without a documentation comment should have none.
///
/// # Errors
///
/// Gives the first thing that is wrong.
pub fn check_comments(tree: &SyntaxTree) -> Result<(), MisplacedComment> {
    let map = CommentMap::new(tree);
    let mut found = map.comments().iter();
    let mut previous = None;
    for token in tree.tokens().filter(|token| token.kind().is_comment()) {
        let missing = MisplacedComment::Missing(token.id());
        let comment = found.next().ok_or(missing)?;
        if comment.token != token.id() || map.get(token.id()) != Some(comment) {
            return Err(missing);
        }
        if expected(token, previous) != Some(*comment) {
            return Err(MisplacedComment::Placement(token.id()));
        }
        let group = match (comment.placement, comment.element) {
            (Placement::Leading, element) => map.leading(element),
            (Placement::Trailing, element) => map.trailing(element),
            (Placement::Dangling, Element::Node(node)) => map.dangling(node),
            (Placement::Dangling, Element::Token(_)) => &[],
        };
        if group.iter().filter(|other| *other == comment).count() != 1
            || !group.is_sorted_by_key(|other| other.token)
            || group.iter().any(|other| {
                (other.placement, other.element) != (comment.placement, comment.element)
            })
        {
            return Err(MisplacedComment::Lookup(token.id()));
        }
        previous = Some(comment);
    }
    if let Some(comment) = found.next() {
        return Err(MisplacedComment::Missing(comment.token));
    }
    check_documentation(tree, &map)
}

fn check_documentation(tree: &SyntaxTree, map: &CommentMap) -> Result<(), MisplacedComment> {
    let all = doc_comments(tree);
    for node in tree.nodes() {
        let Some(comment) = doc_comment(node.id(), tree) else {
            continue;
        };
        // The last one that starts before the declaration.
        let end = all.partition_point(|other| other.first() < node.first_token().id());
        let last = end.checked_sub(1).and_then(|last| all.get(last));
        let first = node.first_token();
        let outermost = successors(Some(node), |node| node.parent())
            .take_while(|node| node.first_token() == first && node.id() != NodeId::ROOT)
            .last();
        let leads = |token: SyntaxToken<'_>| {
            map.get(token.id()).is_some_and(|comment| {
                comment.placement == Placement::Leading
                    && Some(comment.element) == outermost.map(Element::from)
            })
        };
        if last != Some(&comment) || !comment.tokens(tree).all(leads) {
            return Err(MisplacedComment::Documentation(node.id()));
        }
    }
    Ok(())
}

/// What the rules say of a comment, given what they say of the comment before it.
fn expected(token: SyntaxToken<'_>, previous: Option<&Comment>) -> Option<Comment> {
    use SyntaxKind::{Eof, LBrace, LBracket, LParen, RBrace, RBracket, RParen};

    let enclosing = token.parent();
    let before = successors(token.previous(), |token| token.previous());
    let after = successors(token.next(), |token| token.next());
    let preceding = before.clone().find(|token| !token.is_skipped());
    let following = after.clone().find(|token| !token.is_skipped())?;
    let last = preceding.and_then(|token| element_of(enclosing, token));
    let next = element_of(enclosing, following)?;
    // A node that ends in an opening bracket, as one with an error can, is no edge.
    let precedes = match last {
        Some(Element::Token(_)) => {
            !preceding.is_some_and(|token| matches!(token.kind(), LParen | LBracket | LBrace))
        }
        last => last.is_some(),
    };
    let follows = matches!(next, Element::Node(_))
        || !matches!(following.kind(), RParen | RBracket | RBrace | Eof);

    let text = token.tree().text().as_str();
    let has_break = |start: SyntaxToken<'_>, end: SyntaxToken<'_>| {
        let between = start.range().end().to_usize()..end.range().start().to_usize();
        text.get(between)
            .is_some_and(|between| between.contains(['\n', '\r']))
    };
    let (is_line, is_documentation) = match token.kind() {
        SyntaxKind::LineComment => (true, false),
        SyntaxKind::DocLineComment => (true, token.tree().version() >= JavaVersion::JAVA_23),
        kind => (false, kind == SyntaxKind::DocComment),
    };
    let after_one_that_leads = previous.is_some_and(|previous| {
        previous.placement == Placement::Leading && previous.element == next
    });
    let is_beside = preceding.is_some_and(|preceding| {
        !has_break(preceding, token)
            && !is_documentation
            && !after_one_that_leads
            && (is_line || has_break(token, following) || !follows)
    });
    let (placement, element) = if !precedes && !follows {
        (Placement::Dangling, enclosing.into())
    } else if follows && !is_beside {
        (Placement::Leading, next)
    } else {
        (Placement::Trailing, last?)
    };
    let (line_breaks_before, escaped_terminators_before) = terminators(before);
    let (line_breaks_after, escaped_terminators_after) = terminators(after);
    Some(Comment {
        token: token.id(),
        placement,
        element,
        enclosing: enclosing.id(),
        line_breaks_before,
        line_breaks_after,
        escaped_terminators_before,
        escaped_terminators_after,
    })
}

/// The element of a node that a token is, or is in.
fn element_of(enclosing: SyntaxNode<'_>, token: SyntaxToken<'_>) -> Option<Element> {
    let mut element = SyntaxElement::Token(token);
    let mut around = token.parent();
    while around != enclosing {
        element = SyntaxElement::Node(around);
        around = around.parent()?;
    }
    Some(element.into())
}

/// The line breaks and the escaped line terminators up to the first token that is not whitespace.
fn terminators<'t>(tokens: impl Iterator<Item = SyntaxToken<'t>>) -> (u32, u32) {
    let mut counts = (0, 0);
    for token in tokens {
        match token.kind() {
            SyntaxKind::Whitespace => {}
            SyntaxKind::LineTerminator if token.text().contains(['\n', '\r']) => counts.0 += 1,
            SyntaxKind::LineTerminator => counts.1 += 1,
            _ => break,
        }
    }
    counts
}
