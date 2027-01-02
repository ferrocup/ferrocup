//! What the rules add tokens and whitespace to: the document, with the comments put in.
//!
//! A rule adds the tokens that the grammar reads. The comments between two of them, and the
//! whitespace there that is written as a Unicode escape, are added by [`Formatter::token`], each in
//! its place. So no rule can forget one, and none can come before or after another token than it did.

mod braces;
mod modifiers;
mod parts;

use std::cell::{Cell, LazyCell};
use std::collections::{BTreeMap, BTreeSet};
use std::iter::successors;
use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_lexer::continues_name;
use ferrocup_java_syntax::{
    Comment, CommentMap, Element, Placement, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree,
    TokenId,
};
use ferrocup_text::{Offset, TextRange, text_width};

use crate::braces::Braces;
use crate::doc_comments::{self, Draft};
use crate::doc_lines::DocLines;
use crate::document::{Document, DocumentBuilder, EmptyLineId, GroupId, IndentKind};
use crate::error::InternalError;
use crate::imports::Imports;
use crate::regions::Regions;
use crate::removals::Removals;
use crate::rewrites::{
    MadeText, RewriteKind, named_comment, spaced_comment, spans_lines, uppercase_long,
};
use crate::rules;
use crate::strings::Strings;
use crate::text_blocks::TextBlock;
use crate::tokens::{
    Role, is_comment, is_doc_block, is_later_part, is_line_comment, line_comment_text,
    plain_comment_text, role,
};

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
    /// Only after a comment on a line of its own that has one there.
    Never,
}

/// Where the rules are with a region in which formatting is turned off, and that holds code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RegionState {
    /// In no region, or in none that has code.
    Outside,
    /// At the start of a region that is copied, before its first token with code. The last such token is
    /// kept. Up to that, the rules add nothing.
    Before(u32),
    /// After one of those tokens, and before the last.
    In(u32),
    /// After the last, with no code since.
    After,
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
    /// Nothing, if the line breaks where a rule lets it.
    Open,
    /// The same, with comments after that place.
    OpenComments,
}

/// The layout of one file, while its rules run.
#[derive(Debug)]
pub(crate) struct Formatter<'t> {
    tree: &'t SyntaxTree,
    settings: &'t FormatterSettings,
    comments: CommentMap,
    imports: Imports<'t>,
    /// The tokens that are left out.
    removals: Removals,
    /// The statements that are put in braces.
    braces: Braces,
    /// Where formatting is turned off.
    regions: Regions,
    /// The comments of `///` lines that document something.
    doc_lines: DocLines,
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
    /// Whether a block comment of several lines is after the last token on its line.
    has_long_comment: bool,
    /// Whether the last comment was right after an opening, or after another one there.
    follows_opening: bool,
    /// The annotations that are taken for a part of the type after them, by their simple names.
    of_type: Vec<&'static str>,
    /// The group that decides about the empty lines around the field that ended last.
    field_group: Option<GroupId>,
    /// The tokens that are added by themselves, while some are. A comment after them is not added
    /// with them, and an empty line before them is none.
    part: Option<Range<u32>>,
    /// What counts of the line breaks at a place, which is less where an empty line goes.
    most_breaks: Breaks,
    region: RegionState,
    /// The end of what is left out, while only a part of it is passed.
    removal_end: Option<u32>,
    /// The end of what is in the braces that are open, of those that are not in the file.
    braces_end: u32,
    /// The group of the arguments and the body of the enum constant that was added last.
    pub(crate) constant_group: Option<GroupId>,
    /// The pieces of strings that stand for the ones in the file, by the token of the first.
    pieces: BTreeMap<u32, Vec<String>>,
    /// Where the documentation comments start that are not to be filled.
    refused: BTreeSet<Offset>,
    /// The first and the last of some block comments on one line, and whether they go with code after
    /// them.
    comment_run: Cell<Option<((u32, u32), bool)>>,
    /// The comments from one that names an argument up to what stops [`names_what_follows`], and what
    /// that found, which holds for each of them.
    ///
    /// [`names_what_follows`]: Self::names_what_follows
    named_run: Cell<Option<((u32, u32), bool)>>,
    /// The block comment that ended a region last, and whether the first of the comments up to it is right
    /// after an opening.
    region_end: Option<(TokenId, bool)>,
    /// A token at the end of a region, and whether the last code up to it is the bracket that starts a list
    /// or a block.
    code_before: Cell<Option<(TokenId, bool)>>,
}

impl<'t> Formatter<'t> {
    pub(crate) fn new(tree: &'t SyntaxTree, settings: &'t FormatterSettings) -> Self {
        let regions = Regions::of(tree, settings);
        let removals = Removals::plan(tree, settings, &regions);
        let doc_lines = DocLines::of(tree, settings, &regions);
        let imports = if regions.are_before_imports(tree, &removals) {
            Imports::default()
        } else {
            Imports::plan(tree, settings, (&regions, &removals), &doc_lines)
        };
        // The comments of an import that is left out go where the plan of the imports says.
        let braces = Braces::plan(tree, settings, &regions, &removals, &doc_lines);
        let comments = CommentMap::without(tree, removals.tokens());
        let removals = removals.with_imports(tree, imports.removed());
        Self {
            tree,
            settings,
            comments,
            imports,
            removals,
            braces,
            doc_lines,
            regions,
            document: DocumentBuilder::new(tree),
            next: 0,
            next_comment: 0,
            owed: Breaks::None,
            line: Line::Empty,
            is_spaced: false,
            has_long_comment: false,
            follows_opening: false,
            of_type: rules::imported_of_type(tree),
            field_group: None,
            part: None,
            most_breaks: Breaks::Blank,
            region: RegionState::Outside,
            removal_end: None,
            braces_end: u32::MAX,
            constant_group: None,
            pieces: BTreeMap::new(),
            refused: BTreeSet::new(),
            comment_run: Cell::new(None),
            named_run: Cell::new(None),
            region_end: None,
            code_before: Cell::new(None),
        }
    }

    /// Lays out the file as if some strings were written in other pieces, which are given by the token
    /// of the first literal.
    pub(crate) fn with_pieces(mut self, pieces: BTreeMap<u32, Vec<String>>) -> Self {
        self.pieces = pieces;
        self
    }

    /// Lays out the file with some documentation comments only moved, which are given by where they
    /// start: their layouts did not read back.
    pub(crate) fn with_refused(mut self, refused: BTreeSet<Offset>) -> Self {
        self.refused = refused;
        self
    }

    /// Whether an annotation with this simple name is taken for a part of the type after it.
    pub(crate) fn is_of_type(&self, name: &str) -> bool {
        self.of_type.contains(&name)
    }

    /// Whether a token is written right after the one before it, as a part of one word.
    pub(crate) fn is_later_part(&self, token: SyntaxToken<'t>) -> bool {
        is_later_part(self.tree, token.id().get())
    }

    /// The first token of any kind that is not passed yet.
    #[cfg(test)]
    pub(crate) fn next(&self) -> u32 {
        self.next
    }

    /// The document of the whole file.
    pub(crate) fn finish(self) -> Result<Document, InternalError> {
        let mut document = self.document.finish()?;
        let markers = [&self.settings.off_marker, &self.settings.on_marker];
        document.cut_comments = Some(markers.into_iter().cloned().collect());
        Ok(document)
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
        if self.skip(index) {
            return;
        }
        if token.kind() != SyntaxKind::Eof {
            self.document();
            match self.uppercase_long(token) {
                Some(text) => self.made(index, RewriteKind::LongSuffix, text),
                None => self.document.token(index),
            }
        }
        self.after_text(index.saturating_add(1));
        self.trailing_comments(token.id());
    }

    /// Whether the code up to the token at `last` is in a region that was copied. The last code of the region
    /// ends that.
    fn skip(&mut self, last: u32) -> bool {
        let (RegionState::Before(end) | RegionState::In(end)) = self.region else {
            return false;
        };
        self.region = RegionState::In(end);
        if last >= end {
            self.region = RegionState::After;
            self.document.set_in_region(false);
            self.pass_escapes();
            self.trailing_comments(TokenId::new(last));
        }
        true
    }

