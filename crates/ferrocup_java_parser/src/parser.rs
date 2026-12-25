//! The core that every part of the grammar uses: reading tokens, opening and finishing nodes,
//! reporting errors, going on after one, and the limit on nesting.
//!
//! What a function of the grammar keeps to:
//!
//! - It decides by the tokens ahead, reads once, and never goes back.
//! - Each round of a loop reads a token, or the loop ends. [`Progress`] checks it.
//! - What repeats at one level is a loop, and not a function that calls itself.

use std::iter::Peekable;
use std::sync::Arc;
use std::vec::IntoIter;

use ferrocup_java_lexer::{LexErrorKind, Lexed, name_text};
use ferrocup_java_syntax::{SyntaxKind, TokenSet};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

use crate::errors::{Expected, Found, Rule, SyntaxError, SyntaxErrorKind};
use crate::events::Event;
use crate::tokens::{Commas, Tokens};
use crate::{Construct, NESTING_LIMIT, PreviewConstruct};

pub(crate) struct Parser {
    text: Arc<SourceText>,
    tokens: Tokens,
    version: JavaVersion,
    events: Vec<Event>,
    errors: Vec<SyntaxError>,
    /// The constructs that are reported as newer than the file's version.
    newer: Vec<Construct>,
    /// The constructs of preview features that are reported.
    previews: Vec<PreviewConstruct>,
    /// Where the lexer's errors that are reported are, but for those before the next token.
    lex_errors: Peekable<IntoIter<TextRange>>,
    /// The end of the last token that was read.
    previous_end: Offset,
    /// Its kind.
    previous: Option<SyntaxKind>,
    /// For each open node, how many levels its tallest finished child has.
    open: Vec<usize>,
    /// Whether an error was reported and no token was read in the ordinary way since. No other is
    /// reported until then, so that one mistake gets one error.
    recovering: bool,
    /// Whether the code was nested too deeply. The grammar is at the end of the file then, whatever it
    /// was reading: nothing more is read or reported, but the end itself.
    is_stopped: bool,
    /// Whether a label of a `switch` is being read.
    label: Label,
}

/// Whether a label of a `switch` is being read, where a `->` ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Label {
    /// None is, or something is open in it that ends before the label does and has its own expressions.
    None,
    /// No bracket is open in it.
    Outside,
    /// Something of the label's own expression is open, such as parentheses.
    Inside,
}

/// What the grammar gives: the events, and the errors with the lexer's among them, in order.
pub(crate) struct Output {
    pub(crate) events: Vec<Event>,
    pub(crate) errors: Vec<SyntaxError>,
    pub(crate) looks: u64,
}

impl Parser {
    pub(crate) fn new(text: &Arc<SourceText>, lexed: &Lexed, version: JavaVersion) -> Self {
        let mut errors = Vec::new();
        let mut newer = Vec::new();
        let mut reported = Vec::new();
        for error in &lexed.errors {
            let kind = match error.kind {
                LexErrorKind::NeedsVersion { construct, version } => {
                    let construct = Construct::from(construct);
                    if newer.contains(&construct) {
                        continue;
                    }
                    newer.push(construct);
                    SyntaxErrorKind::NeedsVersion { construct, version }
                }
                kind => SyntaxErrorKind::Lex(kind),
            };
            reported.push(error.range);
            errors.push(SyntaxError {
                range: error.range,
                kind,
            });
        }
        errors.extend(escaped_ctrl_z(text, lexed, version));
        Self {
            text: Arc::clone(text),
            tokens: Tokens::new(text, lexed, version),
            version,
            events: Vec::new(),
            errors,
            newer,
            previews: Vec::new(),
            lex_errors: reported.into_iter().peekable(),
            previous_end: Offset::default(),
            previous: None,
            open: Vec::new(),
            recovering: false,
            is_stopped: false,
            label: Label::None,
        }
    }

