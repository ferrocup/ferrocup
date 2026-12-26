//! What the rules add tokens and whitespace to: the document, with the comments put in.
//!
//! A rule adds the tokens that the grammar reads. The comments between two of them, and the
//! whitespace there that is written as a Unicode escape, are added by [`Formatter::token`], each in
//! its place. So no rule can forget one, and none can come before or after another token than it did.

use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{
    Comment, CommentMap, Element, Placement, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree,
    TokenId,
};

use crate::document::{Document, DocumentBuilder, IndentKind};
use crate::error::InternalError;
use crate::rewrites::{RewriteKind, spaced_comment};
use crate::rules;
use crate::tokens::{Role, is_comment, is_doc_block, is_line_comment, line_comment_text, role};

/// The line breaks that the file has at a place, of which the layout can keep some.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Breaks {
    #[default]
    None,
    Line,
    /// Two or more, which leave a line empty.
    Blank,
}

impl Breaks {
    fn of(count: u32) -> Self {
        match count {
            0 => Self::None,
            1 => Self::Line,
            _ => Self::Blank,
        }
    }
}

/// Whether an empty line stands between two lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EmptyLine {
    Always,
    /// Where the file has one, or more than one.
    AsInFile,
    /// Only beside a comment that has one there.
    Never,
}

/// What stands on the line so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    /// Nothing.
    Empty,
    /// Comments and nothing else.
    Comments,
    /// A token that is no comment.
    Code,
}

/// The layout of one file, while its rules run.
#[derive(Debug)]
pub(crate) struct Formatter<'t> {
    tree: &'t SyntaxTree,
    settings: &'t FormatterSettings,
    comments: CommentMap,
    document: DocumentBuilder<'t, SyntaxTree>,
    /// The first token of any kind that is not passed yet.
    next: u32,
    /// The first comment that is not passed yet, by its index in the map.
    next_comment: usize,
    /// The line breaks after the last comment. They are added with what comes next, so that they are
    /// after the containers that end at the comment, and do not break those.
    owed: Breaks,
    line: Line,
    /// Whether a rule asked for whitespace since the last token. What is on both sides of a comment
    /// then has a space between.
    is_spaced: bool,
}

impl<'t> Formatter<'t> {
    pub(crate) fn new(tree: &'t SyntaxTree, settings: &'t FormatterSettings) -> Self {
        Self {
            tree,
            settings,
            comments: CommentMap::new(tree),
            document: DocumentBuilder::new(tree),
            next: 0,
            next_comment: 0,
            owed: Breaks::None,
            line: Line::Empty,
            is_spaced: false,
        }
    }

    /// The first token of any kind that is not passed yet.
    #[cfg(test)]
    pub(crate) fn next(&self) -> u32 {
        self.next
    }

    /// The document of the whole file.
    pub(crate) fn finish(self) -> Result<Document, InternalError> {
        self.document.finish()
    }

    /// Adds a node, by the rule of its kind.
    pub(crate) fn node(&mut self, node: SyntaxNode<'t>) {
        rules::node(self, node);
    }

    /// Adds the next token that the grammar reads, with the comments before it that are not added
    /// yet and the comments that trail it.
    ///
    /// The end of the file is no text. For it, only what is before it is added.
    pub(crate) fn token(&mut self, token: SyntaxToken<'t>) {
        let index = token.id().get();
        self.pass_to(index);
        if token.kind() != SyntaxKind::Eof {
            self.document().token(index);
        }
        self.line = Line::Code;
        self.is_spaced = false;
        self.next = index.saturating_add(1);
        self.trailing_comments(token.id());
    }

    /// Adds some tokens as they stand in the file, with everything between them.
    pub(crate) fn copy(&mut self, tokens: Range<u32>) {
        self.pass_to(tokens.start);
        self.document().copy(tokens.clone());
        self.line = Line::Code;
        self.is_spaced = false;
        self.next = tokens.end;
        while let Some(comment) = self.peek_comment()
            && comment.token.get() < tokens.end
        {
            self.next_comment += 1;
        }
        self.trailing_comments(TokenId::new(tokens.end.saturating_sub(1)));
    }

    /// Adds the comments before a token that are not added yet, for a rule that wants them outside a
    /// container that it starts at the token.
    pub(crate) fn comments_before(&mut self, token: SyntaxToken<'t>) {
        self.pass_to(token.id().get());
    }

    /// Adds the comments and the escapes from the next token up to the token at `end`.
    fn pass_to(&mut self, end: u32) {
        while self.next < end {
            let index = self.next;
            // What the grammar reads is left out here, which the count of the document then finds.
            match role(self.tree, index) {
                Role::Escaped => self.document.token(index),
                Role::Text if self.is_comment(index) => self.comment(),
                Role::Text | Role::Layout => {}
            }
            self.next = index.saturating_add(1);
        }
    }

    fn is_comment(&self, index: u32) -> bool {
        let token = self.tree.token(TokenId::new(index));
        token.is_some_and(|token| is_comment(token.kind()))
    }