    /// Whether the rules go through a region that is copied already, so that nothing is added.
    const fn is_skipping(&self) -> bool {
        matches!(self.region, RegionState::Before(_) | RegionState::In(_))
    }

    /// Goes on after the code before the token at `next`, which was added.
    fn after_text(&mut self, next: u32) {
        self.region = RegionState::Outside;
        self.line = Line::Code;
        self.is_spaced = false;
        self.has_long_comment = false;
        self.follows_opening = false;
        self.next = next;
        self.pass_escapes();
    }

    /// Adds some tokens as they stand in the file, with everything between them.
    pub(crate) fn copy(&mut self, tokens: Range<u32>) {
        self.pass_to(tokens.start);
        if self.skip(tokens.end.saturating_sub(1)) {
            return;
        }
        self.document().copy(tokens.clone());
        self.line = Line::Code;
        self.is_spaced = false;
        self.has_long_comment = false;
        self.follows_opening = false;
        self.next = tokens.end;
        while let Some(comment) = self.peek_comment()
            && comment.token.get() < tokens.end
        {
            self.next_comment += 1;
        }
        self.pass_escapes();
        self.trailing_comments(TokenId::new(tokens.end.saturating_sub(1)));
    }

    /// Adds a text block, with its content moved where that may be done.
    pub(crate) fn text_block(&mut self, token: SyntaxToken<'t>) {
        let index = token.id().get();
        let range = index..index.saturating_add(1);
        let Some(block) = TextBlock::new(self.tree.text(), token.range()) else {
            return self.copy(range);
        };
        self.pass_to(index);
        if self.skip(index) {
            return;
        }
        self.document();
        self.document
            .start_rewrite(RewriteKind::TextBlock, range.clone());
        self.document.text_block(block);
        self.document.end();
        self.after_text(range.end);
        self.trailing_comments(token.id());
    }

    /// The string literals from one token to another, when they may be cut again.
    pub(crate) fn strings(&self, first: SyntaxToken<'t>, last: SyntaxToken<'t>) -> Option<Strings> {
        let literals = self.neighbours(first, last)?;
        let start = first.id().get();
        let mut strings = Strings::new(self.tree.text(), start, &literals)?;
        if let Some(pieces) = self.pieces.get(&start) {
            strings.set_pieces(pieces.clone());
            return Some(strings);
        }
        strings.can_change().then_some(strings)
    }

    /// The ranges of the string literals from one token to another, when nothing but a `+` and layout is
    /// between two, formatting is not turned off for any, and strings are to be cut.
    pub(crate) fn neighbours(
        &self,
        first: SyntaxToken<'t>,
        last: SyntaxToken<'t>,
    ) -> Option<Vec<TextRange>> {
        let (start, end) = (first.id().get(), last.id().get().saturating_add(1));
        if !self.settings.reflow_strings || self.regions.touch(&(start..end)) {
            return None;
        }
        let mut literals = Vec::new();
        for index in start..end {
            match self.tree.token(TokenId::new(index)) {
                Some(token) if token.kind() == SyntaxKind::StringLiteral => {
                    literals.push(token.range());
                }
                Some(token) if token.kind() == SyntaxKind::Plus => {}
                _ if role(self.tree, index) == Role::Layout => {}
                _ => return None,
            }
        }
        Some(literals)
    }

    /// How many pieces an expression is written in that is a string literal, or such ones joined by `+`,
    /// which may be cut again. It is none for any other.
    pub(crate) fn pieces_of(&self, expression: SyntaxNode<'t>) -> Option<usize> {
        let first = expression.first_token();
        let literals = self.neighbours(first, expression.last_token())?;
        let pieces = self.pieces.get(&first.id().get());
        Some(pieces.map_or(literals.len(), Vec::len))
    }

    /// Adds the string literals up to the token `last`, for the printer to cut again.
    pub(crate) fn add_strings(&mut self, strings: Strings, last: SyntaxToken<'t>) {
        let (first, last) = (strings.first(), last.id().get());
        self.pass_to(first);
        if self.skip(last) {
            return;
        }
        self.document();
        let end = last.saturating_add(1);
        self.document
            .start_rewrite(RewriteKind::Strings, first..end);
        self.document.strings(strings);
        self.document.end();
        self.after_text(end);
        self.trailing_comments(TokenId::new(last));
    }

    /// Adds the comments before a token that are not added yet, for a rule that wants them outside a
    /// container that it starts at the token.
    pub(crate) fn comments_before(&mut self, token: SyntaxToken<'t>) {
        self.pass_to(token.id().get());
        self.document();
    }

    /// Whether a comment is before a token that is not added yet.
    pub(crate) fn has_comments_before(&self, token: SyntaxToken<'t>) -> bool {
        self.peek_comment()
            .is_some_and(|comment| comment.token < token.id())
    }

    /// Whether a line comment ends the line so far.
    pub(crate) fn ends_in_line_comment(&self) -> bool {
        self.document.owes_break()
    }

    /// Adds the line comments that are before a token, and ends the line after them at a continuation, so
    /// that the token is there. Nothing is done when there is no such comment.
    pub(crate) fn continue_after_comments(&mut self, token: SyntaxToken<'t>) {
        if self.is_skipping() {
            return;
        }
        let is_before =
            self.has_comments_before(token) && self.has_only_line_comments_before(token);
        // A block comment stays before the token, on its line.
        let has_block =
            self.has_comments_before(token) && !self.has_only_line_comments_before(token);
        if is_before || self.ends_in_line_comment() {
            self.indent(IndentKind::Continuation, |f| {
                f.comments_before(token);
                if !has_block {
                    f.hard_line();
                }
            });
        }
    }

    /// Whether a region in which formatting is turned off has something of a node.
    pub(crate) fn has_region(&self, node: SyntaxNode<'t>) -> bool {
        let (first, last) = (node.first_token().id(), node.last_token().id());
        self.regions
            .touch(&(first.get()..last.get().saturating_add(1)))
    }

    /// Whether a token is in such a region, but is not the first of it.
    pub(crate) fn is_inside_region(&self, token: SyntaxToken<'t>) -> bool {
        self.regions.is_inside(token.id().get())
    }

    /// Whether each comment from here up to the token at `token` leaves the lines of a fill the same
    /// the next time. A `//` comment that documents nothing does. So does a short block comment of one
    /// line that is right after a `(` or a `,` and before what it leads, on its line after a `(`, as the lines break before it
    /// and not after it. Any other can come to be on a line of its own, and the list would then not be
    /// filled. One that names an argument keeps the list from being filled, as google-java-format
    /// 2.0.0 does.
    pub(crate) fn has_only_comments_to_fill_with(&self, token: SyntaxToken<'t>) -> bool {
        let comments = self.comments.comments().get(self.next_comment..);
        let before = comments
            .unwrap_or_default()
            .iter()
            .take_while(|comment| comment.token < token.id())
            .filter_map(|comment| self.tree.token(comment.token));
        before.into_iter().all(|comment| {
            let leads = || {
                let is_next =
                    |token: &SyntaxToken<'t>| !token.is_skipped() || is_comment(token.kind());
                let previous = std::iter::successors(comment.previous(), |token| token.previous());
                let next = std::iter::successors(comment.next(), |token| token.next());
                let opening = previous.clone().find(is_next).map(SyntaxToken::kind);
                let mut on_the_line = next
                    .clone()
                    .take_while(|token| token.is_skipped())
                    .map(SyntaxToken::kind);
                let is_at_end = on_the_line.any(|kind| kind == SyntaxKind::LineTerminator);
                let is_before_item = next.clone().find(is_next).is_some_and(|next| {
                    !is_comment(next.kind())
                        && !matches!(next.kind(), SyntaxKind::RParen | SyntaxKind::Comma)
                });
                // The lines break after a `(` that is before it, so one that ends its line there
                // would come to be alone on one.
                match opening {
                    Some(SyntaxKind::LParen) => is_before_item && !is_at_end,
                    Some(SyntaxKind::Comma) => is_before_item,
                    _ => false,
                }
            };
            self.is_plain_line_comment(comment)
                || comment.kind() == SyntaxKind::BlockComment
                    && !comment.text().contains(['\n', '\r'])
                    && text_width(comment.text()) <= usize::from(self.settings.line_width) / 4
                    // `/* name= */`, however it is written (`named_comment`).
                    && !comment.text().strip_suffix("*/").is_some_and(|text| {
                        text.trim_end().ends_with('=')
                    })
                    && leads()
        })
    }

