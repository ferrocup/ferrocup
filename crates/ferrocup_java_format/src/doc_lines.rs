//! The runs of `///` lines that are documentation, and those that may be laid out as such.

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{
    DocCommentForm, DocCommentTokens, SyntaxKind, SyntaxToken, SyntaxTree, doc_comment,
};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::doc_comments::{FilledComment, plan_markdown};
use crate::regions::Regions;
use crate::tokens::{Role, role, token_text};

/// The Markdown documentation comments of a file, in the order of the file. They are the runs that
/// document a declaration, of which there is none before Java 23. Any other `///` line is laid out as a
/// `//` comment is.
#[derive(Debug)]
pub(crate) struct DocLines {
    all: Vec<DocCommentTokens>,
    /// Whether every `///` line counts as documentation, because white space that is an escape is in the file.
    /// The layout can bring the lines on the two sides of one together.
    are_all: bool,
    /// Those whose text may be laid out. The rest is only re-indented, as a banner is. Such a run can come
    /// to be right beside another one when an import or a semicolon goes.
    filled: Vec<DocCommentTokens>,
}

impl DocLines {
    pub(crate) fn of(tree: &SyntaxTree, settings: &FormatterSettings, regions: &Regions) -> Self {
        let may_change = |comment: &DocCommentTokens| {
            let (first, last) = (comment.first().get(), comment.last().get());
            // One that starts with a further `/` is a banner, as `/***` starts one.
            let is_banner = token_text(tree, first).starts_with("////");
            !is_banner
                && !regions.touch(&(first..last.saturating_add(1)))
                && !is_beside_escape(tree, first, last)
        };
        let mut all = Vec::new();
        let mut are_all = false;
        if tree.version() >= JavaVersion::JAVA_23 {
            let nodes = tree.root().descendants();
            all.extend(nodes.filter_map(|node| doc_comment(node.id(), tree)));
            all.retain(|comment| comment.form() == DocCommentForm::Markdown);
            all.sort_by_key(|comment| comment.first());
            are_all = has_escape(tree);
        }
        let mut filled = Vec::new();
        if settings.format_doc_comments {
            filled.clone_from(&all);
            filled.retain(may_change);
        }
        Self {
            all,
            are_all,
            filled,
        }
    }

    /// Whether a `///` line is one of a comment that documents a declaration, or counts as one because of an
    /// escape. No other token is.
    pub(crate) fn documents(&self, token: SyntaxToken<'_>) -> bool {
        if token.kind() != SyntaxKind::DocLineComment {
            return false;
        }
        let next = self
            .all
            .partition_point(|comment| comment.first() <= token.id());
        let last = next.checked_sub(1).and_then(|last| self.all.get(last));
        self.are_all || last.is_some_and(|comment| token.id() <= comment.last())
    }

    /// The layout of the comment that starts at a token, with the last token of it.
    pub(crate) fn plan_at(
        &self,
        tree: &SyntaxTree,
        token: SyntaxToken<'_>,
        sorts_tags: bool,
    ) -> Option<(u32, FilledComment)> {
        let index = self
            .filled
            .binary_search_by_key(&token.id(), |comment| comment.first())
            .ok()?;
        let comment = self.filled.get(index)?;
        let lines: Vec<TextRange> = comment.tokens(tree).map(SyntaxToken::range).collect();
        let filled = plan_markdown(tree.text(), &lines, tree.version(), sorts_tags)?;
        Some((comment.last().get(), filled))
    }
}

/// Whether white space that is an escape is in a file. It is a part of the program, and always stays.
fn has_escape(tree: &SyntaxTree) -> bool {
    tree.tokens()
        .any(|token| role(tree, token.id().get()) == Role::Escaped)
}

/// Whether white space that is an escape is between the lines of a comment, or next to it. It is written
/// out and takes the line ends around it away, so that other lines can come right before these.
fn is_beside_escape(tree: &SyntaxTree, first: u32, last: u32) -> bool {
    let is_layout = |token: &u32| role(tree, *token) == Role::Layout;
    let end = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
    let before = (0..first).rev().find(|token| !is_layout(token));
    let after = (last.saturating_add(1)..end).find(|token| !is_layout(token));
    let mut tokens = (first..=last).chain(before).chain(after);
    tokens.any(|token| role(tree, token) == Role::Escaped)
}