    fn peek_comment(&self) -> Option<Comment> {
        self.comments.comments().get(self.next_comment).copied()
    }

    /// Adds the comments that trail a token, or a node that ends with it.
    ///
    /// One after a `//` comment that an escaped line terminator ends is on that comment's line in the
    /// file, and on a line of its own in the result, where it leads what follows. So it is left for
    /// that.
    fn trailing_comments(&mut self, token: TokenId) {
        while let Some(comment) = self.peek_comment()
            && comment.placement == Placement::Trailing
            && self.ends_with(comment.element, token)
            && (self.owed == Breaks::None || comment.line_breaks_before > 0)
        {
            self.pass_to(comment.token.get().saturating_add(1));
        }
    }

    fn ends_with(&self, element: Element, token: TokenId) -> bool {
        match element {
            Element::Token(id) => id == token,
            Element::Node(id) => {
                let node = self.tree.node(id);
                node.is_some_and(|node| node.last_token().id() == token)
            }
        }
    }

    /// Adds the next comment, with the line breaks around it that the file has, but for those that
    /// the style decides. `docs/design/format-style.md` has the rules, under "Comments".
    fn comment(&mut self) {
        let Some(comment) = self.peek_comment() else {
            return;
        };
        self.next_comment += 1;
        let Some(token) = self.tree.token(comment.token) else {
            return;
        };
        let is_documentation = is_doc_block(token.kind(), token.text());
        let is_block = !is_documentation && !is_line_comment(Some(token.kind()));
        let is_opening = is_block && self.is_after_opening(token);
        match Breaks::of(comment.line_breaks_before) {
            // A documentation comment is on lines of its own, and so is the second of two comments
            // that start a line.
            Breaks::None if is_documentation || self.line == Line::Comments => self.break_line(),
            Breaks::None if is_opening => {}
            Breaks::None => self.document().space(),
            Breaks::Line => self.break_line(),
            Breaks::Blank => {
                self.document().blank_line();
                self.line = Line::Empty;
            }
        }
        self.comment_text(token);
        let starts_line = self.line != Line::Code;
        if starts_line {
            self.line = Line::Comments;
        }
        self.owed = match Breaks::of(comment.line_breaks_after) {
            // An escaped line terminator can end a line comment, with no line break in the file.
            Breaks::None if is_documentation || is_line_comment(Some(token.kind())) => Breaks::Line,
            // The break that a rule asks for or does not ask for after the code stands.
            _ if is_block && !starts_line && !self.is_after_bracket(token) => Breaks::None,
            Breaks::Blank if is_documentation && !self.is_before_comment(token) => Breaks::Line,
            breaks => breaks,
        };
        let is_spaced = self.is_spaced || is_opening || starts_line;
        if self.owed == Breaks::None && is_spaced && !self.is_before_end(token) {
            self.document().space();
        }
    }

    /// Adds the text of a comment, with a space after its `//` where the style has one.
    fn comment_text(&mut self, token: SyntaxToken<'t>) {
        let index = token.id().get();
        let made = match token.kind() {
            SyntaxKind::LineComment => {
                spaced_comment(line_comment_text(self.tree, index), self.settings)
            }
            _ => None,
        };
        let document = self.document();
        match made {
            Some(text) => {
                document.start_rewrite(
                    RewriteKind::LineCommentSpace,
                    index..index.saturating_add(1),
                );
                document.made(text);
                document.end();
            }
            None => document.token(index),
        }
    }

    /// The token before a comment that is text, another comment included.
    fn text_before(&self, comment: SyntaxToken<'t>) -> Option<SyntaxKind> {
        let previous = SyntaxToken::previous;
        std::iter::successors(previous(comment), |token| previous(*token))
            .find(|token| role(self.tree, token.id().get()) == Role::Text)
            .map(SyntaxToken::kind)
    }

    /// The token after a comment that is text, another comment included.
    fn text_after(&self, comment: SyntaxToken<'t>) -> Option<SyntaxToken<'t>> {
        let next = SyntaxToken::next;
        std::iter::successors(next(comment), |token| next(*token))
            .find(|token| role(self.tree, token.id().get()) == Role::Text)
    }

    /// Whether a comment is right after a `(`, a `.` or a `<`, which has the space after the comment.
    fn is_after_opening(&self, comment: SyntaxToken<'t>) -> bool {
        matches!(
            self.text_before(comment),
            Some(SyntaxKind::LParen | SyntaxKind::Dot | SyntaxKind::Lt)
        )
    }

    /// Whether a comment is right after the bracket that starts a list or a block.
    fn is_after_bracket(&self, comment: SyntaxToken<'t>) -> bool {
        matches!(
            self.text_before(comment),
            Some(SyntaxKind::LParen | SyntaxKind::LBracket | SyntaxKind::LBrace)
        )
    }

    fn is_before_comment(&self, comment: SyntaxToken<'t>) -> bool {
        let after = self.text_after(comment);
        after.is_some_and(|token| is_comment(token.kind()))
    }

    /// Whether a comment is before the `;` that ends something.
    fn is_before_end(&self, comment: SyntaxToken<'t>) -> bool {
        // One that is a declaration of its own is no end.
        self.text_after(comment).is_some_and(|token| {
            token.kind() == SyntaxKind::Semi && token.parent().kind() != SyntaxKind::CompilationUnit
        })
    }

    /// The document, once the line breaks after the last comment are in it.
    fn document(&mut self) -> &mut DocumentBuilder<'t, SyntaxTree> {
        match std::mem::take(&mut self.owed) {
            Breaks::None => {}
            Breaks::Line => self.break_line(),
            Breaks::Blank => {
                self.line = Line::Empty;
                self.document.blank_line();
            }
        }
        &mut self.document
    }

