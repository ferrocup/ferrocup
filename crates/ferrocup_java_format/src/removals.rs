//! The plan for the tokens of a file that are left out: redundant semicolons, the empty parentheses of
//! annotations, the parentheses around the one parameter of a lambda, and unused imports, which
//! `imports.rs` finds.
//!
//! `docs/design/format-style.md` has the rules, and why they are safe, under "Further rewrites the
//! tool makes".

use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{
    SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, TokenId,
};
use ferrocup_java_version::JavaVersion;

use crate::regions::Regions;
use crate::rewrites::RewriteKind;
use crate::rules::is_copied;
use crate::tokens::{Role, can_document, is_comment, role};

/// The tokens that are left out, in the order of the file. A comment among them stays.
#[derive(Debug, Default)]
pub(crate) struct Removals {
    tokens: Vec<Range<u32>>,
    /// The rewrite that leaves out each of the ranges.
    kinds: Vec<RewriteKind>,
    /// For each range, the last token before it that stays and is neither whitespace nor a comment.
    before: Vec<Option<u32>>,
}

impl Removals {
    /// Plans which semicolons, and which parentheses of annotations and of lambdas, are left out.
    pub(crate) fn plan(tree: &SyntaxTree, settings: &FormatterSettings, regions: &Regions) -> Self {
        let mut found = Vec::new();
        // The end of the last node that is copied, with all that is in it.
        let mut copied = 0;
        for node in tree.nodes() {
            if node.first_token().id().get() < copied {
                continue;
            }
            match node.kind() {
                kind if is_copied(kind) => {
                    copied = node.last_token().id().get().saturating_add(1);
                }
                SyntaxKind::AnnotationArguments
                    if settings.remove_empty_annotation_parentheses && are_empty(node) =>
                {
                    let tokens = tokens_of(node);
                    if !regions.touch(&tokens) {
                        found.push((tokens, RewriteKind::AnnotationParentheses));
                    }
                }
                SyntaxKind::LambdaParameters
                    if settings.remove_lambda_parameter_parentheses
                        && are_around_a_name(node)
                        && !are_needed_after_yield(node) =>
                {
                    let tokens = tokens_of(node);
                    if !regions.touch(&tokens) {
                        let ends = [node.first_token(), node.last_token()];
                        found.extend(ends.map(|end| {
                            let index = end.id().get();
                            let token = index..index.saturating_add(1);
                            (token, RewriteKind::LambdaParentheses)
                        }));
                    }
                }
                SyntaxKind::CompilationUnit
                | SyntaxKind::ClassBody
                | SyntaxKind::EnumBody
                | SyntaxKind::Block
                | SyntaxKind::SwitchGroup
                    if settings.remove_redundant_semicolons =>
                {
                    let semicolons = redundant_semicolons(node).into_iter();
                    let tokens = semicolons.map(|index| index..index.saturating_add(1));
                    let mut outside: Vec<_> =
                        tokens.filter(|tokens| !regions.touch(tokens)).collect();
                    if node.kind() == SyntaxKind::CompilationUnit
                        && first_parts_documentation(node, &outside)
                    {
                        outside.remove(0);
                    }
                    let outside = outside.into_iter();
                    found.extend(outside.map(|tokens| (tokens, RewriteKind::Semicolon)));
                }
                _ => {}
            }
        }
        Self::of(tree, found)
    }

    /// The same with some imports, which hold none of the others.
    pub(crate) fn with_imports(self, tree: &SyntaxTree, imports: &[Range<u32>]) -> Self {
        if imports.is_empty() {
            return self;
        }
        let imports = imports.iter().cloned();
        let imports = imports.map(|tokens| (tokens, RewriteKind::UnusedImport));
        Self::of(
            tree,
            self.tokens
                .into_iter()
                .zip(self.kinds)
                .chain(imports)
                .collect(),
        )
    }

    fn of(tree: &SyntaxTree, mut found: Vec<(Range<u32>, RewriteKind)>) -> Self {
        found.sort_by_key(|(tokens, _)| tokens.start);
        let (tokens, kinds) = found.into_iter().unzip();
        let mut removals = Self {
            tokens,
            kinds,
            before: Vec::new(),
        };
        for tokens in &removals.tokens {
            let code = (0..tokens.start).rev().find(|&index| {
                let token = tree.token(TokenId::new(index));
                token.is_some_and(|token| !token.is_skipped())
            });
            // The tokens before this one that are left out are all in `before` already.
            let code = code.and_then(|code| removals.last_kept(code));
            removals.before.push(code);
        }
        removals
    }

