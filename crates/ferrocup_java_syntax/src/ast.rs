//! Typed views of the nodes, which name each child by its role.
//!
//! A view is a [`SyntaxNode`] whose kind has been checked. It costs nothing to make, and
//! [`TypedNode::syntax`] gives the node back. An accessor looks at the node's own children and
//! tokens for the ones of its role. It gives `None`, or nothing, when the parser left them out, and
//! never another role's in their place, so long as the tokens that keep the two apart are there.
//!
//! The views are generated from the grammar description. [`JoinedTokens`] is written by hand.

use std::iter::FusedIterator;
use std::marker::PhantomData;
use std::ops::Range;

use ferrocup_java_lexer::name_text;
use ferrocup_text::TextRange;

use crate::{
    Children, ChildrenWithTokens, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, TokenId,
    TokenSet,
};

pub use crate::generated::views::*;

/// A view of a node of one kind, or of one of several.
pub trait TypedNode<'t>: Copy {
    /// Whether a node of this kind has this view.
    fn can_cast(kind: SyntaxKind) -> bool;

    /// The view of a node, or `None` when the node is of another kind.
    fn cast(node: SyntaxNode<'t>) -> Option<Self>;

    /// The node.
    fn syntax(self) -> SyntaxNode<'t>;
}

/// A token that a node holds itself, which keeps two roles apart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Anchor {
    pub(crate) kinds: TokenSet,
    /// How many tokens of those kinds the node holds before it.
    pub(crate) nth: usize,
}

/// The child nodes that have a view, after one token and before the first of some others. There is
/// none when the token to look after is missing. When none of those to look before is there, the rest
/// of the node is looked at.
pub(crate) fn nodes<'t, V: TypedNode<'t>>(
    node: SyntaxNode<'t>,
    after: Option<Anchor>,
    before: &[Anchor],
) -> TypedNodes<'t, V> {
    TypedNodes {
        children: node.children(),
        between: between(node, after, before),
        view: PhantomData,
    }
}

/// The tokens of some kinds that a node holds itself, after one token and before the first of some
/// others.
pub(crate) fn tokens<'t>(
    node: SyntaxNode<'t>,
    kinds: TokenSet,
    after: Option<Anchor>,
    before: &[Anchor],
) -> TypedTokens<'t> {
    TypedTokens {
        children: node.children_with_tokens(),
        kinds,
        between: between(node, after, before),
    }
}

/// The tokens to look between, the end not included.
fn between(node: SyntaxNode<'_>, after: Option<Anchor>, before: &[Anchor]) -> Range<TokenId> {
    let find = |anchor: Anchor| {
        node.children_with_tokens()
            .filter_map(SyntaxElement::token)
            .filter(|token| anchor.kinds.contains(token.kind()))
            .nth(anchor.nth)
            .map(SyntaxToken::id)
    };
    let end = TokenId(node.last_token().id().0 + 1);
    let start = match after {
        None => node.first_token().id(),
        Some(anchor) => find(anchor).map_or(end, |token| TokenId(token.0 + 1)),
    };
    let first = before.iter().copied().filter_map(find).min();
    start..first.unwrap_or(end)
}

/// The child nodes of one role, in the order of the file.
#[derive(Clone)]
pub struct TypedNodes<'t, V> {
    children: Children<'t>,
    between: Range<TokenId>,
    view: PhantomData<V>,
}

impl<'t, V: TypedNode<'t>> Iterator for TypedNodes<'t, V> {
    type Item = V;

    fn next(&mut self) -> Option<V> {
        let between = &self.between;
        self.children
            .by_ref()
            .filter(|child| between.contains(&child.first_token().id()))
            .find_map(V::cast)
    }
}

impl<'t, V: TypedNode<'t>> FusedIterator for TypedNodes<'t, V> {}

/// The tokens of one role, in the order of the file.
#[derive(Clone)]
pub struct TypedTokens<'t> {
    children: ChildrenWithTokens<'t>,
    kinds: TokenSet,
    between: Range<TokenId>,
}

impl<'t> Iterator for TypedTokens<'t> {
    type Item = SyntaxToken<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        let (kinds, between) = (self.kinds, &self.between);
        self.children
            .by_ref()
            .filter_map(SyntaxElement::token)
            .find(|token| kinds.contains(token.kind()) && between.contains(&token.id()))
    }
}

impl FusedIterator for TypedTokens<'_> {}

