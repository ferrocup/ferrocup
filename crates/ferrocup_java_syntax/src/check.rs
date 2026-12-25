//! The check of a whole tree, for tests and fuzz targets. It reads a finished tree from the outside,
//! and shares nothing with the builder.

use std::fmt;

use ferrocup_java_lexer::name_text;

use crate::tree::Node;
use crate::{
    NodeId, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, TokenId, WalkEvent,
};

/// A promise of a tree that one breaks. It is always a mistake in Ferrocup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrokenTree {
    /// The texts of the tokens, joined, are not the text of the file, or this token is empty and is
    /// not the end of the file.
    Text(TokenId),
    /// This token has the kind of a node, that of a contextual keyword that it does not spell, or one
    /// that the rule of the node around it does not name.
    TokenKind(TokenId),
    /// The root is not one compilation unit that holds every token and every node.
    Root,
    /// This node has the kind of a token, or is in one whose rule does not name its kind.
    NodeKind(NodeId),
    /// This node is not numbered in pre-order: one inside it has a number outside its run, or has
    /// another parent.
    Order(NodeId),
    /// This node is empty, reaches outside the node around it, overlaps the node before it, holds the
    /// end of the file and is not the root, or starts or ends inside a `non-sealed`.
    Range(NodeId),
    /// This node starts or ends with a skipped token.
    SkippedEdge(NodeId),
    /// This node holds a mark of an error that the node around it does not have, or an error with no
    /// mark.
    ErrorMark(NodeId),
    /// This token is not in the node that says it holds it.
    Holder(TokenId),
}

impl fmt::Display for BrokenTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(TokenId(id)) => write!(f, "token {id} does not go on with the text"),
            Self::TokenKind(TokenId(id)) => write!(f, "token {id} cannot have its kind"),
            Self::Root => f.write_str("the root is not one compilation unit around everything"),
            Self::NodeKind(NodeId(id)) => write!(f, "node {id} cannot have its kind there"),
            Self::Order(NodeId(id)) => write!(f, "node {id} is not in pre-order"),
            Self::Range(NodeId(id)) => write!(f, "node {id} is empty or in the wrong place"),
            Self::SkippedEdge(NodeId(id)) => {
                write!(f, "node {id} starts or ends with a skipped token")
            }
            Self::ErrorMark(NodeId(id)) => write!(f, "node {id} has the wrong mark of an error"),
            Self::Holder(TokenId(id)) => write!(f, "token {id} is not in the node that holds it"),
        }
    }
}

impl std::error::Error for BrokenTree {}

/// Checks all that a tree promises. Its work grows with the size of the tree, and with the depth of
/// each token and each node, so a tree that is only deep takes quadratic work.
///
/// - Joining the texts of the tokens gives the text. Only the last token is empty, and it is the end
///   of the file.
/// - The root is the first node, a compilation unit, and holds every token and every node.
/// - The nodes are in pre-order, their ranges nest, and none is empty.
/// - A node other than the root starts and ends on a token that is not skipped.
/// - A token has a kind of the lexer's, or that of a contextual keyword that it spells.
/// - The three tokens of a `non-sealed` are in one node.
/// - A node or a token is of a kind that the rule of the node around it names. An error node holds any
///   but the root and the end of the file.
/// - A node that holds an error is marked, and so is every node around it.
/// - The ways to walk a tree agree with one another.
///
/// Whether the tokens are the ones the lexer gives is not checked here, because a tree does not keep
/// what the lexer gave.
///
/// # Errors
///
/// Gives the first promise that is broken.
pub fn check(tree: &SyntaxTree) -> Result<(), BrokenTree> {
    check_tokens(tree)?;
    check_nodes(tree)?;
    check_walks(tree)
}

