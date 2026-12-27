//! The runs of `///` lines that may be laid out as one documentation comment.

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{
    DocCommentForm, DocCommentTokens, SyntaxToken, SyntaxTree, doc_comment,
};
use ferrocup_text::TextRange;

use crate::doc_comments::{FilledComment, plan_markdown};
use crate::regions::Regions;
use crate::tokens::{Role, role, token_text};

/// The Markdown documentation comments of a file whose text may be laid out, in the order of the file.
///
/// They are those that document a declaration. Any other run of `///` lines is only re-indented, and so is
/// a banner. Such a run can come to be right beside another one when an import or a semicolon goes.
#[derive(Debug)]
pub(crate) struct DocLines {
    comments: Vec<DocCommentTokens>,
}

impl DocLines {
    pub(crate) fn of(tree: &SyntaxTree, settings: &FormatterSettings, regions: &Regions) -> Self {
        let may_change = |comment: &DocCommentTokens| {
            let (first, last) = (comment.first().get(), comment.last().get());
            // One that starts with a further `/` is a banner, as `/***` starts one.
            let is_banner = token_text(tree, first).starts_with("////");
            comment.form() == DocCommentForm::Markdown
                && !is_banner
                && !regions.touch(&(first..last.saturating_add(1)))
                && !is_beside_escape(tree, first, last)
        };
        let mut comments = Vec::new();
        if settings.format_doc_comments {
            let nodes = tree.root().descendants();
            comments.extend(nodes.filter_map(|node| doc_comment(node.id(), tree)));
            comments.retain(may_change);
            comments.sort_by_key(|comment| comment.first());
        }
        Self { comments }
    }

    /// The layout of the comment that starts at a token, with the last token of it.
    pub(crate) fn plan_at(
        &self,
        tree: &SyntaxTree,
        token: SyntaxToken<'_>,
        sorts_tags: bool,
    ) -> Option<(u32, FilledComment)> {
        let index = self
            .comments
            .binary_search_by_key(&token.id(), |comment| comment.first())
            .ok()?;
        let comment = self.comments.get(index)?;
        let lines: Vec<TextRange> = comment.tokens(tree).map(SyntaxToken::range).collect();
        let filled = plan_markdown(tree.text(), &lines, tree.version(), sorts_tags)?;
        Some((comment.last().get(), filled))
    }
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
