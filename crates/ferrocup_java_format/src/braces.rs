//! The plan for the statements that are put in braces.
//!
//! `docs/design/format-style.md` has the rules, and why they are safe, under "Rewrites the guide asks
//! for".

use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree};

use crate::doc_lines::DocLines;
use crate::imports::first_code_from;
use crate::regions::Regions;
use crate::removals::Removals;
use crate::rules::is_copied;
use crate::tokens::{Role, is_comment, role};

/// A statement that is put in braces.
#[derive(Clone, Debug)]
struct Body {
    /// What is between the braces: the statement, the comments before it, and those after it on its
    /// line.
    tokens: Range<u32>,
    /// The first token of the statement.
    first: u32,
    /// Whether the statement is a `;`, which is left out.
    is_empty: bool,
}

/// The statements that are put in braces, in the order of the file. One can be in another.
#[derive(Debug, Default)]
pub(crate) struct Braces(Vec<Body>);

impl Braces {
    /// Plans which statements are put in braces. A comment after a semicolon that is left out is as if
    /// it were after what is before that.
    pub(crate) fn plan(
        tree: &SyntaxTree,
        settings: &FormatterSettings,
        regions: &Regions,
        removals: &Removals,
        doc_lines: &DocLines,
    ) -> Self {
        if !settings.add_braces {
            return Self::default();
        }
        let mut bodies = Vec::new();
        // The end of the last node that is copied, with all that is in it.
        let mut copied = 0;
        for node in tree.nodes() {
            if node.first_token().id().get() < copied {
                continue;
            }
            if is_copied(node.kind()) {
                copied = node.last_token().id().get().saturating_add(1);
                continue;
            }
            let Some(statement) = body_of(node).filter(|body| body.kind() != SyntaxKind::Block)
            else {
                continue;
            };
            let tokens = start(statement)..end(statement, settings, removals, doc_lines);
            let is_needed_as_it_is =
                node.kind() == SyntaxKind::DoStmt && can_introduce_a_variable(statement);
            if !is_needed_as_it_is && !regions.touch(&tokens) {
                bodies.push(Body {
                    tokens,
                    first: statement.first_token().id().get(),
                    is_empty: statement.kind() == SyntaxKind::EmptyStmt,
                });
            }
        }
        // The statement after the last `else` was found before those of the clauses before it.
        bodies.sort_by_key(|body| body.first);
        Self(bodies)
    }

    /// What is put between braces with a statement, comments included.
    pub(crate) fn around(&self, statement: SyntaxNode<'_>) -> Option<Range<u32>> {
        let first = statement.first_token().id().get();
        let found = self.0.binary_search_by_key(&first, |body| body.first);
        Some(self.0.get(found.ok()?)?.tokens.clone())
    }

    /// Whether a `{` is put somewhere after the token at `after` and before the one at `index`, which is in
    /// those braces.
    pub(crate) fn open_between(&self, after: Option<u32>, index: u32) -> bool {
        let next = self.0.partition_point(|body| body.tokens.start <= index);
        let last = next.checked_sub(1).and_then(|last| self.0.get(last));
        last.is_some_and(|body| {
            body.tokens.contains(&index) && after.is_none_or(|after| body.tokens.start > after)
        })
    }

    /// Whether the token at `index` is the `;` of an empty statement that becomes an empty block.
    pub(crate) fn leave_out(&self, index: u32) -> bool {
        let found = self.0.binary_search_by_key(&index, |body| body.first);
        let found = found.ok().and_then(|found| self.0.get(found));
        found.is_some_and(|body| body.is_empty)
    }
}

/// The statement that an `if`, an `else` or a loop is for. An `else if` has none of its own.
fn body_of(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut children = node.children();
    match node.kind() {
        SyntaxKind::DoStmt => children.next(),
        SyntaxKind::IfStmt => children
            .last()
            .filter(|last| last.kind() != SyntaxKind::IfClause),
        SyntaxKind::IfClause
        | SyntaxKind::WhileStmt
        | SyntaxKind::ForStmt
        | SyntaxKind::ForEachStmt => children.last(),
        _ => None,
    }
}

/// Whether a pattern variable of a statement can be in scope after it: when a pattern is in the condition
/// of an `if` or a loop (JLS 6.3.2).
///
/// javac lets such a variable out of the body of a `do` that is no block, so that it is in scope in the
/// condition of the `do` and after it. Braces would end that, and the name could mean something else.
fn can_introduce_a_variable(mut statement: SyntaxNode<'_>) -> bool {
    let is_pattern = |node: SyntaxNode<'_>| {
        matches!(
            node.kind(),
            SyntaxKind::TypePattern | SyntaxKind::RecordPattern
        )
    };
    let has_pattern = |node: SyntaxNode<'_>| {
        let body = body_of(node);
        let mut header = node.children().filter(|child| Some(*child) != body);
        header.any(|part| part.descendants().any(is_pattern))
    };
    loop {
        let inner = match statement.kind() {
            SyntaxKind::IfStmt => {
                let mut clauses = statement.children();
                return clauses
                    .any(|part| part.kind() == SyntaxKind::IfClause && has_pattern(part));
            }
            SyntaxKind::WhileStmt | SyntaxKind::ForStmt => return has_pattern(statement),
            SyntaxKind::LabeledStmt => statement.children().last(),
            SyntaxKind::DoStmt if has_pattern(statement) => return true,
            SyntaxKind::DoStmt => body_of(statement),
            _ => return false,
        };
        let Some(inner) = inner else {
            return false;
        };
        statement = inner;
    }
}

/// The first of the comments before a statement, or its first token when there is none.
fn start(statement: SyntaxNode<'_>) -> u32 {
    let first = statement.first_token();
    let before = std::iter::successors(first.previous(), |token| token.previous())
        .take_while(|token| token.is_skipped());
    let comments = before.filter(|token| is_comment(token.kind()));
    comments.last().unwrap_or(first).id().get()
}

/// The end of a statement with the comments after it on its line.
///
/// A documentation comment is not one of them, because it can be of a declaration after it. Nor is a
/// line comment that a Unicode escape ends, because the two stay together, or a `///` before a `;` that
/// stays because of it, which would go the next time if the comment were not right before it.
fn end(
    statement: SyntaxNode<'_>,
    settings: &FormatterSettings,
    removals: &Removals,
    doc_lines: &DocLines,
) -> u32 {
    let tree = statement.tree();
    let last = statement.last_token();
    let mut end = last.id().get().saturating_add(1);
    for token in std::iter::successors(last.next(), |token: &SyntaxToken<'_>| token.next()) {
        let index = token.id().get();
        match token.kind() {
            SyntaxKind::BlockComment => end = index.saturating_add(1),
            SyntaxKind::LineComment | SyntaxKind::DocLineComment
                if role(tree, index.saturating_add(1)) != Role::Escaped
                    && !doc_lines.documents(token) =>
            {
                let holds_semicolon = settings.remove_redundant_semicolons
                    && token.kind() == SyntaxKind::DocLineComment
                    && first_code_from(tree, removals, index) == Some(SyntaxKind::Semi);
                if holds_semicolon {
                    break;
                }
                return index.saturating_add(1);
            }
            SyntaxKind::Whitespace => {}
            _ if role(tree, index) == Role::Text && removals.has(tree, index) => {}
            _ => break,
        }
    }
    end
}