    pub(crate) fn finish(mut self) -> Output {
        // Two at one place stay in the order they were found.
        self.errors.sort_by_key(|error| error.range.start());
        Output {
            events: self.events,
            errors: self.errors,
            looks: self.tokens.looks(),
        }
    }

    /// The Java version that the file is read as.
    pub(crate) fn version(&self) -> JavaVersion {
        self.version
    }

    // Looking ahead.

    /// Whether the next token has a kind, or spells the contextual keyword of that kind.
    pub(crate) fn at(&self, kind: SyntaxKind) -> bool {
        self.tokens.is(0, kind)
    }

    /// Whether a token has a kind, or spells the contextual keyword of that kind. 0 is the next one.
    pub(crate) fn nth_at(&self, ahead: usize, kind: SyntaxKind) -> bool {
        self.tokens.is(ahead, kind)
    }

    /// The kind that the lexer gave the next token. A contextual keyword is an `Identifier` here.
    pub(crate) fn kind(&self) -> SyntaxKind {
        self.tokens.kind(0)
    }

    /// Whether a token has one of some kinds, or spells the contextual keyword of one. 0 is the next.
    pub(crate) fn nth_at_set(&self, ahead: usize, set: TokenSet) -> bool {
        set.contains(self.tokens.kind(ahead))
            || self
                .tokens
                .keyword(ahead)
                .is_some_and(|keyword| set.contains(keyword))
    }

    /// Whether the next token has one of some kinds. A contextual keyword is an `Identifier` here.
    pub(crate) fn at_set(&self, set: TokenSet) -> bool {
        set.contains(self.tokens.kind(0))
    }

    /// Whether the last token that was read has a kind.
    pub(crate) fn is_after(&self, kind: SyntaxKind) -> bool {
        self.previous == Some(kind)
    }

    /// Whether the last token that was read has a kind, and nothing is between it and the next one.
    pub(crate) fn is_joined_to(&self, kind: SyntaxKind) -> bool {
        self.is_after(kind) && self.previous_end == self.range().start()
    }

    /// The name that the next token spells, for comparing it with another.
    pub(crate) fn name(&self) -> String {
        name_text(self.written(), self.version).into_owned()
    }

    /// Whether a label of a `switch` is being read.
    pub(crate) fn label(&self) -> Label {
        self.label
    }