    /// Adds a line break that no rule asked for.
    fn break_line(&mut self) {
        self.document().hard_line();
        self.line = Line::Empty;
    }

    /// Adds one space.
    pub(crate) fn space(&mut self) {
        self.document().space();
        self.is_spaced = true;
    }

    /// Adds a line break.
    pub(crate) fn hard_line(&mut self) {
        self.break_line();
        self.is_spaced = true;
    }

    /// Adds a line break and an empty line.
    pub(crate) fn blank_line(&mut self) {
        self.document().blank_line();
        self.line = Line::Empty;
        self.is_spaced = true;
    }

    /// Starts an indent, which [`end`](Self::end) ends.
    pub(crate) fn start_indent(&mut self, kind: IndentKind) {
        self.document().start_indent(kind);
    }

    /// Ends the innermost container.
    ///
    /// The line breaks after a comment before it stay owed, and are after the container.
    pub(crate) fn end(&mut self) {
        self.document.end();
    }

    /// Ends the line before `token`, which starts what goes on a line of its own.
    ///
    /// A comment after the code before it stays on that line, but for a documentation comment.
    pub(crate) fn line_break_before(&mut self, token: SyntaxToken<'t>, empty: EmptyLine) {
        let mut breaks = self.owed.max(self.breaks_from(self.next));
        while breaks == Breaks::None
            && let Some(comment) = self.peek_comment()
            && comment.token < token.id()
            && !self.is_documentation(comment.token)
        {
            self.pass_to(comment.token.get().saturating_add(1));
            // A line comment ends its line, also when an escaped line terminator ends the comment.
            breaks = self.owed.max(Breaks::of(comment.line_breaks_after));
        }
        match empty {
            EmptyLine::Always => self.blank_line(),
            EmptyLine::AsInFile if breaks == Breaks::Blank => self.blank_line(),
            EmptyLine::AsInFile => self.hard_line(),
            EmptyLine::Never => {
                self.owed = self.owed.min(Breaks::Line);
                self.hard_line();
            }
        }
    }

    fn is_documentation(&self, token: TokenId) -> bool {
        self.tree.token(token).is_some_and(|token| {
            token.kind() == SyntaxKind::DocLineComment || is_doc_block(token.kind(), token.text())
        })
    }

    /// The line breaks in the file from the token at `start` to the next one that is no whitespace.
    fn breaks_from(&self, start: u32) -> Breaks {
        let mut count: u32 = 0;
        for index in start.. {
            let kind = self.tree.token(TokenId::new(index)).map(SyntaxToken::kind);
            match kind {
                Some(SyntaxKind::Whitespace) => {}
                // One that is written as an escape is no line break.
                Some(SyntaxKind::LineTerminator) => {
                    count += u32::from(role(self.tree, index) == Role::Layout);
                }
                _ => break,
            }
        }
        Breaks::of(count)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ferrocup_java_parser::parse;
    use ferrocup_java_version::JavaVersion;
    use ferrocup_text::SourceText;

    use super::*;

    /// Adds some of the tokens that the grammar reads, by their place among them.
    fn added(text: &str, tokens: &[usize]) -> Result<Document, InternalError> {
        let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
        let parsed = parse(&text, JavaVersion::NEWEST).unwrap();
        assert_eq!(parsed.errors, []);
        let read = parsed.tree.tokens().filter(|token| !token.is_skipped());
        let read: Vec<_> = read.collect();
        let settings = FormatterSettings::default();
        let mut formatter = Formatter::new(&parsed.tree, &settings);
        for &token in tokens {
            formatter.token(read[token]);
        }
        formatter.finish()
    }

    /// The comments are never left to a rule, so all that it can do wrong is seen in the tokens.
    #[test]
    fn a_rule_that_is_wrong_makes_no_document() {
        let text = "/* a */ package /* b */ c; // d\n/* e */";
        assert!(added(text, &[0, 1, 2, 3]).is_ok());
        for tokens in [
            &[][..],
            &[0, 1],
            &[0, 1, 3],
            &[1, 2, 3],
            &[0, 1, 1, 2, 3],
            &[0, 2, 1, 3],
        ] {
            assert!(added(text, tokens).is_err(), "{tokens:?}");
        }
    }
}
