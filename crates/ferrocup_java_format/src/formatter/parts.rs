//! What a rewrite does with the tokens and the comments of whole declarations: it leaves an import
//! out, or adds declarations in another order than the file has them in.

use std::ops::Range;

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, TokenId};

use super::{Breaks, Formatter};
use crate::directives::DirectiveSection;
use crate::imports::ImportSection;
use crate::rewrites::RewriteKind;
use crate::tokens::is_doc_block;

impl<'t> Formatter<'t> {
    /// The directives in the body of a module, when they get another order.
    pub(crate) fn directive_section(&self, body: SyntaxNode<'t>) -> Option<DirectiveSection<'t>> {
        DirectiveSection::plan(body, self.settings, &self.regions, &self.doc_lines)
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

    /// Whether a child of a node is left out.
    pub(crate) fn is_removed(&self, child: SyntaxElement<'t>) -> bool {
        let first = match child {
            SyntaxElement::Node(node) => node.first_token(),
            SyntaxElement::Token(token) => token,
        };
        self.removals.starting_at(first.id().get()).is_some()
    }

    /// Leaves out what is right after the last token, unless it is an import. So it is in no container
    /// that starts with the next token. What is after a line break that a comment owes is left for the
    /// next token, because the break would be in a container that ends here. Gives whether there was
    /// something.
    pub(super) fn remove_next(&mut self) -> bool {
        if self.owed != Breaks::None {
            return false;
        }
        let found = self.removals.starting_at(self.next);
        if let Some((_, RewriteKind::LambdaParentheses)) = found {
            return self.end_lambda_parentheses();
        }
        let is_in_part =
            |end| end <= self.braces_end && self.part.as_ref().is_none_or(|part| end <= part.end);
        let Some((tokens, kind)) = found
            .filter(|(tokens, kind)| *kind != RewriteKind::UnusedImport && is_in_part(tokens.end))
        else {
            return false;
        };
        self.document.start_rewrite(kind, tokens.clone());
        self.document.end();
        self.next = tokens.end;
        true
    }

    /// Starts to leave out the parentheses around the one parameter of a lambda, at the `(`. What is
    /// added next is the parameter, after which they end.
    pub(super) fn start_lambda_parentheses(&mut self) {
        let open = self.tree.token(TokenId::new(self.next));
        self.document();
        if let Some(open) = open {
            let end = open.parent().last_token().id().get().saturating_add(1);
            let kind = RewriteKind::LambdaParentheses;
            self.document.start_rewrite(kind, self.next..end);
        }
        self.next = self.next.saturating_add(1);
    }

    /// Goes past the `)` that ends them. Gives whether that is next, and not the `(`.
    fn end_lambda_parentheses(&mut self) -> bool {
        let next = self.tree.token(TokenId::new(self.next));
        let is_close = next.is_some_and(|next| next.kind() == SyntaxKind::RParen);
        if is_close {
            self.document.end();
            self.next = self.next.saturating_add(1);
        }
        is_close
    }

    /// Starts to leave out these tokens. [`remove_up_to`](Self::remove_up_to) does the rest.
    pub(super) fn start_removal(&mut self, tokens: Range<u32>, kind: RewriteKind) {
        if tokens.clone().any(|token| self.is_comment(token)) {
            self.document();
        }
        self.removal_end = Some(tokens.end);
        self.document.start_rewrite(kind, tokens);
    }

    /// Passes the tokens up to the one at `end` of those that are left out, which end before the one at
    /// `removal_end`, and adds the comments among them.
    pub(super) fn remove_up_to(&mut self, end: u32, removal_end: u32) {
        while self.next < end.min(removal_end) {
            let index = self.next;
            self.next = index.saturating_add(1);
            if self.is_comment(index) {
                self.comment();
            }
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

    /// Whether the token at `index` is left out. A comment is none.
    pub(crate) fn is_left_out(&self, index: u32) -> bool {
        self.removals.has(self.tree, index) || self.braces.leave_out(index)
    }

    /// Whether a node ends with `token`, but for what is left out.
    pub(super) fn is_last_of(&self, token: TokenId, node: SyntaxNode<'t>) -> bool {
        self.removals.last_kept(node.last_token().id().get()) == Some(token.get())
    }

    /// Adds the comments up to the token at `index`, and the line breaks after the last of them.
    ///
    /// `has_comment` says whether what is added next starts with a comment. After a documentation
    /// comment, there is an empty line only before another comment.
    pub(crate) fn comments_up_to(&mut self, index: u32, has_comment: bool) {
        self.pass_to(index);
        if self.is_skipping() {
            return;
        }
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
            && !self.is_skipping()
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
