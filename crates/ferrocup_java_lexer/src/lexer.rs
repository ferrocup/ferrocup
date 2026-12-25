//! The lexer: a text cut into tokens (JLS chapter 3).

use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, TextRange};

use crate::identifiers::{CharacterClass, class, name_text};
use crate::units::{Cursor, Unit, UnitValue, range};
use crate::{LexError, LexErrorKind, TokenKind};

/// The character that some systems end a file with, Ctrl-Z (JLS 3.5).
const SUB: char = '\u{1A}';

/// One token: its kind and its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    /// What the token is.
    pub kind: TokenKind,
    /// The bytes it was written as, Unicode escapes included.
    pub range: TextRange,
}

/// What the lexer makes of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lexed {
    /// The tokens, in order. They cover the text with no gap and no overlap. The last is the end of
    /// the file, [`TokenKind::Eof`], and it alone is empty.
    pub tokens: Vec<Token>,
    /// What is wrong in the text, in the order of where each error starts.
    pub errors: Vec<LexError>,
}

/// Cuts `text` into tokens, as Java `version` reads it.
///
/// Any text gives tokens. A token that is wrong keeps the kind it was meant to be, and has an error
/// beside it. Characters that start no token are a [`TokenKind::ErrorToken`].
pub fn lex(text: &SourceText, version: JavaVersion) -> Lexed {
    let mut lexer = Lexer::new(text.as_str(), version);
    let mut tokens = Vec::new();
    loop {
        let start = lexer.cursor.offset();
        let kind = lexer.token();
        let end = lexer.cursor.offset();
        tokens.push(Token {
            kind,
            range: range(start, end),
        });
        if kind == TokenKind::Eof {
            break;
        }
    }
    let mut errors = lexer.errors;
    // An error of a whole token is found after those inside it.
    errors.sort_by_key(|error| error.range.start());
    Lexed { tokens, errors }
}

/// The state of one run over a text.
struct Lexer<'a> {
    text: &'a str,
    version: JavaVersion,
    cursor: Cursor<'a>,
    errors: Vec<LexError>,
}

/// What starts at a place in the text.
enum Start {
    /// Nothing: the text ends there.
    End,
    Whitespace,
    LineTerminator,
    LineComment,
    BlockComment,
    Name,
    /// No token.
    Unexpected,
}

impl<'a> Lexer<'a> {
    fn new(text: &'a str, version: JavaVersion) -> Self {
        Self {
            text,
            version,
            cursor: Cursor::new(text),
            errors: Vec::new(),
        }
    }

    /// Reads one token.
    fn token(&mut self) -> TokenKind {
        match self.start() {
            Start::End => TokenKind::Eof,
            Start::Whitespace => self.whitespace(),
            Start::LineTerminator => {
                self.line_terminator();
                TokenKind::LineTerminator
            }
            Start::LineComment => self.line_comment(),
            Start::BlockComment => self.block_comment(),
            Start::Name => self.name(),
            Start::Unexpected => self.unexpected(),
        }
    }

    /// Tells what starts at the cursor, and moves past nothing.
    fn start(&self) -> Start {
        let mut ahead = self.cursor;
        let Some(first) = ahead.bump() else {
            return Start::End;
        };
        let UnitValue::Character(character) = first.value else {
            return Start::Unexpected;
        };
        match character {
            // JLS 3.6.
            ' ' | '\t' | '\u{C}' => return Start::Whitespace,
            // JLS 3.5: a Ctrl-Z counts only as the last thing in the file. The javac of JDK 16 to
            // 26 drops whatever comes after one.
            SUB if ahead.peek().is_none() => return Start::Whitespace,
            // JLS 3.4.
            '\n' | '\r' => return Start::LineTerminator,
            _ => {}
        }
        if class(character, self.version) == CharacterClass::Start {
            return Start::Name;
        }
        match ahead.bump() {
            // JLS 3.7.
            Some(second) if character == '/' && second.is('/') => Start::LineComment,
            Some(second) if character == '/' && second.is('*') => Start::BlockComment,
            _ => Start::Unexpected,
        }
    }

    /// Moves past the next unit, and reports the malformed escape that starts at it.
    fn bump(&mut self) -> Option<Unit> {
        let unit = self.cursor.bump()?;
        if let Some(end) = unit.malformed_end {
            self.error(
                LexErrorKind::MalformedUnicodeEscape,
                unit.range.start().to_usize(),
                end,
            );
        }
        Some(unit)
    }