fn check_tokens(tree: &SyntaxTree) -> Result<(), BrokenTree> {
    let mut rest = tree.text().as_str();
    // How many tokens of a `non-sealed` the last ones are.
    let mut non_sealed = 0;
    for index in 0..tree.token_count() {
        let Some(token) = tree.token(TokenId(index)) else {
            return Err(BrokenTree::Root);
        };
        let is_last = index + 1 == tree.token_count();
        let is_end = token.kind() == SyntaxKind::Eof;
        match rest.strip_prefix(token.text()) {
            Some(after) if is_end == is_last && token.text().is_empty() == is_last => rest = after,
            _ => return Err(BrokenTree::Text(token.id())),
        }

        let spelled = if token.kind() == SyntaxKind::NonSealedKw {
            let part = ["non", "-", "sealed"].get(non_sealed);
            non_sealed += 1;
            part.copied()
        } else if matches!(non_sealed, 0 | 3) {
            non_sealed = 0;
            token.kind().fixed_text()
        } else {
            None
        };
        let is_name = token.kind().is_contextual_keyword();
        if token.kind().is_node() || is_name && spelled.is_none_or(|word| !spells(token, word)) {
            return Err(BrokenTree::TokenKind(token.id()));
        }
        if !matches!(non_sealed, 0 | 3) && token.kind() != SyntaxKind::NonSealedKw {
            return Err(BrokenTree::TokenKind(token.id()));
        }
    }
    if rest.is_empty() {
        Ok(())
    } else {
        Err(BrokenTree::Root)
    }
}

/// Whether the text of a token spells a word, once its Unicode escapes are translated and the
/// characters that a name ignores are left out.
fn spells(token: SyntaxToken<'_>, word: &str) -> bool {
    name_text(token.text(), token.tree().version()) == word
}

/// A node that is open while the nodes are read in order.
struct Open {
    id: NodeId,
    node: Node,
    /// One past the last token of the child before.
    children_end: TokenId,
}

fn check_nodes(tree: &SyntaxTree) -> Result<(), BrokenTree> {
    let nodes = tree.raw_nodes();
    let Some(root) = nodes.first() else {
        return Err(BrokenTree::Root);
    };
    if root.kind != SyntaxKind::CompilationUnit
        || root.parent != NodeId::ROOT
        || root.first_token != TokenId(0)
        || root.token_end != TokenId(tree.token_count())
        || root.subtree_end.index() != nodes.len()
    {
        return Err(BrokenTree::Root);
    }
    let mut open: Vec<Open> = Vec::new();
    for (id, &node) in (0..).map(NodeId).zip(nodes) {
        while open.last().is_some_and(|last| last.node.subtree_end <= id) {
            open.pop();
        }
        if node.subtree_end <= id {
            return Err(BrokenTree::Order(id));
        }
        if let Some(parent) = open.last_mut() {
            if node.parent != parent.id || node.subtree_end > parent.node.subtree_end {
                return Err(BrokenTree::Order(id));
            }
            if node.first_token >= node.token_end
                || node.first_token < parent.children_end
                || node.token_end > parent.node.token_end
            {
                return Err(BrokenTree::Range(id));
            }
            parent.children_end = node.token_end;
            if !node.kind.is_node()
                || node.kind == SyntaxKind::CompilationUnit
                || !(node.kind == SyntaxKind::Error || parent.node.kind.may_hold(node.kind))
            {
                return Err(BrokenTree::NodeKind(id));
            }
            let last = TokenId(node.token_end.0 - 1);
            let is_split = |edge, word| {
                tree.token_kind(edge) == SyntaxKind::NonSealedKw
                    && tree.token(edge).is_none_or(|token| !spells(token, word))
            };
            if tree.token_kind(last) == SyntaxKind::Eof
                || is_split(node.first_token, "non")
                || is_split(last, "sealed")
            {
                return Err(BrokenTree::Range(id));
            }
            if tree.token_kind(node.first_token).is_skipped() || tree.token_kind(last).is_skipped()
            {
                return Err(BrokenTree::SkippedEdge(id));
            }
            if node.holds_error() && !parent.node.holds_error()
                || node.kind == SyntaxKind::Error && !node.holds_error()
            {
                return Err(BrokenTree::ErrorMark(id));
            }
        }
        open.push(Open {
            id,
            node,
            children_end: node.first_token,
        });
    }
    Ok(())
}