    /// Reads something as a part of a label, or as none.
    pub(crate) fn with_label<T>(&mut self, label: Label, read: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.label, label);
        let result = read(self);
        self.label = before;
        result
    }

    /// Reads something that is open in an expression, which may be that of a label.
    pub(crate) fn inside<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let label = match self.label {
            Label::None => Label::None,
            Label::Outside | Label::Inside => Label::Inside,
        };
        self.with_label(label, read)
    }

    /// How many tokens were read.
    pub(crate) fn position(&self) -> usize {
        self.tokens.position()
    }

    /// The contextual keyword that the next token spells, if it spells one.
    pub(crate) fn keyword(&self) -> Option<SyntaxKind> {
        self.tokens.keyword(0)
    }

    /// The kind of a contextual keyword at a token ahead, if its word is one.
    pub(crate) fn nth_keyword(&self, ahead: usize) -> Option<SyntaxKind> {
        self.tokens.keyword(ahead)
    }

    /// Which token closes the bracket that a token is, if one does. 0 is the next one.
    pub(crate) fn closer(&self, ahead: usize) -> Option<usize> {
        self.tokens.closer(ahead)
    }

    /// Where the next token is.
    pub(crate) fn range(&self) -> TextRange {
        self.tokens.range()
    }

    /// The text of the next token.
    pub(crate) fn written(&self) -> &str {
        let written = self.text.as_str().get(self.range().to_usize());
        written.unwrap_or_default()
    }

    /// Which commas are in the parentheses that a token opens.
    pub(crate) fn commas(&self, ahead: usize) -> Commas {
        self.tokens.commas(ahead)
    }

    /// Whether nothing is between a token and the one after it.
    pub(crate) fn is_joined(&self, ahead: usize) -> bool {
        self.tokens.is_joined(ahead)
    }

    // Reading.

    /// Reads the next token as a kind, in the ordinary way.
    pub(crate) fn bump(&mut self, kind: SyntaxKind) {
        if self.is_stopped && kind != SyntaxKind::Eof {
            return;
        }
        self.read(kind);
        self.recovering = false;
    }

    /// Reads the next token as the kind that the lexer gave it, in the ordinary way. The end of the file
    /// is not read.
    pub(crate) fn bump_any(&mut self) {
        let kind = self.tokens.kind(0);
        if kind != SyntaxKind::Eof {
            self.bump(kind);
        }
    }

    /// Reads the next token if it has a kind.
    pub(crate) fn eat(&mut self, kind: SyntaxKind) -> bool {
        let is_there = self.at(kind);
        if is_there {
            self.bump(kind);
        }
        is_there
    }

    /// Reads the next token if it has a kind, and reports that it is missing if not.
    pub(crate) fn expect(&mut self, kind: SyntaxKind) -> bool {
        let is_there = self.eat(kind);
        if !is_there {
            self.missing(Expected::Token(kind));
        }
        is_there
    }

    fn read(&mut self, kind: SyntaxKind) {
        self.previous_end = self.tokens.range().end();
        self.previous = Some(kind);
        self.events.push(Event::Token(kind));
        self.tokens.advance();
        while self
            .lex_errors
            .next_if(|range| range.start() < self.previous_end)
            .is_some()
        {}
    }

    // Nodes.

    /// Opens a node of the grammar. It is refused when it would be nested too deeply, and the rest of
    /// the file is then behind the parser.
    pub(crate) fn start(&mut self) -> Marker {
        self.start_with(None, self.range(), self.tokens.position())
    }

    /// Opens a node around one that was just finished. It starts where that one starts.
    pub(crate) fn wrap(&mut self, inner: Finished) -> Marker {
        let (first, position) = (inner.first, inner.position);
        self.start_with(Some(inner), first, position)
    }

    fn start_with(&mut self, inner: Option<Finished>, first: TextRange, position: usize) -> Marker {
        let height = inner.as_ref().map_or(0, |inner| inner.height);
        let marker = |event| Marker {
            event,
            first,
            position,
            is_done: false,
        };
        // The last level is for an error node.
        if self.open.len() + 1 + height >= NESTING_LIMIT {
            // A node that would start at the end of the file would hold nothing.
            if inner.is_some() || !self.at(SyntaxKind::Eof) {
                self.stop(first);
            }
            return marker(None);
        }
        let event = self.open_node(height);
        if let Some(inner) = inner
            && let Some(Event::Start { wrapper, .. }) = self.events.get_mut(inner.event)
        {
            *wrapper = Some(event);
        }
        marker(Some(event))
    }

    fn open_node(&mut self, height: usize) -> usize {
        self.open.push(height);
        self.events.push(Event::Open);
        self.events.len() - 1
    }

    /// Stops reading, because the code is nested too deeply: the rest of the file, but its end, goes
    /// into one error node. The grammar then sees the end of the file, and reports nothing more.
    fn stop(&mut self, first: TextRange) {
        if self.is_stopped {
            return;
        }
        self.errors.push(SyntaxError {
            range: first,
            kind: SyntaxErrorKind::TooDeep,
        });
        if !self.at(SyntaxKind::Eof) {
            self.error_node(|parser| {
                while !parser.at(SyntaxKind::Eof) {
                    parser.read(parser.tokens.kind(0));
                }
            });
        }
        self.is_stopped = true;
    }

    /// Opens an error node around what a function reads, which is at least one token.
    pub(crate) fn error_node(&mut self, contents: impl FnOnce(&mut Self)) {
        let event = self.open_node(0);
        contents(self);
        self.close(Some(event), SyntaxKind::Error);
    }

    /// Finishes the innermost open node, as a kind or, without an event, as part of the node around
    /// it. Gives how many levels it has.
    fn close(&mut self, event: Option<usize>, kind: SyntaxKind) -> usize {
        let inside = self.open.pop().unwrap_or(0);
        let height = if let Some(event) = event.and_then(|event| self.events.get_mut(event)) {
            *event = Event::Start {
                kind,
                wrapper: None,
            };
            self.events.push(Event::Finish);
            inside + 1
        } else {
            inside
        };
        if let Some(around) = self.open.last_mut() {
            *around = height.max(*around);
        }
        height
    }

    // Errors, and going on after one.

    /// Reports an error, unless it is about a mistake that is already reported: nothing was read in
    /// the ordinary way since, or the lexer reported something in the next token or before it.
    /// Gives whether it is reported.
    fn report(&mut self, range: TextRange, kind: SyntaxErrorKind) -> bool {
        if self.recovering || self.is_stopped {
            return false;
        }
        self.recovering = true;
        let next = self.range();
        let is_known = self
            .lex_errors
            .peek()
            .is_some_and(|range| range.start() < next.end() || next.is_empty());
        if !is_known {
            self.errors.push(SyntaxError { range, kind });
        }
        !is_known
    }

    /// Reports that something is missing after the last token that was read.
    pub(crate) fn missing(&mut self, expected: Expected) {
        self.events.push(Event::Missing);
        self.report(
            TextRange::empty(self.previous_end),
            SyntaxErrorKind::Expected {
                expected,
                found: None,
            },
        );
    }

    /// Reports that the next token has no place.
    pub(crate) fn unexpected(&mut self, expected: Expected) {
        self.report(
            self.range(),
            SyntaxErrorKind::Expected {
                expected,
                found: Some(Found(self.tokens.kind(0))),
            },
        );
    }

    /// Reports code that the grammar reads and a rule forbids.
    pub(crate) fn invalid(&mut self, range: TextRange, rule: Rule) {
        self.report(range, SyntaxErrorKind::Invalid(rule));
    }

    /// Reports the syntax of a preview feature at the next token, once in a file.
    pub(crate) fn preview(&mut self, construct: PreviewConstruct) {
        if !self.previews.contains(&construct)
            && self.report(self.range(), SyntaxErrorKind::Preview { construct })
        {
            self.previews.push(construct);
        }
    }

    /// Reports a construct that the file's version does not have, unless it was reported before. The
    /// next token is the one that shows it.
    pub(crate) fn needs_version(&mut self, construct: Construct) {
        self.needs_version_at(self.range(), construct);
    }

    /// Like [`Parser::needs_version`], for a construct that a token shows which was read already.
    pub(crate) fn needs_version_at(&mut self, range: TextRange, construct: Construct) {
        let version = construct.first_version();
        if self.version < version
            && !self.newer.contains(&construct)
            && self.report(range, SyntaxErrorKind::NeedsVersion { construct, version })
        {
            self.newer.push(construct);
        }
    }

    /// Puts tokens that have no place into an error node, up to one of a set or the end of the file.
    /// A group in brackets goes in whole. The first token is reported. Does nothing when it is one of
    /// the set.
    pub(crate) fn skip_until(&mut self, set: TokenSet, expected: Expected) {
        let is_at_end = |parser: &Self| {
            // An annotation after a `.` is of a type and starts nothing. To stop at each would make a look at
            // a long type begin again at each.
            let is_in_type = parser.at(SyntaxKind::At) && parser.is_after(SyntaxKind::Dot);
            set.with(SyntaxKind::Eof).contains(parser.tokens.kind(0)) && !is_in_type
        };
        if is_at_end(self) {
            return;
        }
        self.unexpected(expected);
        self.error_node(|parser| {
            while !is_at_end(parser) {
                for _ in 0..parser.tokens.group() {
                    parser.read(parser.tokens.kind(0));
                }
            }
        });
    }

    /// Puts the tokens before a place into an error node, and reports the first. Does nothing when the
    /// parser is there, or past it.
    pub(crate) fn skip_to(&mut self, position: usize, expected: Expected) {
        if self.position() >= position || self.at(SyntaxKind::Eof) {
            return;
        }
        self.unexpected(expected);
        self.error_node(|parser| {
            while parser.position() < position {
                parser.read(parser.tokens.kind(0));
            }
        });
    }

    /// Starts to check that each round of a loop reads a token.
    pub(crate) fn progress() -> Progress {
        Progress { position: None }
    }
}