    /// Moves past `count` units.
    fn bump_times(&mut self, count: usize) {
        for _ in 0..count {
            self.bump();
        }
    }

    /// Whether the next unit is `character`.
    fn at(&self, character: char) -> bool {
        self.cursor.peek().is_some_and(|unit| unit.is(character))
    }

    /// Whether the next unit starts a line terminator.
    fn at_line_terminator(&self) -> bool {
        self.cursor.peek().is_some_and(Unit::is_line_terminator)
    }

    /// Moves past the next unit when it is `character`.
    fn eat(&mut self, character: char) -> bool {
        let is_next = self.at(character);
        if is_next {
            self.bump();
        }
        is_next
    }

    /// Reports what is wrong between two offsets.
    fn error(&mut self, kind: LexErrorKind, start: usize, end: usize) {
        self.errors.push(LexError {
            kind,
            range: range(start, end),
        });
    }

    /// Reports what is wrong from an offset to the cursor.
    fn error_from(&mut self, kind: LexErrorKind, start: usize) {
        self.error(kind, start, self.cursor.offset());
    }

    /// Spaces, tabs and form feeds (JLS 3.6), or the Ctrl-Z that ends the file (JLS 3.5).
    fn whitespace(&mut self) -> TokenKind {
        self.bump();
        self.blanks();
        TokenKind::Whitespace
    }

    /// Moves past spaces, tabs and form feeds, if there are any.
    fn blanks(&mut self) {
        while self.at(' ') || self.at('\t') || self.at('\u{C}') {
            self.bump();
        }
    }

    /// Moves past one line terminator: a line feed, a carriage return, or both in that order
    /// (JLS 3.4), each written as itself or as an escape.
    fn line_terminator(&mut self) {
        if self.eat('\r') {
            self.eat('\n');
        } else {
            self.bump();
        }
    }

    /// `//` or `///`, up to the line terminator (JLS 3.7).
    fn line_comment(&mut self) -> TokenKind {
        self.bump_times(2);
        let is_doc = self.at('/');
        loop {
            if self.at_line_terminator() || self.bump().is_none() {
                break;
            }
        }
        if is_doc {
            TokenKind::DocLineComment
        } else {
            TokenKind::LineComment
        }
    }

    /// `/*` or `/**`, up to the first `*/` (JLS 3.7).
    fn block_comment(&mut self) -> TokenKind {
        let start = self.cursor.offset();
        self.bump_times(2);
        let opening_end = self.cursor.offset();
        // The grammar of the section has the second star of `/**/` in the comment's end. javac
        // reads that comment as a documentation comment, which it is not.
        let mut ahead = self.cursor;
        let is_doc = ahead.bump().is_some_and(|unit| unit.is('*'))
            && !ahead.peek().is_some_and(|unit| unit.is('/'));
        loop {
            let Some(unit) = self.bump() else {
                self.error(LexErrorKind::UnclosedComment, start, opening_end);
                break;
            };
            if unit.is('*') && self.eat('/') {
                break;
            }
        }
        if is_doc {
            TokenKind::DocComment
        } else {
            TokenKind::BlockComment
        }
    }

    /// A name, a reserved word, or `true`, `false` or `null` (JLS 3.8, 3.9, 3.10.3, 3.10.8).
    fn name(&mut self) -> TokenKind {
        let start = self.cursor.offset();
        self.bump();
        loop {
            let continues = self.cursor.peek().is_some_and(|unit| match unit.value {
                UnitValue::Character(character) => {
                    class(character, self.version) != CharacterClass::None
                }
                UnitValue::Surrogate(_) => false,
            });
            if !continues {
                break;
            }
            self.bump();
        }
        // JLS 3.9 spells a reserved word in ASCII. javac compares words as it compares names, so one
        // with a character in it that a name ignores is still the reserved word.
        let written = self
            .text
            .get(start..self.cursor.offset())
            .unwrap_or_default();
        TokenKind::from_word(&name_text(written, self.version)).unwrap_or(TokenKind::Identifier)
    }

    /// The run of characters that start no token.
    fn unexpected(&mut self) -> TokenKind {
        let start = self.cursor.offset();
        let mut only_malformed_escapes = true;
        while let Start::Unexpected = self.start() {
            if self.bump().is_some_and(|unit| unit.malformed_end.is_none()) {
                only_malformed_escapes = false;
            }
        }
        // The backslash of a malformed escape has its own error already.
        if !only_malformed_escapes {
            self.error_from(LexErrorKind::UnexpectedCharacters, start);
        }
        TokenKind::ErrorToken
    }
}
