//! Which comments are documentation comments, and which one documents a declaration. The rules are
//! javac's, and `docs/design/comments.md` has them.

use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::{NodeId, SyntaxKind, SyntaxToken, SyntaxTree, TokenId};

/// How a documentation comment is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DocCommentForm {
    /// One `/** ... */` comment (JLS 3.7).
    Traditional,
    /// A run of `///` lines, whose text is Markdown (JEP 467). There is none before Java 23.
    Markdown,
}

/// The tokens of one documentation comment, by their numbers in its tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DocCommentTokens {
    form: DocCommentForm,
    first: TokenId,
    last: TokenId,
}

impl DocCommentTokens {
    /// How it is written.
    pub fn form(self) -> DocCommentForm {
        self.form
    }

    /// Its first token. It is a comment.
    pub fn first(self) -> TokenId {
        self.first
    }

    /// Its last token, which is the first when it is one token. It is a comment.
    pub fn last(self) -> TokenId {
        self.last
    }

    /// Its comment tokens in the order of the file: the one `/** ... */`, or each `///` line without
    /// what is between the lines. The tree is the one it was found in.
    pub fn tokens(self, tree: &SyntaxTree) -> impl Iterator<Item = SyntaxToken<'_>> + Clone {
        let ids = self.first.0..=self.last.0;
        ids.filter_map(|id| tree.token(TokenId(id)))
            .filter(|token| is_documentation(*token))
    }

    /// From the start of its first token to the end of its last. The tree is the one it was found in.
    pub fn range(self, tree: &SyntaxTree) -> TextRange {
        tree.range_between(self.first, TokenId(self.last.0 + 1))
    }

    fn one(token: SyntaxToken<'_>) -> Self {
        let form = if token.kind() == SyntaxKind::DocComment {
            DocCommentForm::Traditional
        } else {
            DocCommentForm::Markdown
        };
        Self {
            form,
            first: token.id(),
            last: token.id(),
        }
    }
}

/// Whether a token is a documentation comment, or a line of one, at the Java version of its tree.
///
/// A `/** ... */` comment is one at every version, and a `///` line from Java 23 (JEP 467). `/**/` is
/// none: it is a `/* */` comment with nothing in it (JLS 3.7).
pub(crate) fn is_documentation(token: SyntaxToken<'_>) -> bool {
    match token.kind() {
        SyntaxKind::DocComment => true,
        SyntaxKind::DocLineComment => token.tree().version() >= JavaVersion::JAVA_23,
        _ => false,
    }
}

/// Whether javac gives a documentation comment to a declaration of this kind.
fn can_be_documented(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::PackageDecl
            | SyntaxKind::ModuleDecl
            | SyntaxKind::ClassDecl
            | SyntaxKind::InterfaceDecl
            | SyntaxKind::EnumDecl
            | SyntaxKind::RecordDecl
            | SyntaxKind::AnnotationInterfaceDecl
            | SyntaxKind::FieldDecl
            | SyntaxKind::MethodDecl
            | SyntaxKind::ConstructorDecl
            | SyntaxKind::CompactConstructorDecl
            | SyntaxKind::EnumConstant
    )
}

/// The documentation comment of a declaration: the last one before its first token, with nothing but
/// whitespace, line terminators and other comments between the two. A modifier or an annotation of
/// the declaration is its first token when it has any.
///
/// It is `None` for a node that is no declaration, or one that has no documentation of its own, such
/// as a record component, a parameter, a local variable, an initializer, an import or a directive of
/// a module. The work grows with what stands between the declaration and the token before it.
pub fn doc_comment(declaration: NodeId, tree: &SyntaxTree) -> Option<DocCommentTokens> {
    let node = tree.node(declaration)?;
    if !can_be_documented(node.kind()) {
        return None;
    }
    let last = before(node.first_token())
        .take_while(|token| is_blank_or_comment(token.kind()))
        .find(|token| is_documentation(*token))?;
    let mut comment = DocCommentTokens::one(last);
    if comment.form == DocCommentForm::Markdown {
        // The run goes on as far up as each line has another on the line before it.
        let mut line_terminators = 0;
        for token in before(last) {
            match token.kind() {
                SyntaxKind::Whitespace => {}
                SyntaxKind::LineTerminator => line_terminators += 1,
                SyntaxKind::DocLineComment if line_terminators == 1 => {
                    comment.first = token.id();
                    line_terminators = 0;
                }
                _ => break,
            }
        }
    }
    Some(comment)
}

/// Every documentation comment of a tree at its Java version, in the order of the file, whether or not
/// it documents a declaration.
///
/// A run of `///` lines is one comment. Exactly one line terminator, written out or as a Unicode
/// escape, and otherwise only whitespace, is between each line and the next.
pub fn doc_comments(tree: &SyntaxTree) -> Vec<DocCommentTokens> {
    let mut comments: Vec<DocCommentTokens> = Vec::new();
    // How many line terminators there are since the last line of a run, while it can go on.
    let mut since_line = None;
    for token in tree.tokens() {
        match token.kind() {
            SyntaxKind::Whitespace => {}
            SyntaxKind::LineTerminator => since_line = since_line.map(|count: u32| count + 1),
            _ if !is_documentation(token) => since_line = None,
            kind => {
                let is_line = kind == SyntaxKind::DocLineComment;
                match comments.last_mut() {
                    Some(run) if is_line && since_line == Some(1) => run.last = token.id(),
                    _ => comments.push(DocCommentTokens::one(token)),
                }
                since_line = is_line.then_some(0);
            }
        }
    }
    comments
}

/// The tokens before a token, the nearest first.
fn before(token: SyntaxToken<'_>) -> impl Iterator<Item = SyntaxToken<'_>> {
    std::iter::successors(token.previous(), |token| token.previous())
}

fn is_blank_or_comment(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::Whitespace
            | SyntaxKind::LineTerminator
            | SyntaxKind::LineComment
            | SyntaxKind::BlockComment
            | SyntaxKind::DocLineComment
            | SyntaxKind::DocComment
    )
}
