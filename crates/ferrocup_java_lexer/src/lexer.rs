//! The lexer: a text cut into tokens (JLS chapter 3).

use ferrocup_text::{SourceText, TextRange};

use crate::units::{Cursor, Unit, range};
use crate::{LexError, LexErrorKind, TokenKind};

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

/// Cuts `text` into tokens.
///
/// Any text gives tokens. Characters that start no token are a [`TokenKind::ErrorToken`].
pub fn lex(text: &SourceText) -> Lexed {
    let mut lexer = Lexer::new(text.as_str());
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
    cursor: Cursor<'a>,
    errors: Vec<LexError>,
}

/// What starts at a place in the text.
enum Start {
    /// Nothing: the text ends there.
    End,
    /// No token.
    Unexpected,
}

impl<'a> Lexer<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            cursor: Cursor::new(text),
            errors: Vec::new(),
        }
    }

    /// Reads one token.
    fn token(&mut self) -> TokenKind {
        match self.start() {
            Start::End => TokenKind::Eof,
            Start::Unexpected => self.unexpected(),
        }
    }

    /// Tells what starts at the cursor, and moves past nothing.
    fn start(&self) -> Start {
        if self.cursor.peek().is_none() {
            return Start::End;
        }
        Start::Unexpected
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