    /// Whether the comments from here up to the token at `token` are all line comments that document
    /// nothing. Any other can break the lines of a fill, which would then not be the same the next time.
    pub(crate) fn has_only_line_comments_before(&self, token: SyntaxToken<'t>) -> bool {
        let comments = self.comments.comments().get(self.next_comment..);
        let of = |comment: &Comment| self.tree.token(comment.token);
        comments
            .unwrap_or_default()
            .iter()
            .take_while(|comment| comment.token < token.id())
            .all(|comment| of(comment).is_some_and(|token| self.is_plain_line_comment(token)))
    }

    /// Whether a token is a comment that goes on to the end of its line and documents nothing. One of `///`
    /// that documents nothing is laid out as one of `//` is.
    pub(crate) fn is_plain_line_comment(&self, token: SyntaxToken<'t>) -> bool {
        is_line_comment(Some(token.kind())) && !self.doc_lines.documents(token)
    }

    /// The width of a line comment, as it is laid out.
    pub(crate) fn line_comment_width(&self, comment: SyntaxToken<'t>) -> usize {
        let text = if self.is_plain_line_comment(comment) {
            plain_comment_text(self.tree, comment.id().get())
        } else {
            line_comment_text(self.tree, comment.id().get())
        };
        let made = spaced_comment(text, self.settings);
        text_width(made.as_ref().map_or(text, MadeText::as_str))
    }

    /// Whether the next token starts a line because of a comment before it, when those comments are
    /// added.
    pub(crate) fn starts_line(&self) -> bool {
        matches!(self.line, Line::Empty | Line::Comments)
    }

    /// Whether the last thing on the line is a comment that is at its start, or can come to be there.
    pub(crate) fn is_beside_comment(&self) -> bool {
        self.owed == Breaks::None && matches!(self.line, Line::Comments | Line::OpenComments)
    }

    /// Adds the comments and the escapes from the next token up to the token at `end`.
    fn pass_to(&mut self, end: u32) {
        if self.is_skipping() {
            return;
        }
        while self.next < end {
            let index = self.next;
            if let Some((tokens, kind)) = self.removals.starting_at(index) {
                if kind == RewriteKind::LambdaParentheses {
                    self.start_lambda_parentheses();
                    continue;
                }
                self.start_removal(tokens, kind);
            }
            if let Some(removal_end) = self.removal_end {
                self.remove_up_to(end, removal_end);
                continue;
            }
            // What the grammar reads is left out here, which the count of the document then finds.
            self.next = index.saturating_add(1);
            match role(self.tree, index) {
                Role::Escaped => self.document.token(index),
                // This goes to the end of a region.
                Role::Text if self.is_comment(index) => self.comment(),
                Role::Text | Role::Layout => {}
            }
            // A comment of several tokens, or a region, is passed whole.
            self.next = self.next.max(index.saturating_add(1));
        }
        // Those after a region are after the containers that end in it.
        if !self.is_skipping() {
            self.pass_escapes();
        }
    }

    /// Adds the escapes between the last text and the next. They are right after the text before
    /// them, so that the line breaks that the layout then adds are always on the same side of them. What
    /// is left out there is no text.
    fn pass_escapes(&mut self) {
        loop {
            while self.next < self.braces_end && self.is_space(self.next) {
                if role(self.tree, self.next) == Role::Escaped {
                    self.document.token(self.next);
                }
                self.next = self.next.saturating_add(1);
            }
            if !self.remove_next() {
                break;
            }
        }
    }

    fn is_space(&self, index: u32) -> bool {
        let token = self.tree.token(TokenId::new(index));
        token.is_some_and(|token| {
            matches!(
                token.kind(),
                SyntaxKind::Whitespace | SyntaxKind::LineTerminator
            )
        })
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
    /// One that starts a line is left for the next token, so that the line break before it is not in a
    /// container that ends here. One after a `//` comment that an escaped line terminator ends starts
    /// a line in the result, so it is left as well.
    fn trailing_comments(&mut self, token: TokenId) {
        while self.owed == Breaks::None
            && !self.is_skipping()
            && let Some(comment) = self.peek_comment()
            && comment.token.get() < self.braces_end
            // One before a statement that is put in braces is in them.
            && !self
                .braces
                .open_between(Some(token.get()), comment.token.get())
            && self
                .part
                .as_ref()
                .is_none_or(|part| comment.token.get() < part.end)
        {
            // Those beside the comment that ends a region stay there, whatever they belong to.
            let is_beside_region = self
                .regions
                .touch(&(token.get()..token.get().saturating_add(1)))
                && self.has_only_layout_to(comment.token);
            let is_trailing = (is_beside_region
                || comment.placement == Placement::Trailing
                    && !self.names_what_follows(comment)
                    && self.ends_with(comment.element, token)
                || self.trails_as_plain(comment, token))
                && self.breaks_at(comment.token.get()) == Breaks::None
                && !self.is_documentation(comment.token);
            let last = if is_trailing {
                Some(comment.token)
            } else {
                self.long_comment_after(token)
            };
            // The comment can be far away. What is right before it is looked at only when it is near, and
            // not after each token up to there.
            let Some(last) = last.filter(|_| !self.starts_a_list(comment)) else {
                break;
            };
            self.pass_to(last.get().saturating_add(1));
        }
    }

    /// Whether a comment is a `///` that documents nothing, right after the code that ends with `last`. From
    /// Java 23 the map has it lead what follows, as documentation does, where it has a `//` trail that code.
    fn trails_as_plain(&self, comment: Comment, last: TokenId) -> bool {
        let Some(token) = self.tree.token(comment.token) else {
            return false;
        };
        if token.kind() != SyntaxKind::DocLineComment {
            return false;
        }
        // One after a comment of several lines in the file does not trail, whatever that is written as.
        let before = successors(token.previous(), |token| token.previous());
        let code = before
            .take_while(|token| !token.is_skipped() || !token.text().contains(['\n', '\r']))
            .find(|token| !token.is_skipped());
        comment.placement == Placement::Leading
            && self.has_only_layout_to(comment.token)
            // After an import that is left out, the plan of the imports says where it goes.
            && code.and_then(|code| self.removals.last_kept(code.id().get())) == Some(last.get())
    }

    /// Whether a comment is `/* name= */` with something after it that it can lead, so that it trails
    /// what is before it only because a line ends there. The layout takes that line end out, and the
    /// next time the comment leads what follows: code or a line comment. A sign that closes or
    /// separates, and a marker of a region, it cannot lead.
    fn names_what_follows(&self, comment: Comment) -> bool {
        let start = comment.token.get();
        let Some(token) = self.tree.token(comment.token) else {
            return false;
        };
        if !self.names_argument(token.text()) {
            return false;
        }
        if let Some(((first, end), names)) = self.named_run.get()
            && (first..end).contains(&start)
        {
            return names;
        }
        let is_marker = |token: SyntaxToken<'t>| {
            let index = token.id().get();
            self.regions.touch(&(index..index.saturating_add(1)))
        };
        let after = successors(token.next(), |token| token.next()).find(|token| {
            #[cfg(test)]
            crate::work::add(1);
            !token.is_skipped()
                || is_comment(token.kind()) && (!is_block_comment(*token) || is_marker(*token))
        });
        let names = after.is_some_and(|after| {
            !is_marker(after)
                && !matches!(
                    after.kind(),
                    SyntaxKind::Eof
                        | SyntaxKind::RParen
                        | SyntaxKind::Semi
                        | SyntaxKind::Comma
                        | SyntaxKind::RBracket
                        | SyntaxKind::RBrace
                        | SyntaxKind::Gt
                )
        });
        let end = after.map_or(u32::MAX, |after| after.id().get());
        self.named_run.set(Some(((start, end), names)));
        names
    }