    /// The indexes of the tokens that are left out, with those of the comments that are among them.
    pub(crate) fn tokens(&self) -> &[Range<u32>] {
        &self.tokens
    }

    /// The tokens that are left out from the one at `index` on, and the rewrite that does so.
    pub(crate) fn starting_at(&self, index: u32) -> Option<(Range<u32>, RewriteKind)> {
        let found = self
            .tokens
            .binary_search_by_key(&index, |tokens| tokens.start);
        let found = found.ok()?;
        Some((self.tokens.get(found)?.clone(), *self.kinds.get(found)?))
    }

    /// Whether the token at `index` is left out. A comment is none.
    pub(crate) fn has(&self, tree: &SyntaxTree, index: u32) -> bool {
        let token = tree.token(TokenId::new(index));
        self.place(index).is_some() && !token.is_some_and(|token| is_comment(token.kind()))
    }

    /// The token at `index`, which is neither whitespace nor a comment, or the last such one before it
    /// when it is left out. One of an import is given as it is, because the plan of the imports says
    /// where the comments beside them go.
    pub(crate) fn last_kept(&self, index: u32) -> Option<u32> {
        match self.place(index) {
            Some(place) if self.kinds.get(place) != Some(&RewriteKind::UnusedImport) => {
                self.before.get(place).copied().flatten()
            }
            _ => Some(index),
        }
    }

    /// Which of the ranges the token at `index` is in.
    fn place(&self, index: u32) -> Option<usize> {
        let place = self.tokens.partition_point(|tokens| tokens.end <= index);
        let is_in = |tokens: &Range<u32>| tokens.contains(&index);
        self.tokens.get(place).is_some_and(is_in).then_some(place)
    }
}

/// Whether nothing is between the parentheses of an annotation, and nothing before them either. A
/// comment or an escape of whitespace is something.
fn are_empty(arguments: SyntaxNode<'_>) -> bool {
    let tree = arguments.tree();
    let tokens = tokens_of(arguments);
    let is_layout = |index: &u32| role(tree, *index) == Role::Layout;
    let inside = tokens.start.saturating_add(1)..tokens.end.saturating_sub(1);
    let before = (0..tokens.start).rev().find(|index| !is_layout(index));
    let before = before.and_then(|index| tree.token(TokenId::new(index)));
    inside.into_iter().all(|index| is_layout(&index))
        && before.is_some_and(|before| !before.is_skipped())
}

/// Whether the parentheses around the parameters of a lambda have one name in them and nothing else, a
/// comment and an escape of whitespace included (JLS 15.27.1).
fn are_around_a_name(parameters: SyntaxNode<'_>) -> bool {
    let tree = parameters.tree();
    let tokens = tokens_of(parameters);
    let mut inside = tokens.start.saturating_add(1)..tokens.end.saturating_sub(1);
    let mut children = parameters.children();
    children
        .next()
        .is_some_and(|only| only.kind() == SyntaxKind::InferredParameter)
        && children.next().is_none()
        && inside.all(|index| {
            let token = tree.token(TokenId::new(index));
            role(tree, index) == Role::Layout
                || token.is_some_and(|token| {
                    matches!(
                        token.kind(),
                        SyntaxKind::Identifier | SyntaxKind::Underscore
                    )
                })
        })
}

/// Whether the parentheses, which have one name in them, are the ones of `yield (_) -> a;` before Java 24.
/// Until then javac takes a `yield` right before a `_` for a name (JLS 14.21).
fn are_needed_after_yield(parameters: SyntaxNode<'_>) -> bool {
    let first = parameters.first_token();
    let before = std::iter::successors(first.previous(), |token| token.previous())
        .find(|token| !token.is_skipped());
    parameters.tree().version() < JavaVersion::JAVA_24
        && before.is_some_and(|before| before.kind() == SyntaxKind::YieldKw)
        && parameters
            .tokens()
            .any(|token| token.kind() == SyntaxKind::Underscore)
}