/// An operator or a modifier that the lexer gives as more than one token, or any one token.
///
/// `>>`, `>>>`, `>>=` and `>>>=` are operators (JLS 3.12) whose first tokens are each a `>`, because
/// only the parser knows whether a `>` closes type arguments. `non-sealed` is a keyword (JLS 3.9) of
/// three tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoinedTokens<'t> {
    first: SyntaxToken<'t>,
    last: SyntaxToken<'t>,
}

impl<'t> JoinedTokens<'t> {
    /// The operator or the modifier that starts with a token: the longest there is, of tokens with
    /// nothing between them that one node holds itself. For any other token, one from the middle of
    /// a `non-sealed` included, it is the token alone.
    pub fn starting_at(first: SyntaxToken<'t>) -> Self {
        let holder = first.parent();
        let next = |token: SyntaxToken<'t>| token.next().filter(|next| next.parent() == holder);
        let is_non = name_text(first.text(), first.tree().version()) == "non";
        let mut last = first;
        match first.kind() {
            SyntaxKind::Gt => {
                let mut count = 1;
                while let Some(token) = next(last) {
                    match token.kind() {
                        SyntaxKind::Gt if count < 3 => count += 1,
                        // It ends the operator, which has at most three `>`.
                        SyntaxKind::GtEq if count < 3 => {
                            last = token;
                            break;
                        }
                        _ => break,
                    }
                    last = token;
                }
            }
            SyntaxKind::NonSealedKw if is_non => {
                while let Some(token) =
                    next(last).filter(|token| token.kind() == SyntaxKind::NonSealedKw)
                {
                    last = token;
                }
            }
            _ => {}
        }
        Self { first, last }
    }