    /// Whether a comment is right after the bracket that starts a list or a block, and is no line
    /// comment. It goes where the first item goes.
    fn starts_a_list(&self, comment: Comment) -> bool {
        self.tree.token(comment.token).is_some_and(|token| {
            !is_line_comment(Some(token.kind()))
                && (self.is_after_bracket(token) || self.is_after_region_with_bracket(token))
        })
    }

    /// The first block comment of several lines that stays on the line of `token`, with nothing but
    /// block comments between the two.
    ///
    /// The code after it starts at another column, which only a group that starts after it knows. So
    /// it is always added with the token before it, whatever it belongs to.
    fn long_comment_after(&self, token: TokenId) -> Option<TokenId> {
        if self.line != Line::Code {
            return None;
        }
        // What comes after one of these is on a line of its own, or can be. It is asked for a comment
        // only, because the answer goes up the tree and this is called for every token.
        let ends_something = LazyCell::new(|| {
            self.tree.token(token).is_some_and(|token| {
                matches!(
                    token.kind(),
                    SyntaxKind::Comma | SyntaxKind::Semi | SyntaxKind::LBrace | SyntaxKind::RBrace
                ) || self.ends_line(token)
            })
        });
        let mut start = self.next;
        for comment in self.comments.comments().get(self.next_comment..)? {
            let index = comment.token.get();
            let text = self.tree.token(comment.token)?;
            let is_block =
                text.kind() == SyntaxKind::BlockComment && !is_doc_block(text.kind(), text.text());
            let is_next = (start..index).all(|index| role(self.tree, index) == Role::Layout);
            let is_region = self.regions.starting_at(index).is_some();
            if !is_block || !is_next || is_region {
                return None;
            }
            let is_on_line = self.breaks_at(index) == Breaks::None
                || (!*ends_something
                    && !self.has_long_comment
                    && self.goes_with_what_follows(text));
            if !is_on_line {
                return None;
            }
            if self.spans_lines(text.text()) {
                return Some(comment.token);
            }
            start = index.saturating_add(1);
        }
        None
    }

    /// Whether a token ends a constant of an enum, or an annotation of a package. Each is on a line of
    /// its own, and no sign ends it.
    fn ends_line(&self, token: SyntaxToken<'t>) -> bool {
        successors(Some(token.parent()), |node| node.parent())
            .take_while(|node| self.is_last_of(token.id(), *node))
            .any(|node| match node.kind() {
                SyntaxKind::EnumConstant => true,
                SyntaxKind::Annotation => {
                    let parent = node.parent().map(SyntaxNode::kind);
                    parent == Some(SyntaxKind::PackageDecl)
                }
                _ => false,
            })
    }

    fn ends_with(&self, element: Element, token: TokenId) -> bool {
        match element {
            Element::Token(id) => id == token,
            Element::Node(id) => {
                let node = self.tree.node(id);
                node.is_some_and(|node| self.is_last_of(token, node))
            }
        }
    }

    /// Whether a comment is on several lines in what is written.
    pub(crate) fn spans_lines(&self, comment: &str) -> bool {
        spans_lines(comment, self.tree.version(), self.settings)
    }

    /// Whether a comment is written as `/* name= */`, which names the argument after it. It is asked
    /// of the text that is written, so that a second run finds the same.
    fn names_argument(&self, comment: &str) -> bool {
        let version = self.tree.version();
        let made = named_comment(comment, version, self.settings);
        let written = made.as_ref().map_or(comment, MadeText::as_str);
        let text = written
            .strip_prefix("/*")
            .and_then(|text| text.strip_suffix("*/"));
        let name = text.and_then(|text| text.trim().strip_suffix('='));
        name.is_some_and(|name| {
            !name.is_empty() && name.chars().all(|part| continues_name(part, version))
        })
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
        // Each of several comments after an opening is as the first is.
        let is_opening = is_block
            && (self.is_after_opening(token)
                || (self.follows_opening && self.is_after_comment(token)));
        self.follows_opening = is_opening;
        let region = self.regions.starting_at(comment.token.get());
        let filled = self
            .doc_lines
            .draft_at(self.tree, token, self.settings.sort_doc_tags)
            .filter(|(_, comment)| !self.refused.contains(&comment.start()))
            .filter(|(last, _)| self.part.as_ref().is_none_or(|part| *last < part.end));
        let copied = self
            .doc_lines
            .copied_from(token.id())
            .filter(|last| self.part.as_ref().is_none_or(|part| last.get() < part.end));
        let last = filled.as_ref().map(|(last, _)| TokenId::new(*last));
        let last = last.or(copied);
        let last = last.and_then(|last| self.tree.token(last)).unwrap_or(token);
        let end = region
            .as_ref()
            .map_or(last.id().get().saturating_add(1), |region| region.end);
        let after = self.breaks_at(end);
        let is_inside =
            self.owed == Breaks::None && !matches!(self.line, Line::Empty | Line::Comments);
        let before = match self.breaks_at(comment.token.get()) {
            // One that only starts a line of the file goes where the code after it goes. After a
            // comment of several lines it does not: the width up to the comment would be another one
            // the next time.
            _ if is_block
                && is_inside
                && !self.has_long_comment
                && self.goes_with_what_follows(token) =>
            {
                Breaks::None
            }
            breaks => breaks,
        };
        match before {
            // A documentation comment is on lines of its own, and so is the second of two comments
            // that start a line.
            Breaks::None if is_documentation || self.line == Line::Comments => self.break_line(),
            Breaks::None if self.line == Line::OpenComments => self.document().line(),
            Breaks::None if is_opening || self.line == Line::Open => {}
            Breaks::None => self.document().space(),
            Breaks::Line => self.break_line(),
            Breaks::Blank => {
                self.document().blank_line();
                self.start_line();
            }
        }
        if let Some(region) = region {
            return self.region(region, after);
        }
        match filled {
            Some((last, filled)) => {
                self.filled(comment.token.get()..last.saturating_add(1), filled);
            }
            None if copied.is_some() => {
                let lines = comment.token.get()..end;
                self.pass_comments(lines.end);
                // The last of them can start a line of the file where the first is after code.
                let is_line_end = |index: u32| {
                    let kind = self.tree.token(TokenId::new(index)).map(SyntaxToken::kind);
                    kind == Some(SyntaxKind::LineTerminator)
                        && role(self.tree, index) == Role::Layout
                };
                if lines.clone().any(is_line_end) {
                    self.line = Line::Comments;
                }
                self.document().copy(lines);
            }
            None => self.comment_text(token),
        }
        self.has_long_comment |= is_inside && is_block && self.spans_lines(token.text());
        let starts_line = matches!(self.line, Line::Empty | Line::Comments);
        self.line = match self.line {
            Line::Empty | Line::Comments => Line::Comments,
            Line::Open | Line::OpenComments => Line::OpenComments,
            Line::Code => Line::Code,
        };
        self.owed = match after {
            // An escaped line terminator can end a line comment, with no line break in the file.
            Breaks::None if is_documentation || is_line_comment(Some(token.kind())) => Breaks::Line,
            // The break that a rule asks for or does not ask for after the code stands.
            _ if is_block && !starts_line && !self.is_after_bracket(token) => Breaks::None,
            // Where an empty line stays, a rule asks for it.
            Breaks::Blank
                if (is_documentation || (!is_block && !starts_line))
                    && !self.is_before_comment(last) =>
            {
                Breaks::Line
            }
            breaks => breaks,
        };
        let is_spaced = self.is_spaced || is_opening || starts_line;
        if self.owed == Breaks::None && is_spaced && !self.is_before_end(token) {
            self.document().space();
        }
    }