/// A Ctrl-Z may end a file (JLS 3.5). Written as a Unicode escape, javac accepts it there up to
/// Java 26, and refuses it from Java 27.
fn escaped_ctrl_z(text: &SourceText, lexed: &Lexed, version: JavaVersion) -> Option<SyntaxError> {
    if version < JavaVersion::JAVA_27 {
        return None;
    }
    // The lexer gives it as whitespace, and the end of the file comes after it.
    let [.., last, _] = lexed.tokens.as_slice() else {
        return None;
    };
    if SyntaxKind::from_token_kind(last.kind) != SyntaxKind::Whitespace {
        return None;
    }
    let written = text.as_str().get(last.range.to_usize())?;
    // In whitespace each backslash starts an escape, and no other escape there ends like this.
    if !written.ends_with("1a") && !written.ends_with("1A") {
        return None;
    }
    let start = last.range.start().to_usize() + written.rfind('\\')?;
    Some(SyntaxError {
        range: TextRange::new(Offset::from_usize(start)?, last.range.end())?,
        kind: SyntaxErrorKind::Invalid(Rule::EscapedCtrlZ),
    })
}

/// An open node. It has to be finished, which a debug assertion checks.
#[must_use]
pub(crate) struct Marker {
    /// Where its event is, or `None` for one that was refused.
    event: Option<usize>,
    /// Its first token.
    first: TextRange,
    /// How many tokens were read before its first.
    position: usize,
    is_done: bool,
}

