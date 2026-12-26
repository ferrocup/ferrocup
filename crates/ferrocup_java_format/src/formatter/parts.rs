//! What a rewrite does with the tokens and the comments of whole declarations: it leaves an import
//! out, or adds declarations in another order than the file has them in.

use std::ops::Range;

use ferrocup_java_syntax::{SyntaxElement, SyntaxNode, SyntaxToken};

use super::{Breaks, Formatter};
use crate::directives::DirectiveSection;
use crate::imports::ImportSection;
use crate::rewrites::RewriteKind;
use crate::tokens::is_doc_block;

impl<'t> Formatter<'t> {
    /// The directives in the body of a module, when they get another order.
    pub(crate) fn directive_section(&self, body: SyntaxNode<'t>) -> Option<DirectiveSection<'t>> {
        DirectiveSection::plan(body, self.settings, &self.regions)
    }

    /// Whether a comment is before the token at `index` that is not added yet.
    pub(crate) fn has_comments_up_to(&self, index: u32) -> bool {
        self.peek_comment()
            .is_some_and(|comment| comment.token.get() < index)
    }

    /// Whether an empty line is before the token at `index` in the file.
    pub(crate) fn is_after_empty_line(&self, index: u32) -> bool {
        self.breaks_at(index) == Breaks::Blank
    }

    /// The imports that stay, when they are put in order. They are given once.
    pub(crate) fn take_import_section(&mut self) -> Option<ImportSection<'t>> {
        self.imports.take_section()
    }

    /// Whether a declaration of the file is an import that is left out.
    pub(crate) fn is_removed(&self, child: SyntaxElement<'t>) -> bool {
        child
            .node()
            .is_some_and(|node| self.removed_at(node.first_token().id().get()).is_some())
    }

    /// The tokens of the import that starts at `index` and is left out.
    pub(super) fn removed_at(&self, index: u32) -> Option<Range<u32>> {
        let removed = self.imports.removed();
        let found = removed.binary_search_by_key(&index, |tokens| tokens.start);
        found.ok().and_then(|found| removed.get(found)).cloned()
    }

    /// Starts to leave out the import that has these tokens. [`remove_up_to`](Self::remove_up_to)
    /// does the rest.
    pub(super) fn start_removal(&mut self, tokens: Range<u32>) {
        if tokens.clone().any(|token| self.is_comment(token)) {
            self.document();
        }
        self.removal_end = Some(tokens.end);
        self.document
            .start_rewrite(RewriteKind::UnusedImport, tokens);
    }

    /// Passes the tokens up to the one at `end` of an import that is left out, which ends before the
    /// one at `removal_end`, and adds the comments among them.
    pub(super) fn remove_up_to(&mut self, end: u32, removal_end: u32) {
        while self.next < end.min(removal_end) {
            if self.is_comment(self.next) {
                self.comment();
            }
            self.next = self.next.saturating_add(1);
        }
        if self.next == removal_end {
            self.document.end();
            self.removal_end = None;
        }
    }

    /// Passes the rest of an import that is left out, when some of it is passed.
    pub(super) fn end_removal(&mut self) {
        if let Some(end) = self.removal_end {
            self.remove_up_to(end, end);
        }
    }

    /// Whether the token at `index` is one that is left out with an import. A comment in it is none.
    pub(super) fn is_left_out(&self, index: u32) -> bool {
        let removed = self.imports.removed();
        let next = removed.partition_point(|tokens| tokens.end <= index);
        removed
            .get(next)
            .is_some_and(|tokens| tokens.start <= index)
            && !self.is_comment(index)
    }

    /// Adds the comments up to the token at `index`, and the line breaks after the last of them.
    ///
    /// `has_comment` says whether what is added next starts with a comment. After a documentation
    /// comment, there is an empty line only before another comment.
    pub(crate) fn comments_up_to(&mut self, index: u32, has_comment: bool) {
        self.pass_to(index);
        let mut before = self.comments.comments().iter().take(self.next_comment);
        let last = before.next_back();
        let is_documentation = last
            .and_then(|comment| self.tree.token(comment.token))
            .is_some_and(|token| is_doc_block(token.kind(), token.text()));
        if is_documentation && !has_comment {
            self.owed = self.owed.min(Breaks::Line);
        }
        self.document();
    }

    /// Adds the comments before a token that are on the line of the code before them. A documentation
    /// comment is none.
    pub(crate) fn comments_on_line(&mut self, token: SyntaxToken<'t>) {
        self.comments_while(token, |f, comment| {
            f.breaks_at(comment.id().get()) == Breaks::None
        });
    }

    /// Adds those, and the ones that the code after them follows on their line, which go to the line
    /// before.
    pub(crate) fn comments_joined(&mut self, token: SyntaxToken<'t>) {
        self.comments_while(token, |f, comment| {
            f.breaks_at(comment.id().get()) == Breaks::None || f.goes_with_what_follows(comment)
        });
    }

    /// Adds the next comments before a token that are no documentation, while the line does not end
    /// and `is_added` says so.
    fn comments_while(
        &mut self,
        token: SyntaxToken<'t>,
        is_added: impl Fn(&Self, SyntaxToken<'t>) -> bool,
    ) {
        while self.owed == Breaks::None
            && let Some(comment) = self.peek_comment()
            && comment.token < token.id()
            && !self.is_documentation(comment.token)
            && let Some(comment) = self.tree.token(comment.token)
            && is_added(self, comment)
        {
            self.pass_to(comment.id().get().saturating_add(1));
        }
    }

    /// The width of a continuation.
    pub(crate) fn continuation(&self) -> usize {
        usize::from(self.settings.indent_width).saturating_mul(2)
    }

    /// Adds a part of the file by itself, wherever it stands: `contents`, and what is left of the
    /// comments in `tokens`. `keeps_empty_lines` says whether an empty line in it can stay.
    pub(crate) fn part(
        &mut self,
        tokens: Range<u32>,
        keeps_empty_lines: bool,
        contents: impl FnOnce(&mut Self),
    ) {
        self.go_to(tokens.start);
        self.part = Some(tokens.clone());
        self.most_breaks = if keeps_empty_lines {
            Breaks::Blank
        } else {
            Breaks::Line
        };
        contents(self);
        self.pass_to(tokens.end);
        // An empty line after it in the file is not one after it here.
        self.owed = self.owed.min(Breaks::Line);
        self.part = None;
        self.most_breaks = Breaks::Blank;
    }

    /// Adds, as one rewrite, parts of the file in another order. They are all that `tokens` holds.
    pub(crate) fn reordered(
        &mut self,
        kind: RewriteKind,
        tokens: Range<u32>,
        contents: impl FnOnce(&mut Self),
    ) {
        self.document().start_rewrite(kind, tokens.clone());
        contents(self);
        self.document.end();
        self.go_to(tokens.end);
    }

    /// Goes on at the token at `index`, wherever the last token was.
    fn go_to(&mut self, index: u32) {
        self.next = index;
        let comments = self.comments.comments();
        self.next_comment = comments.partition_point(|comment| comment.token.get() < index);
    }
}