    /// Copies a region in which formatting is turned off, once the whitespace before it is added. The rules go
    /// on through its code and add nothing of it. `after` is the line breaks after it in the file.
    ///
    /// What comes after it is laid out as after the comment that ends it.
    fn region(&mut self, region: Range<u32>, after: Breaks) {
        let is_code = |index: &u32| {
            let token = self.tree.token(TokenId::new(*index));
            token.is_some_and(|token| !token.is_skipped())
        };
        let last_code = region.clone().rfind(is_code);
        let last = region.end.saturating_sub(1);
        self.next = region.end;
        let comments = self.comments.comments();
        self.next_comment = comments.partition_point(|comment| comment.token.get() < region.end);
        self.document().copy_region(region.clone());
        if let Some(last_code) = last_code {
            self.region = RegionState::Before(last_code);
        }
        self.document.set_in_region(last_code.is_some());
        self.has_long_comment = false;
        let Some(last) = self.tree.token(TokenId::new(last)) else {
            return;
        };
        // Whether only comments are before it on its line, which the file says up to the start of the region.
        let mut before = successors(Some(last), |token| token.previous());
        let before = before.find(|token| {
            token.id().get() <= region.start
                || !token.is_skipped()
                || token.kind() == SyntaxKind::LineTerminator
        });
        let starts_line = match before {
            Some(before) if before.id().get() > region.start => before.is_skipped(),
            _ => matches!(self.line, Line::Empty | Line::Comments),
        };
        self.line = match self.line {
            _ if starts_line => Line::Comments,
            Line::Open | Line::OpenComments if last_code.is_none() => Line::OpenComments,
            _ => Line::Code,
        };
        let is_block = !is_line_comment(Some(last.kind()));
        let after = match after {
            // The printer breaks the line there, and the next run finds that break in the file.
            Breaks::None if self.is_before_block_at_margin(last) => Breaks::Line,
            breaks => breaks,
        };
        self.owed = match after {
            Breaks::None if !is_block => Breaks::Line,
            // The second of two comments that start a line is on one of its own. The line is broken after
            // the containers that end in the region.
            Breaks::None if starts_line && self.is_before_comment(last) => Breaks::Line,
            _ if is_block && !starts_line && !self.is_after_bracket(last) => Breaks::None,
            Breaks::Blank if !is_block && !starts_line && !self.is_before_comment(last) => {
                Breaks::Line
            }
            breaks => breaks,
        };
        let is_opening = is_block && self.starts_after_opening(last);
        self.follows_opening = is_opening;
        self.is_spaced &= last_code.is_none();
        if self.owed == Breaks::None
            && (self.is_spaced || is_opening || starts_line)
            && !self.is_before_end(last)
        {
            self.document().space();
        }
    }

    /// Adds the text of a comment: that of a documentation comment laid out, while the option for it is
    /// on, with a space after a `//` where the style has one, and a name before an argument as the style
    /// writes it.
    fn comment_text(&mut self, token: SyntaxToken<'t>) {
        let index = token.id().get();
        let range = index..index.saturating_add(1);
        let is_filled = self.settings.format_doc_comments
            && is_doc_block(token.kind(), token.text())
            && !self.regions.touch(&range);
        if is_filled
            && !self.refused.contains(&token.range().start())
            && let Some(comment) = doc_comments::draft(
                self.tree.text(),
                token.range(),
                self.tree.version(),
                self.settings.sort_doc_tags,
            )
        {
            self.filled(range, comment);
            return;
        }
        let made = match token.kind() {
            SyntaxKind::LineComment => {
                spaced_comment(plain_comment_text(self.tree, index), self.settings)
                    .map(|text| (RewriteKind::LineCommentSpace, text))
            }
            SyntaxKind::BlockComment => {
                named_comment(token.text(), self.tree.version(), self.settings)
                    .map(|text| (RewriteKind::NameComment, text))
            }
            _ => None,
        };
        self.document();
        match made {
            Some((kind, text)) => self.made(index, kind, text),
            None if self.is_plain_line_comment(token) => self.document.plain_comment(index),
            None => self.document.token(index),
        }
    }

    /// Adds the layout of the documentation comment that some tokens are, and passes those.
    fn filled(&mut self, tokens: Range<u32>, comment: Draft) {
        self.pass_comments(tokens.end);
        self.document()
            .start_rewrite(RewriteKind::DocComment, tokens);
        self.document.filled(comment);
        self.document.end();
    }

    /// Goes on at the token at `end`, after the comments before it, which are added together.
    fn pass_comments(&mut self, end: u32) {
        self.next = self.next.max(end);
        while self
            .peek_comment()
            .is_some_and(|comment| comment.token.get() < end)
        {
            self.next_comment += 1;
        }
    }

    /// Adds other text for the token at `index`.
    fn made(&mut self, index: u32, kind: RewriteKind, text: MadeText) {
        self.document
            .start_rewrite(kind, index..index.saturating_add(1));
        self.document.made(text);
        self.document.end();
    }

    /// What a token is written as when it is a `long` literal whose suffix has to change.
    fn uppercase_long(&self, token: SyntaxToken<'t>) -> Option<MadeText> {
        let index = token.id().get();
        let is_changed = token.kind() == SyntaxKind::LongLiteral
            && self.settings.uppercase_long_suffix
            && !self.regions.touch(&(index..index.saturating_add(1)));
        is_changed.then(|| uppercase_long(token.text())).flatten()
    }

    /// Whether some tokens have one that the grammar reads.
    fn has_code(&self, tokens: Range<u32>) -> bool {
        tokens.into_iter().any(|index| {
            let token = self.tree.token(TokenId::new(index));
            token.is_some_and(|token| !token.is_skipped())
        })
    }