/// Checks that each way to walk a tree gives what its arrays say. The arrays are right by now.
fn check_walks(tree: &SyntaxTree) -> Result<(), BrokenTree> {
    let mut entered = tree.nodes();
    let mut open = Vec::new();
    let mut held = 0;
    for event in tree.root().walk() {
        match event {
            WalkEvent::Enter(node) => {
                if entered.next() != Some(node) || node.parent() != open.last().copied() {
                    return Err(BrokenTree::Order(node.id()));
                }
                open.push(node);
                held += check_children(node)?;
            }
            WalkEvent::Leave(node) => {
                if open.pop() != Some(node) {
                    return Err(BrokenTree::Order(node.id()));
                }
            }
        }
    }
    // Each token is a child of one node, and of no more.
    if !open.is_empty() || entered.next().is_some() || held != tree.tokens().len() {
        return Err(BrokenTree::Root);
    }
    Ok(())
}

/// Checks the children of one node, and counts the tokens among them.
fn check_children(node: SyntaxNode<'_>) -> Result<usize, BrokenTree> {
    let tree = node.tree();
    let covering = tree.covering_node(node.range());
    if covering.is_none_or(|covering| covering.range() != node.range() || !node.contains(covering))
    {
        return Err(BrokenTree::Range(node.id()));
    }
    let mut held = 0;
    let mut end = node.range().start();
    let mut children = node.children();
    let mut sibling = node.first_child();
    for child in node.children_with_tokens() {
        match child {
            SyntaxElement::Node(child) => {
                if child.parent() != Some(node)
                    || children.next() != Some(child)
                    || sibling != Some(child)
                    || child.range().start() != end
                {
                    return Err(BrokenTree::Order(child.id()));
                }
                sibling = child.next_sibling();
            }
            SyntaxElement::Token(token) => {
                held += 1;
                if token.parent() != node
                    || token.range().start() != end
                    || tree.token_at(token.range().start()) != Some(token)
                {
                    return Err(BrokenTree::Holder(token.id()));
                }
                if !token.kind().is_skipped() && !node.kind().may_hold(token.kind()) {
                    return Err(BrokenTree::TokenKind(token.id()));
                }
                if token.kind() == SyntaxKind::ErrorToken && !node.holds_error() {
                    return Err(BrokenTree::ErrorMark(node.id()));
                }
            }
        }
        end = child.range().end();
    }
    if end != node.range().end() || children.next().is_some() || sibling.is_some() {
        return Err(BrokenTree::Range(node.id()));
    }
    Ok(held)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ferrocup_java_version::JavaVersion;
    use ferrocup_text::SourceText;

    use super::*;
    use crate::builder::Checked;
    use SyntaxKind::{
        ClassKw, CompilationUnit, Eof, Error, ErrorToken, Identifier, NonSealedKw, RecordKw,
        Whitespace,
    };

    /// A node of a tree made by hand: its kind, its flags, its parent, its tokens, and its end.
    type Row = (SyntaxKind, u16, u32, u32, u32, u32);

    /// What the check says of the tree of ` a b c` with these tokens and nodes.
    fn checked(tokens: &[(u32, SyntaxKind)], nodes: &[Row]) -> Result<(), BrokenTree> {
        checked_text(" a b c", tokens, nodes)
    }

    fn checked_text(
        text: &str,
        tokens: &[(u32, SyntaxKind)],
        nodes: &[Row],
    ) -> Result<(), BrokenTree> {
        check(&SyntaxTree::new(Checked {
            text: Arc::new(SourceText::from_string(text.to_owned()).unwrap()),
            version: JavaVersion::NEWEST,
            token_starts: tokens.iter().map(|&(start, _)| start).collect(),
            token_kinds: tokens.iter().map(|&(_, kind)| kind).collect(),
            nodes: nodes
                .iter()
                .map(|&(kind, flags, parent, first, end, subtree_end)| Node {
                    kind,
                    flags,
                    parent: NodeId(parent),
                    first_token: TokenId(first),
                    token_end: TokenId(end),
                    subtree_end: NodeId(subtree_end),
                })
                .collect(),
        }))
    }

    const TOKENS: [(u32, SyntaxKind); 7] = [
        (0, Whitespace),
        (1, Identifier),
        (2, Whitespace),
        (3, Identifier),
        (4, Whitespace),
        (5, Identifier),
        (6, Eof),
    ];
    const ROOT: Row = (CompilationUnit, 1, 0, 0, 7, 4);
    const NODES: [Row; 4] = [
        ROOT,
        (Error, 1, 0, 1, 4, 3),
        (Error, 1, 1, 1, 2, 3),
        (Error, 1, 0, 5, 6, 4),
    ];

    #[test]
    fn a_right_tree_passes() {
        assert_eq!(checked(&TOKENS, &NODES), Ok(()));
        assert_eq!(
            checked_text("", &[(0, Eof)], &[(CompilationUnit, 0, 0, 0, 1, 1)]),
            Ok(())
        );
    }

    #[test]
    fn each_wrong_token_is_found() {
        for (token, wrong, broken) in [
            (0, (1, Whitespace), BrokenTree::Text(TokenId(0))),
            (1, (0, Identifier), BrokenTree::Text(TokenId(0))),
            (2, (1, Whitespace), BrokenTree::Text(TokenId(1))),
            (2, (8, Whitespace), BrokenTree::Text(TokenId(1))),
            (3, (3, Eof), BrokenTree::Text(TokenId(3))),
            (6, (6, Identifier), BrokenTree::Text(TokenId(6))),
            (6, (5, Eof), BrokenTree::Text(TokenId(5))),
            (1, (1, Error), BrokenTree::TokenKind(TokenId(1))),
            (1, (1, RecordKw), BrokenTree::TokenKind(TokenId(1))),
            (1, (1, NonSealedKw), BrokenTree::TokenKind(TokenId(1))),
        ] {
            let mut tokens = TOKENS;
            tokens[token] = wrong;
            assert_eq!(checked(&tokens, &NODES), Err(broken), "{wrong:?}");
        }
        assert_eq!(checked(&[], &NODES), Err(BrokenTree::Root));
        assert_eq!(
            checked(&TOKENS[..4], &NODES),
            Err(BrokenTree::Text(TokenId(3)))
        );
    }

    #[test]
    fn non_sealed_is_three_tokens_that_spell_it() {
        let whole = |text: &str, starts: &[u32], kinds: &[SyntaxKind]| {
            let end = u32::try_from(starts.len()).unwrap();
            let tokens: Vec<_> = starts.iter().copied().zip(kinds.iter().copied()).collect();
            let nodes = [
                (CompilationUnit, 1, 0, 0, end, 2),
                (Error, 1, 0, 0, end - 1, 2),
            ];
            checked_text(text, &tokens, &nodes)
        };
        let part = NonSealedKw;
        let kinds = [part, part, part, Eof];
        assert_eq!(whole("non-sealed", &[0, 3, 4, 10], &kinds), Ok(()));
        for (text, starts, kinds, wrong) in [
            ("non+sealed", &[0, 3, 4, 10][..], &kinds[..], 1),
            (
                "non-sealed",
                &[0, 3, 4, 10],
                &[part, part, Identifier, Eof],
                2,
            ),
            ("non-", &[0, 3, 4], &[part, part, Eof], 2),
            (
                "non-sealed-",
                &[0, 3, 4, 10, 11],
                &[part, part, part, part, Eof],
                3,
            ),
        ] {
            assert_eq!(
                whole(text, starts, kinds),
                Err(BrokenTree::TokenKind(TokenId(wrong))),
                "{text}"
            );
        }
    }

    #[test]
    fn a_node_inside_a_non_sealed_is_found() {
        let part = NonSealedKw;
        let tokens = [(0, part), (3, part), (4, part), (10, Eof)];
        for (first, end) in [(0, 1), (0, 2), (1, 2), (1, 3), (2, 3)] {
            let nodes = [
                (CompilationUnit, 1, 0, 0, 4, 3),
                (Error, 1, 0, 0, 3, 3),
                (Error, 1, 1, first, end, 3),
            ];
            assert_eq!(
                checked_text("non-sealed", &tokens, &nodes),
                Err(BrokenTree::Range(NodeId(2)))
            );
        }
    }

    #[test]
    fn a_token_that_the_rule_does_not_name_is_found() {
        assert_eq!(
            checked_text(
                "class",
                &[(0, ClassKw), (5, Eof)],
                &[(CompilationUnit, 0, 0, 0, 2, 1)]
            ),
            Err(BrokenTree::TokenKind(TokenId(0)))
        );
    }

    #[test]
    fn each_wrong_node_is_found() {
        let [_, outer, inner, last] = [0, 1, 2, 3].map(NodeId);
        for (node, wrong, broken) in [
            (0, (Error, 1, 0, 0, 7, 4), BrokenTree::Root),
            (0, (CompilationUnit, 1, 1, 0, 7, 4), BrokenTree::Root),
            (0, (CompilationUnit, 1, 0, 1, 7, 4), BrokenTree::Root),
            (0, (CompilationUnit, 1, 0, 0, 6, 4), BrokenTree::Root),
            (0, (CompilationUnit, 1, 0, 0, 7, 3), BrokenTree::Root),
            (
                0,
                (CompilationUnit, 0, 0, 0, 7, 4),
                BrokenTree::ErrorMark(outer),
            ),
            (1, (Error, 1, 0, 1, 4, 1), BrokenTree::Order(outer)),
            (1, (Error, 1, 0, 1, 4, 2), BrokenTree::Order(inner)),
            (1, (Error, 1, 0, 1, 4, 5), BrokenTree::Order(outer)),
            (2, (Error, 1, 0, 1, 2, 3), BrokenTree::Order(inner)),
            (1, (Error, 0, 0, 1, 4, 3), BrokenTree::ErrorMark(outer)),
            (1, (Error, 1, 0, 1, 3, 3), BrokenTree::SkippedEdge(outer)),
            (1, (Error, 1, 0, 0, 4, 3), BrokenTree::SkippedEdge(outer)),
            (1, (ClassKw, 1, 0, 1, 4, 3), BrokenTree::NodeKind(outer)),
            (
                1,
                (CompilationUnit, 1, 0, 1, 4, 3),
                BrokenTree::NodeKind(outer),
            ),
            (2, (Error, 1, 1, 1, 1, 3), BrokenTree::Range(inner)),
            (2, (Error, 1, 1, 1, 5, 3), BrokenTree::Range(inner)),
            (2, (Error, 1, 1, 0, 2, 3), BrokenTree::Range(inner)),
            (3, (Error, 1, 0, 3, 6, 4), BrokenTree::Range(last)),
            // Only the root holds the end of the file.
            (3, (Error, 1, 0, 5, 7, 4), BrokenTree::Range(last)),
        ] {
            let mut nodes = NODES;
            nodes[node] = wrong;
            assert_eq!(checked(&TOKENS, &nodes), Err(broken), "{node}: {wrong:?}");
        }
        assert_eq!(checked(&TOKENS, &[]), Err(BrokenTree::Root));
    }

    #[test]
    fn a_token_that_the_lexer_could_not_read_marks_its_node() {
        let tokens = [(0, ErrorToken), (1, Eof)];
        for (flags, expected) in [(0, Err(BrokenTree::ErrorMark(NodeId::ROOT))), (1, Ok(()))] {
            let nodes = [(CompilationUnit, flags, 0, 0, 2, 1)];
            assert_eq!(checked_text("#", &tokens, &nodes), expected);
        }
    }
}