/// The indexes of the semicolons right in a node that add nothing to it, in order.
fn redundant_semicolons(node: SyntaxNode<'_>) -> Vec<u32> {
    let is_empty =
        |item: &SyntaxElement<'_>| matches!(item.kind(), SyntaxKind::Semi | SyntaxKind::EmptyStmt);
    let mut items: Vec<_> = node
        .children_with_tokens()
        .filter(|item| item.token().is_none_or(|token| !token.is_skipped()))
        .collect();
    // The label of a group, and the braces of anything else, or the end of the file.
    let is_edge = |item: &SyntaxElement<'_>| {
        matches!(
            item.kind(),
            SyntaxKind::LBrace
                | SyntaxKind::RBrace
                | SyntaxKind::Eof
                | SyntaxKind::SwitchLabel
                | SyntaxKind::Colon
        )
    };
    items.retain(|item| !is_edge(item));
    let has_only_empty = items.iter().all(is_empty);
    // The first that is not looked at, because it is needed.
    let needed = match node.kind() {
        // It ends the constants, unless there are none and nothing is after it.
        SyntaxKind::EnumBody if !has_only_empty => items.iter().position(is_empty),
        SyntaxKind::SwitchGroup if has_only_empty => Some(0),
        _ => None,
    };
    let mut found = Vec::new();
    // Whether what comes next, other semicolons apart, can have a documentation comment.
    let mut is_documented = false;
    for (index, item) in items.iter().enumerate().rev() {
        if item.kind() == SyntaxKind::ImportDecl {
            // It can be left out, and what is after it counts then.
            continue;
        }
        if !is_empty(item) {
            is_documented = can_have_documentation(node, *item);
            continue;
        }
        let token = match item {
            SyntaxElement::Node(statement) => statement.first_token(),
            SyntaxElement::Token(token) => *token,
        };
        let is_owner = is_documented
            && std::iter::successors(token.previous(), |token| token.previous())
                .take_while(|token| token.is_skipped())
                .any(can_document);
        if needed != Some(index) && !is_owner && !is_beside_an_escape(token) {
            found.push(token.id().get());
        }
    }
    found.reverse();
    found
}

/// Whether the first token of a file is one of the semicolons that would go, and keeps a documentation
/// comment from being the one before the first token.
///
/// From JDK 21, the first declaration of a file with neither a package nor an import has the comment
/// before the first token of the file, and no other. A file of an older version may be read by such a JDK,
/// so the version does not count.
fn first_parts_documentation(file: SyntaxNode<'_>, gone: &[Range<u32>]) -> bool {
    let is_head = |child: SyntaxNode<'_>| {
        matches!(
            child.kind(),
            SyntaxKind::PackageDecl | SyntaxKind::ImportDecl
        )
    };
    if gone.is_empty() || file.children().next().is_none_or(is_head) {
        return false;
    }
    let mut gone = gone.iter().peekable();
    let mut is_first = true;
    for token in file.tokens() {
        if token.is_skipped() {
            // One before the first `;` would have kept it.
            if !is_first && can_document(token) {
                return true;
            }
        } else if gone
            .next_if(|gone| gone.start == token.id().get())
            .is_some()
        {
            is_first = false;
        } else {
            return false;
        }
    }
    false
}

/// Whether whitespace that is written as a Unicode escape is before or after a token, with nothing
/// between. Two of them would come together without the token, and be one.
fn is_beside_an_escape(token: SyntaxToken<'_>) -> bool {
    let tree = token.tree();
    let is_escape = |next: fn(SyntaxToken<'_>) -> Option<SyntaxToken<'_>>| {
        std::iter::successors(next(token), |token| next(*token))
            .map(|token| role(tree, token.id().get()))
            .find(|role| *role != Role::Layout)
            == Some(Role::Escaped)
    };
    is_escape(|token| token.previous()) || is_escape(|token| token.next())
}

/// Whether a documentation comment before an item of a node can be of it. Of the statements, only the
/// declarations have one.
fn can_have_documentation(node: SyntaxNode<'_>, item: SyntaxElement<'_>) -> bool {
    !matches!(node.kind(), SyntaxKind::Block | SyntaxKind::SwitchGroup)
        || matches!(
            item.kind(),
            SyntaxKind::LocalVariableStmt
                | SyntaxKind::ClassDecl
                | SyntaxKind::InterfaceDecl
                | SyntaxKind::EnumDecl
                | SyntaxKind::RecordDecl
                | SyntaxKind::AnnotationInterfaceDecl
        )
}

fn tokens_of(node: SyntaxNode<'_>) -> Range<u32> {
    node.first_token().id().get()..node.last_token().id().get().saturating_add(1)
}