    /// The token before a comment that is text, another comment included.
    fn text_before(&self, comment: SyntaxToken<'t>) -> Option<SyntaxToken<'t>> {
        let previous = SyntaxToken::previous;
        successors(previous(comment), |token| previous(*token))
            .find(|token| self.is_text(token.id().get()))
    }

    /// The token after a comment that is text, another comment included.
    fn text_after(&self, comment: SyntaxToken<'t>) -> Option<SyntaxToken<'t>> {
        let next = SyntaxToken::next;
        successors(next(comment), |token| next(*token)).find(|token| self.is_text(token.id().get()))
    }

    /// Whether the token at `index` is text of the result.
    fn is_text(&self, index: u32) -> bool {
        #[cfg(test)]
        crate::work::add(1);
        role(self.tree, index) == Role::Text && !self.is_left_out(index)
    }

    /// Whether a comment is right after a `(`, a `.` or the `<` of a list, which has the space after the
    /// comment.
    fn is_after_opening(&self, comment: SyntaxToken<'t>) -> bool {
        self.text_before(comment)
            .is_some_and(|before| match before.kind() {
                SyntaxKind::LParen | SyntaxKind::Dot => true,
                _ => starts_type_list(before),
            })
    }

    /// Whether the first of the comments that end with the one that ends a region is right after such an
    /// opening. Each of several comments there is as the first is.
    fn starts_after_opening(&mut self, end: SyntaxToken<'t>) -> bool {
        let mut first = end;
        let is_opening = loop {
            // The comments before the end of the last region were gone through for that one.
            if let Some((known, is_opening)) = self.region_end
                && known == first.id()
            {
                break is_opening;
            }
            match self.text_before(first) {
                Some(before) if is_comment(before.kind()) => first = before,
                _ => break self.is_after_opening(first),
            }
        };
        self.region_end = Some((end.id(), is_opening));
        is_opening
    }

    /// Whether a comment is right after the bracket that starts a list or a block.
    fn is_after_bracket(&self, comment: SyntaxToken<'t>) -> bool {
        let before = self.text_before(comment);
        let previous = before.map(|before| before.id().get());
        if self.braces.open_between(previous, comment.id().get()) {
            return true;
        }
        before.is_some_and(is_bracket)
    }

    /// Whether a comment is right after a region whose last code is such a bracket.
    fn is_after_region_with_bracket(&self, comment: SyntaxToken<'t>) -> bool {
        let Some(end) = self.text_before(comment) else {
            return false;
        };
        if !self.is_inside_region(end) {
            return false;
        }
        // What is before the last token that this was asked for was gone through for that one.
        let known = self.code_before.get();
        let mut before = successors(Some(end), |token| token.previous());
        let is_after_bracket = before.find_map(|token| {
            #[cfg(test)]
            crate::work::add(1);
            let known = known.filter(|(known, _)| *known == token.id());
            known
                .map(|(_, is_after_bracket)| is_after_bracket)
                .or_else(|| (!token.is_skipped()).then(|| is_bracket(token)))
        });
        let is_after_bracket = is_after_bracket.unwrap_or_default();
        self.code_before.set(Some((end.id(), is_after_bracket)));
        is_after_bracket
    }

    fn is_after_comment(&self, comment: SyntaxToken<'t>) -> bool {
        let before = self.text_before(comment);
        before.is_some_and(|token| is_comment(token.kind()))
    }

    fn is_before_comment(&self, comment: SyntaxToken<'t>) -> bool {
        let after = self.text_after(comment);
        after.is_some_and(|token| is_comment(token.kind()))
    }

    /// Whether a text block that starts a line at the left margin is right after a comment.
    fn is_before_block_at_margin(&self, comment: SyntaxToken<'t>) -> bool {
        self.text_after(comment)
            .filter(|after| after.kind() == SyntaxKind::TextBlock)
            .and_then(|after| TextBlock::new(self.tree.text(), after.range()))
            .is_some_and(|block| block.is_at_margin())
    }

    /// Whether code is after a block comment, on its line, with nothing but block comments between
    /// the two. The answer is the same for each of those, so it is kept for them.
    fn goes_with_what_follows(&self, comment: SyntaxToken<'t>) -> bool {
        if let Some((run, goes)) = self.comment_run.get()
            && (run.0..=run.1).contains(&comment.id().get())
        {
            return goes;
        }
        let mut last = comment;
        let goes = loop {
            let is_last = self.breaks_at(last.id().get().saturating_add(1)) != Breaks::None;
            match self.text_after(last) {
                _ if is_last => break false,
                Some(after) if is_block_comment(after) => last = after,
                Some(after) => break !is_comment(after.kind()) && after.kind() != SyntaxKind::Eof,
                None => break false,
            }
        };
        let run = (comment.id().get(), last.id().get());
        self.comment_run.set(Some((run, goes)));
        goes
    }

    /// Whether a comment is before the `;` that ends something.
    fn is_before_end(&self, comment: SyntaxToken<'t>) -> bool {
        let ends = |token: SyntaxToken<'t>| match token.parent().kind() {
            // One that is a declaration, a member or a statement of its own is no end.
            SyntaxKind::CompilationUnit
            | SyntaxKind::ClassBody
            | SyntaxKind::EnumBody
            | SyntaxKind::EmptyStmt => false,
            // The parts between those of a `for` can be left out.
            SyntaxKind::ForStmt => {
                let mut before = successors(token.previous(), |token| token.previous());
                let before = before.find(|token| !token.is_skipped());
                before.is_none_or(|before| before.parent() != token.parent())
            }
            _ => true,
        };
        self.text_after(comment)
            .is_some_and(|token| token.kind() == SyntaxKind::Semi && ends(token))
    }

    /// The document, once the line breaks after the last comment are in it.
    fn document(&mut self) -> &mut DocumentBuilder<'t, SyntaxTree> {
        if self.is_skipping() {
            // It is made after the region.
            return &mut self.document;
        }
        match std::mem::take(&mut self.owed) {
            Breaks::None => {}
            Breaks::Line => self.break_line(),
            Breaks::Blank => {
                self.start_line();
                self.document.blank_line();
            }
        }
        &mut self.document
    }

    /// Keeps that nothing is on the line.
    fn start_line(&mut self) {
        self.line = Line::Empty;
        self.has_long_comment = false;
    }

    /// Adds a line break that no rule asked for.
    fn break_line(&mut self) {
        if self.is_skipping() {
            return;
        }
        self.document().hard_line();
        self.start_line();
    }

    /// Adds one space.
    pub(crate) fn space(&mut self) {
        if self.is_skipping() {
            return;
        }
        // One before a line break is nothing, and the break is made where the next text is.
        if self.owed == Breaks::None {
            self.document.space();
        }
        self.is_spaced = true;
    }

    /// Adds a line break.
    pub(crate) fn hard_line(&mut self) {
        if self.is_skipping() {
            return;
        }
        self.break_line();
        self.is_spaced = true;
    }

    /// Adds a line break and an empty line.
    pub(crate) fn blank_line(&mut self) {
        if self.is_skipping() {
            return;
        }
        self.document().blank_line();
        self.start_line();
        self.is_spaced = true;
    }

    /// Adds a space that becomes a line break when the innermost group is broken.
    ///
    /// A comment after the code before it stays on that line, unless it belongs to what follows.
    pub(crate) fn line(&mut self) {
        self.comments_beside();
        if self.is_skipping() {
            return;
        }
        if self.owed == Breaks::None {
            self.document.line();
            self.line = Line::Open;
        } else {
            self.document();
        }
    }

    /// Adds the comments that stay on the line of the code before them, with a space before each.
    fn comments_beside(&mut self) {
        self.comments_beside_if(|_, _| true);
    }

    /// Adds those of them up to the first for which `is_added` does not say so.
    fn comments_beside_if(&mut self, is_added: impl Fn(&Self, Comment) -> bool) {
        if self.is_skipping() {
            return;
        }
        self.is_spaced = true;
        while self.owed == Breaks::None
            && !self.is_skipping()
            && let Some(comment) = self.peek_comment()
            && self.stays_on_line(comment)
            && self.breaks_at(comment.token.get()) == Breaks::None
            && is_added(self, comment)
        {
            self.pass_to(comment.token.get().saturating_add(1));
        }
    }

    /// Adds what [`line`](Self::line) adds in a broken group.
    pub(crate) fn broken_line(&mut self) {
        self.comments_beside();
        self.hard_line();
    }

    /// Whether a comment after code on its line stays there when the line breaks after that code.
    fn stays_on_line(&self, comment: Comment) -> bool {
        self.line == Line::Code
            && self.has_only_layout_to(comment.token)
            && self.tree.token(comment.token).is_some_and(|token| {
                !self.is_documentation(comment.token)
                    && !self.is_after_bracket(token)
                    && !self.names_argument(token.text())
            })
    }

    /// Whether nothing that is written stands between the last token and `token`.
    fn has_only_layout_to(&self, token: TokenId) -> bool {
        (self.next..token.get())
            .all(|index| role(self.tree, index) == Role::Layout || self.is_left_out(index))
    }

    /// Adds a group around what `contents` adds. Gives the group, and what `contents` gives.
    pub(crate) fn group<R>(&mut self, contents: impl FnOnce(&mut Self) -> R) -> (GroupId, R) {
        let group = self.document.start_group();
        let result = contents(self);
        self.document.end();
        (group, result)
    }

    /// Starts a group, which [`end`](Self::end) ends.
    pub(crate) fn start_group(&mut self) -> GroupId {
        self.document.start_group()
    }

    /// Adds a group that is broken when `group` is, around what `contents` adds.
    pub(crate) fn group_breaking_with<R>(
        &mut self,
        group: GroupId,
        contents: impl FnOnce(&mut Self) -> R,
    ) -> (GroupId, R) {
        let group = self.document.start_group_breaking_with(group);
        let result = contents(self);
        self.document.end();
        (group, result)
    }

    /// Adds rows around what `contents` adds. When one of them does not fit on its line, or takes several
    /// lines, all of them are broken. `contents` is given the rows, for [`row`](Self::row).
    pub(crate) fn rows(&mut self, contents: impl FnOnce(&mut Self, GroupId)) {
        let rows = self.document.start_rows();
        contents(self, rows);
        self.document.end();
    }