    /// Its first token.
    pub fn first(self) -> SyntaxToken<'t> {
        self.first
    }

    /// Its last token, which is the first when it is one token.
    pub fn last(self) -> SyntaxToken<'t> {
        self.last
    }

    /// The range of all of it.
    pub fn range(self) -> TextRange {
        self.first
            .tree()
            .range_between(self.first.id(), TokenId(self.last.id().0 + 1))
    }

    /// Its text as it is written.
    pub fn text(self) -> &'t str {
        self.first.tree().text_of(self.range())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ferrocup_java_lexer::lex;
    use ferrocup_java_version::JavaVersion;
    use ferrocup_text::SourceText;

    use super::*;
    use crate::{SyntaxTree, TreeBuilder};

    /// A tree of an error node that holds the tokens of a text, with a [`Name`] around each
    /// identifier.
    fn tree(text: &str) -> SyntaxTree {
        let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
        let version = JavaVersion::NEWEST;
        let lexed = lex(&text, version);
        let kinds: Vec<_> = lexed
            .tokens
            .iter()
            .map(|token| SyntaxKind::from_token_kind(token.kind))
            .collect();
        let mut builder = TreeBuilder::new(text, lexed, version);
        builder.start_node(SyntaxKind::CompilationUnit);
        builder.start_node(SyntaxKind::Error);
        for kind in kinds {
            match kind {
                SyntaxKind::Identifier => {
                    builder.start_node(SyntaxKind::Name);
                    builder.token(kind);
                    builder.finish_node();
                }
                SyntaxKind::Eof => builder.finish_node(),
                kind if kind.is_skipped() => {}
                kind => builder.token(kind),
            }
        }
        builder.token(SyntaxKind::Eof);
        builder.finish_node();
        builder.finish().unwrap()
    }

    /// The names that three roles find, as those of `first ? second : third` look.
    fn roles(text: &str) -> [Vec<String>; 3] {
        let tree = tree(text);
        let node = tree.root().first_child().unwrap();
        let anchor = |kind| Anchor {
            kinds: TokenSet::new(&[kind]),
            nth: 0,
        };
        let (question, colon) = (anchor(SyntaxKind::Question), anchor(SyntaxKind::Colon));
        [
            (None, &[question, colon][..]),
            (Some(question), &[colon]),
            (Some(colon), &[]),
        ]
        .map(|(after, before)| {
            nodes::<Name<'_>>(node, after, before)
                .map(|name| name.syntax().text().to_owned())
                .collect()
        })
    }

    #[test]
    fn a_role_that_is_missing_is_never_another_one() {
        let names =
            |names: &[&str]| -> Vec<String> { names.iter().map(|&name| name.to_owned()).collect() };
        for (text, first, second, third) in [
            ("a ? b : c", &["a"][..], &["b"][..], &["c"][..]),
            ("  ? b : c", &[], &["b"], &["c"]),
            ("a ?   : c", &["a"], &[], &["c"]),
            ("a ? b :  ", &["a"], &["b"], &[]),
            ("a ? b", &["a"], &["b"], &[]),
            ("a : c", &["a"], &[], &["c"]),
            (": c", &[], &[], &["c"]),
            ("a", &["a"], &[], &[]),
            ("a b ? c", &["a", "b"], &["c"], &[]),
        ] {
            assert_eq!(
                roles(text),
                [names(first), names(second), names(third)],
                "{text}"
            );
        }
    }

    #[test]
    fn a_token_is_found_by_its_kind_its_place_and_its_number() {
        let tree = tree("+ a - + b + -");
        let node = tree.root().first_child().unwrap();
        let signs = TokenSet::new(&[SyntaxKind::Plus, SyntaxKind::Minus]);
        let plus = |nth| {
            Some(Anchor {
                kinds: TokenSet::new(&[SyntaxKind::Plus]),
                nth,
            })
        };
        let found = |after, before: Option<Anchor>| {
            tokens(node, signs, after, before.as_slice())
                .map(|token| token.range().start().get())
                .collect::<Vec<_>>()
        };
        assert_eq!(found(None, None), [0, 4, 6, 10, 12]);
        assert_eq!(found(plus(0), None), [4, 6, 10, 12]);
        assert_eq!(found(plus(0), plus(1)), [4]);
        assert_eq!(found(plus(2), None), [12]);
        assert_eq!(found(plus(3), None), [0; 0]);
        assert_eq!(found(None, plus(3)), [0, 4, 6, 10, 12]);
    }

    #[test]
    fn a_run_of_closing_angles_is_one_operator() {
        let joined = |text: &str| {
            let tree = tree(text);
            let first = tree.root().first_child().unwrap().first_token();
            let joined = JoinedTokens::starting_at(first);
            assert_eq!(joined.first(), first);
            assert_eq!(joined.last().range().end(), joined.range().end());
            joined.text().to_owned()
        };
        for operator in [">", ">>", ">>>", ">>=", ">>>=", ">=", "<<", "+"] {
            assert_eq!(joined(operator), operator);
        }
        assert_eq!(joined("> >"), ">");
        assert_eq!(joined(">>/**/>"), ">>");
        assert_eq!(joined(">> ="), ">>");
        // The longest operator is taken, and no longer run is one.
        assert_eq!(joined(">>>>"), ">>>");
        assert_eq!(joined(">>>>="), ">>>");
    }

    #[test]
    fn a_closing_angle_of_another_node_is_no_part_of_an_operator() {
        let text = Arc::new(SourceText::from_string(">>".to_owned()).unwrap());
        let version = JavaVersion::NEWEST;
        let mut builder = TreeBuilder::new(text.clone(), lex(&text, version), version);
        builder.start_node(SyntaxKind::CompilationUnit);
        builder.start_node(SyntaxKind::Error);
        builder.start_node(SyntaxKind::Error);
        builder.token(SyntaxKind::Gt);
        builder.finish_node();
        builder.token(SyntaxKind::Gt);
        builder.finish_node();
        builder.token(SyntaxKind::Eof);
        builder.finish_node();
        let tree = builder.finish().unwrap();
        for token in tree.tokens().take(2) {
            assert_eq!(JoinedTokens::starting_at(token).text(), ">");
        }
    }

    #[test]
    fn non_sealed_is_one_modifier() {
        let text = Arc::new(SourceText::from_string("non-sealed class".to_owned()).unwrap());
        let version = JavaVersion::NEWEST;
        let mut builder = TreeBuilder::new(text.clone(), lex(&text, version), version);
        builder.start_node(SyntaxKind::CompilationUnit);
        builder.start_node(SyntaxKind::Error);
        for _ in 0..3 {
            builder.token(SyntaxKind::NonSealedKw);
        }
        builder.token(SyntaxKind::ClassKw);
        builder.finish_node();
        builder.token(SyntaxKind::Eof);
        builder.finish_node();
        let tree = builder.finish().unwrap();
        let joined: Vec<_> = tree
            .tokens()
            .take(3)
            .map(|token| JoinedTokens::starting_at(token).text())
            .collect();
        assert_eq!(joined, ["non-sealed", "-", "sealed"]);
    }
}
