//! The documentation comment of each declaration, compared with the one that javac gives it.

use ferrocup_java_syntax::{
    DocCommentTokens, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, doc_comment, doc_comments,
};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, TextRange};

use crate::answers::{Documented, Tree};
use crate::differences::Difference;
use crate::tokens::{javac_range, translated};
use crate::trees::Declared;

/// Compares the documentation comment of each declaration of a file that both accept, and adds the
/// listed differences that apply.
pub(crate) fn compare(
    text: &SourceText,
    tree: &SyntaxTree,
    trees: &[Tree<'_>],
    declared: &[Declared],
    javacs: &[Documented],
    applied: &mut Vec<Difference>,
) -> Result<(), String> {
    let documentation = doc_comments(tree);
    let mut javacs = javacs.iter();
    for &Declared { record, node } in declared {
        let node = tree.node(node).expect("a declaration of this tree");
        let (comment, differences) = given_by_javac(text, &documentation, node);
        applied.extend(differences);
        let Some(comment) = comment else {
            continue;
        };
        let (start, end) = javac_range(text, comment, tree.version());
        let is_it = javacs.next().is_some_and(|given| {
            given.start == trees[record].start
                && match given.content {
                    Some(content) => (start..=end).contains(&content),
                    None => has_nothing_in_it(text, comment),
                }
        });
        if !is_it {
            return Err(format!(
                "javac does not give the declaration at {} the documentation comment at {comment}",
                node.range()
            ));
        }
    }
    match javacs.next() {
        Some(given) => Err(format!("only javac has {given:?}")),
        None => Ok(()),
    }
}

/// Whether a documentation comment is all slashes, stars and whitespace.
fn has_nothing_in_it(text: &SourceText, comment: TextRange) -> bool {
    translated(text, comment)
        .chars()
        .all(|character| "/* \t\u{C}\r\n".contains(character))
}

/// The documentation comment that javac gives a declaration, which is Ferrocup's but for the listed
/// differences, and those that apply.
fn given_by_javac(
    text: &SourceText,
    documentation: &[DocCommentTokens],
    declaration: SyntaxNode<'_>,
) -> (Option<TextRange>, Vec<Difference>) {
    let tree = declaration.tree();
    let first = declaration.first_token();
    let is_empty = |comment: TextRange| translated(text, comment) == "/**/";
    let ours = doc_comment(declaration.id(), tree).map(|comment| comment.range(tree));
    // An empty one that is nearer hides it.
    let empty = last_before(text, documentation, first).filter(|&comment| is_empty(comment));
    let mut comment = empty.or(ours);
    let mut differences = Vec::new();

    let is_member = matches!(
        declaration.kind(),
        SyntaxKind::FieldDecl | SyntaxKind::MethodDecl
    );
    let modifiers = declaration
        .children()
        .find(|child| child.kind() == SyntaxKind::Modifiers);
    if let Some(semicolon) = leading_semicolon(first) {
        let before = last_before(text, documentation, semicolon);
        let theirs = if is_member && modifiers.is_none() {
            before.or(comment)
        } else {
            before
        };
        if theirs != comment {
            comment = theirs;
            differences.push(Difference::DocumentationBeforeASemicolon);
        }
    }
    let is_outside = declaration
        .parent()
        .is_some_and(|parent| parent.kind() == SyntaxKind::CompilationUnit);
    if comment.is_none() && is_member && is_outside {
        let mut after = declaration.tokens().filter(|token| !token.is_skipped());
        comment = modifiers
            .and_then(|modifiers| after.find(|token| token.id() > modifiers.last_token().id()))
            .and_then(|after| last_before(text, documentation, after));
        if comment.is_some() {
            differences.push(Difference::DocumentationAfterModifiers);
        }
    }
    if comment.is_some_and(is_empty) {
        differences.push(Difference::EmptyDocumentationComment);
    }
    (comment, differences)
}

/// The first `;` of a file, when nothing but others is between it and its first declaration, which
/// starts at a token. The javac of a version before 21 reads it as Ferrocup does.
fn leading_semicolon(declaration: SyntaxToken<'_>) -> Option<SyntaxToken<'_>> {
    let tree = declaration.tree();
    let mut before = tree
        .tokens()
        .filter(|token| !token.is_skipped())
        .take_while(|token| *token != declaration);
    let first = before.clone().next()?;
    let is_it = tree.version() >= JavaVersion::JAVA_21
        && before.all(|token| token.kind() == SyntaxKind::Semi);
    is_it.then_some(first)
}

/// The last comment right before a token that javac takes for documentation, `/**/` included. The
/// others that it takes are `documentation`.
fn last_before(
    text: &SourceText,
    documentation: &[DocCommentTokens],
    token: SyntaxToken<'_>,
) -> Option<TextRange> {
    let tree = token.tree();
    std::iter::successors(token.previous(), |token| token.previous())
        .take_while(|token| token.is_skipped())
        .find_map(|token| {
            let run = documentation
                .iter()
                .find(|comment| comment.last() == token.id());
            let empty = token.kind() == SyntaxKind::BlockComment
                && translated(text, token.range()) == "/**/";
            run.map(|run| run.range(tree))
                .or(empty.then_some(token.range()))
        })
}