    /// Adds one of these rows, right in them, around what `contents` adds.
    pub(crate) fn row(&mut self, rows: GroupId, contents: impl FnOnce(&mut Self)) {
        self.document().start_row(rows);
        contents(self);
        self.document.end();
    }

    /// Breaks the groups around this place.
    pub(crate) fn break_groups(&mut self) {
        self.document.break_groups();
    }

    /// Breaks the groups around this place when the innermost container has a comment of several lines so
    /// far.
    pub(crate) fn break_at_long_comment(&mut self) {
        self.document.break_at_long_comment();
    }

    /// Adds what hangs from the line of the innermost group, around what `contents` adds. That group can
    /// stay flat when this goes on over more lines. With `from_line`, those are indented from the line that
    /// this starts on.
    pub(crate) fn hanging<R>(
        &mut self,
        from_line: bool,
        contents: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.document.start_hanging(from_line);
        let given = contents(self);
        self.document.end();
        given
    }

    /// Ends the first line of what hangs, with the comments that stay on it. When this is in a group of what
    /// hangs, the group around that stays flat also when it fits neither on its line nor on a line of its
    /// own.
    pub(crate) fn end_first_line(&mut self) {
        if self.is_skipping() {
            // The region can start before this, beside what ends the line.
            if matches!(self.region, RegionState::Before(_)) {
                self.document.end_first_line();
            }
            return;
        }
        self.comments_beside_if(|f, comment| {
            let region = f.regions.starting_at(comment.token.get());
            region.is_none_or(|region| !f.has_code(region))
        });
        if self.owed == Breaks::None {
            self.document.end_first_line();
        }
        // A region with code has breaks of its own. One without is as the comments in it are.
        self.comments_beside();
    }

    /// Adds an indent around what `contents` adds. Gives what `contents` gives.
    pub(crate) fn indent<R>(
        &mut self,
        kind: IndentKind,
        contents: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.document.start_indent(kind);
        let result = contents(self);
        self.document.end();
        result
    }

    /// Adds a fill around what `contents` adds, whose line elements separate the items.
    pub(crate) fn fill(&mut self, contents: impl FnOnce(&mut Self)) {
        self.document.start_fill();
        contents(self);
        self.document.end();
    }

    /// Adds a place that becomes a line break when the innermost group is broken.
    pub(crate) fn soft_line(&mut self) {
        if self.is_skipping() {
            return;
        }
        if self.owed == Breaks::None {
            self.document.soft_line();
            // What ends a region that holds the opening is a comment after it.
            self.line = if self.region == RegionState::After {
                Line::OpenComments
            } else {
                Line::Open
            };
        } else {
            self.document();
        }
        self.is_spaced = true;
    }

    /// Adds an indent around what `contents` adds that is a continuation when `group` is broken, and
    /// nothing when it is flat.
    pub(crate) fn indent_if_broken(&mut self, group: GroupId, contents: impl FnOnce(&mut Self)) {
        self.start_indent_if_broken(group);
        contents(self);
        self.document.end();
    }

    /// Starts such an indent, which [`end`](Self::end) ends.
    pub(crate) fn start_indent_if_broken(&mut self, group: GroupId) {
        self.document.start_indent_if_broken(group);
    }

    /// Starts an indent, which [`end`](Self::end) ends.
    pub(crate) fn start_indent(&mut self, kind: IndentKind) {
        self.document.start_indent(kind);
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
        if self.is_skipping() {
            return;
        }
        let mut breaks = self.owed.max(self.breaks_at(self.next));
        while breaks == Breaks::None
            && !self.is_skipping()
            && let Some(comment) = self.peek_comment()
            && comment.token < token.id()
            && self.has_only_layout_to(comment.token)
            && !self.is_documentation(comment.token)
        {
            self.pass_to(comment.token.get().saturating_add(1));
            // A line comment ends its line, also when an escaped line terminator ends the comment.
            breaks = self
                .owed
                .max(self.breaks_at(comment.token.get().saturating_add(1)));
        }
        match empty {
            EmptyLine::Always => self.blank_line(),
            EmptyLine::AsInFile if breaks == Breaks::Blank => self.blank_line(),
            EmptyLine::AsInFile => self.hard_line(),
            EmptyLine::Never => {
                if self.line != Line::Comments {
                    self.owed = self.owed.min(Breaks::Line);
                }
                self.hard_line();
            }
        }
        // The rest of an import that is left out is in one container with what was passed.
        self.end_removal();
    }

    /// Leaves a line empty at the line break before this when `group` is broken.
    pub(crate) fn empty_line_if_broken(&mut self, group: GroupId) {
        if self.is_skipping() {
            return;
        }
        self.document.empty_line_if_broken(group);
    }

    /// Leaves a line empty at the line break before this when `group` is not broken.
    pub(crate) fn empty_line_if_flat(&mut self, group: GroupId) {
        if self.is_skipping() {
            return;
        }
        self.document.empty_line_if_flat(group);
    }

    /// Leaves a line empty at the line break before this when a later group is broken, which
    /// [`set_group`](Self::set_group) gives.
    pub(crate) fn empty_line_if_next_broken(&mut self) -> EmptyLineId {
        if self.is_skipping() {
            return EmptyLineId::NONE;
        }
        self.document.empty_line_if_next_broken()
    }

    /// Says which group an empty line goes with.
    pub(crate) fn set_group(&mut self, line: EmptyLineId, group: GroupId) {
        self.document.set_group(line, group);
    }

    /// Whether a line comment, or another comment that ends its line, is the last thing added.
    pub(crate) fn ends_in_comment(&self) -> bool {
        !self.is_skipping() && self.owed != Breaks::None
    }

    /// Keeps the group that decides about the empty lines around the field that ends here.
    pub(crate) fn set_field_group(&mut self, group: Option<GroupId>) {
        self.field_group = group;
    }

    /// The group that decides about the empty lines around the last field.
    pub(crate) fn field_group(&self) -> Option<GroupId> {
        self.field_group
    }

    /// Starts the first line inside a `{`.
    ///
    /// A line comment after the `{` stays on its line. Any other goes to a line of its own, and so does one
    /// that documents something.
    pub(crate) fn first_line_before(&mut self, token: SyntaxToken<'t>, empty: EmptyLine) {
        self.first_line_up_to(token.id().get(), empty);
    }

    /// Starts the first line of a body that has nothing but comments, before its `}`.
    ///
    /// `after` is for the empty line after them when all of them follow the `{` on its line. Gives whether
    /// they do.
    pub(crate) fn first_line_of_comments(
        &mut self,
        close: SyntaxToken<'t>,
        first: EmptyLine,
        after: EmptyLine,
    ) -> bool {
        self.line_comment_after_opening(close.id().get());
        let has_more = self.has_comments_before(close);
        self.first_line_after_comment(close.id().get(), if has_more { first } else { after });
        let is_all = !self.has_comments_before(close);
        if is_all && after == EmptyLine::Never {
            self.owed = self.owed.min(Breaks::Line);
        }
        is_all
    }

    /// Whether the last comment before a token is a `/** */`. No empty line is after one that no other
    /// comment follows.
    pub(crate) fn is_after_documentation(&self, token: SyntaxToken<'t>) -> bool {
        let comments = self.comments.comments();
        let end = comments.partition_point(|comment| comment.token < token.id());
        let last = end.checked_sub(1).and_then(|last| comments.get(last));
        last.and_then(|last| self.tree.token(last.token))
            .is_some_and(|last| is_doc_block(last.kind(), last.text()))
    }

    /// Adds a line comment that is after a `{` on its line, with the escapes after the comment, where it
    /// is before the token at `end`. After a `{` of the file, [`Self::token`] has added it.
    fn line_comment_after_opening(&mut self, end: u32) {
        if self.is_skipping() {
            return;
        }
        let next = self
            .peek_comment()
            .filter(|comment| comment.token.get() < end);
        // A documentation comment goes on a line of its own. A banner is none.
        let is_line_comment = |comment: Comment| {
            let token = self.tree.token(comment.token);
            token.is_some_and(|token| {
                self.is_plain_line_comment(token) || token.text().starts_with("////")
            })
        };
        if let Some(comment) = next
            && self.breaks_at(comment.token.get()) == Breaks::None
            && is_line_comment(comment)
        {
            self.pass_to(comment.token.get().saturating_add(1));
        }
    }