impl Marker {
    /// Whether the node was refused, because it would be nested too deeply.
    pub(crate) fn is_refused(&self) -> bool {
        self.event.is_none()
    }

    /// Finishes the node as a kind. A node with no token is given up, and gives `None`.
    pub(crate) fn finish(mut self, parser: &mut Parser, kind: SyntaxKind) -> Option<Finished> {
        self.is_done = true;
        let event = self.event?;
        if parser.tokens.position() == self.position {
            parser.close(None, kind);
            return None;
        }
        Some(Finished {
            event,
            first: self.first,
            position: self.position,
            height: parser.close(Some(event), kind),
        })
    }
}

impl Drop for Marker {
    fn drop(&mut self) {
        debug_assert!(
            self.is_done || std::thread::panicking(),
            "a node was opened and never finished"
        );
    }
}

/// A finished node. It is no copy, because at most one node is put directly around it.
#[derive(Debug)]
pub(crate) struct Finished {
    event: usize,
    first: TextRange,
    position: usize,
    height: usize,
}

/// The check that a loop goes on.
pub(crate) struct Progress {
    /// How many tokens were read when the last round started.
    position: Option<usize>,
}

impl Progress {
    /// Whether a loop goes on: it is asked before each round, and says no at the end of the file.
    ///
    /// A round that read nothing is a mistake in the grammar. A debug assertion finds it. In a release
    /// build the next token goes into an error node, so that the parser never hangs.
    pub(crate) fn goes_on(&mut self, parser: &mut Parser) -> bool {
        if parser.at(SyntaxKind::Eof) {
            return false;
        }
        let has_read = self.position != Some(parser.tokens.position());
        debug_assert!(has_read, "a loop of the grammar read nothing");
        if !has_read {
            parser.unexpected(Expected::Other);
            parser.error_node(|parser| parser.read(parser.tokens.kind(0)));
        }
        self.position = Some(parser.tokens.position());
        !parser.at(SyntaxKind::Eof)
    }
}

#[cfg(test)]
pub(crate) mod tests;