    /// The same for what goes on up to the token at `end`.
    fn first_line_up_to(&mut self, end: u32, empty: EmptyLine) {
        self.line_comment_after_opening(end);
        self.first_line_after_comment(end, empty);
    }

    /// The same once that line comment is added.
    fn first_line_after_comment(&mut self, end: u32, empty: EmptyLine) {
        if self.is_skipping() {
            return;
        }
        let breaks = self.owed.max(self.breaks_at(self.next));
        if empty == EmptyLine::AsInFile && breaks == Breaks::Blank {
            self.blank_line();
        } else {
            // One of the lines that stay as written can start a line of the file. It is not the first then.
            let before = self.next_comment.checked_sub(1);
            let before = before.and_then(|before| self.comments.comments().get(before));
            let is_first = self.line != Line::Comments
                || before.is_none_or(|before| !self.doc_lines.ends_copied(before.token));
            if is_first {
                self.owed = self.owed.min(Breaks::Line);
            }
            self.hard_line();
        }
        while !self.is_skipping()
            && let Some(comment) = self.peek_comment()
            && comment.token.get() < end
            && self.breaks_at(comment.token.get()) == Breaks::None
        {
            self.pass_to(comment.token.get().saturating_add(1));
            if !self.is_skipping() {
                self.owed = self.owed.max(Breaks::Line);
            }
        }
    }

    /// Whether a comment is laid out as documentation: a `/** */`, or `///` lines that document something.
    pub(crate) fn is_documentation(&self, token: TokenId) -> bool {
        self.tree.token(token).is_some_and(|token| {
            self.doc_lines.documents(token) || is_doc_block(token.kind(), token.text())
        })
    }

    /// The line breaks in the file in the whitespace that the token at `index` is in or after.
    ///
    /// Those on the two sides of an escape do not add up, because the escape goes to the end of the
    /// line before. Nor do those on the two sides of what is left out.
    fn breaks_at(&self, index: u32) -> Breaks {
        // The `;` of a body that becomes `{}` parts them as the `}` does.
        let is_space = |index: &u32| {
            #[cfg(test)]
            crate::work::add(1);
            self.is_space(*index) || self.removals.has(self.tree, *index)
        };
        let before = (0..index).rev().take_while(is_space).count();
        let start = index.saturating_sub(u32::try_from(before).unwrap_or(index));
        let mut most: u32 = 0;
        let mut count: u32 = 0;
        for index in (start..).take_while(is_space) {
            let kind = self.tree.token(TokenId::new(index)).map(SyntaxToken::kind);
            match role(self.tree, index) {
                Role::Layout => count += u32::from(kind == Some(SyntaxKind::LineTerminator)),
                _ => count = 0,
            }
            most = most.max(count);
        }
        let is_first = self.part.as_ref().is_some_and(|part| part.start == index);
        let most_breaks = if is_first {
            Breaks::Line
        } else {
            self.most_breaks
        };
        Breaks::of(most).min(most_breaks)
    }
}

/// Whether a token is a block comment that documents nothing.
fn is_block_comment(token: SyntaxToken<'_>) -> bool {
    is_comment(token.kind())
        && !is_line_comment(Some(token.kind()))
        && !is_doc_block(token.kind(), token.text())
}

/// Whether a token is the bracket that starts a list or a block.
fn is_bracket(token: SyntaxToken<'_>) -> bool {
    match token.kind() {
        SyntaxKind::LParen | SyntaxKind::LBracket | SyntaxKind::LBrace => true,
        _ => starts_type_list(token),
    }
}

/// Whether a line comment follows `token` on its line.
pub(crate) fn is_followed_by_a_line_comment(token: SyntaxToken<'_>) -> bool {
    std::iter::successors(token.next(), |after| after.next())
        .take_while(|after| after.is_skipped() && !after.text().contains(['\n', '\r']))
        .find(|after| is_comment(after.kind()))
        .is_some_and(|comment| is_line_comment(Some(comment.kind())))
}

/// Whether a line comment is between `token` and the code before it, whether or not it is added.
pub(crate) fn is_parted_by_a_line_comment(token: SyntaxToken<'_>) -> bool {
    std::iter::successors(token.previous(), |before| before.previous())
        .take_while(|before| before.is_skipped())
        .any(|before| is_line_comment(Some(before.kind())))
}

/// Whether a token is the `<` before type parameters or type arguments, and not the operator.
fn starts_type_list(token: SyntaxToken<'_>) -> bool {
    token.kind() == SyntaxKind::Lt && token.parent().kind() != SyntaxKind::BinaryExpr
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ferrocup_java_parser::parse;
    use ferrocup_java_version::JavaVersion;
    use ferrocup_text::SourceText;

    use super::*;

    fn tree(text: &str) -> SyntaxTree {
        let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
        let parsed = parse(&text, JavaVersion::NEWEST).unwrap();
        assert_eq!(parsed.errors, []);
        parsed.tree
    }

    /// Adds some of the tokens that the grammar reads, by their place among them.
    fn added(text: &str, tokens: &[usize]) -> Result<Document, InternalError> {
        let tree = tree(text);
        let read: Vec<_> = tree.tokens().filter(|token| !token.is_skipped()).collect();
        let settings = FormatterSettings::default();
        let mut formatter = Formatter::new(&tree, &settings);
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

    /// The steps for a file with ten times as much of what `text` repeats are no more than about ten
    /// times as many.
    fn assert_linear(text: impl Fn(usize) -> String) {
        let steps = |size| {
            let tree = tree(&text(size));
            let settings = FormatterSettings::default();
            crate::work::of(|| drop(crate::format(&tree, &settings).unwrap()))
        };
        let (few, many) = (steps(100), steps(1_000));
        assert!(many < 11 * few, "{}: {few} and {many}", text(1));
    }

    /// What is right before the next comment is not gone through again after each token up to there.
    #[test]
    fn the_work_grows_no_faster_with_a_comment_after_many_empty_lines() {
        for comment in ["// c\n", "/* c */", "/** c */"] {
            for (start, item, space, end) in [
                ("", "int a;\n", "\n", "int b;"),
                ("", "int a;\n", ";\n", "int b;"),
                ("int a = f(", "a,\n", "\n", "b);"),
            ] {
                assert_linear(|size| {
                    let (items, space) = (item.repeat(size), space.repeat(size));
                    format!("class A {{\n{start}{items}{space}{comment} {end}\n}}")
                });
            }
        }
    }

    /// Of many comments that name an argument, only the first looks for what follows them.
    #[test]
    fn the_work_grows_no_faster_with_many_comments_that_name_an_argument() {
        for end in [")", "+ c)", "// c\n)"] {
            assert_linear(|size| {
                let comments = "/* n= */ ".repeat(size);
                format!("class A {{ int a = f(b {comments}{end}; }}")
            });
        }
    }

    /// Of several regions after one another, each goes back over its own comments only.
    #[test]
    fn the_work_grows_no_faster_with_regions_that_have_no_code() {
        const REGION: &str = "/*@formatter:off*//*@formatter:on*/";
        for (start, space, end) in [
            ("int a = f(", " ", "b);"),
            ("int a = f(", "\n", "b);"),
            ("int a = f(", " // c\n", "b);"),
            ("int a = f(b", " ", ");"),
            ("int a; ", " ", "int b;"),
            ("int a;\n", "\n", "int b;"),
            ("/*@formatter:off*/ void a() { /*@formatter:on*/", " ", "}"),
        ] {
            assert_linear(|size| {
                let regions = [REGION, space].concat().repeat(size);
                format!("class A {{ {start}{regions}{end} }}")
            });
        }
    }
}
