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
    let lexed = run::<true>(text.as_str(), version);
    // A fast path is a second copy of a rule, so where debug assertions are on, every text is a
    // test that it agrees with the first.
    debug_assert_eq!(
        lexed,
        run::<false>(text.as_str(), version),
        "the fast paths read this text in another way than the cursor does"
    );
    lexed
}

/// Lexes a text, with the fast paths or with every unit read through the cursor.
pub(crate) fn run<const FAST: bool>(text: &str, version: JavaVersion) -> Lexed {
    let mut lexer = Lexer::<FAST>::new(text, version);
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

/// The kind of the number that a whole text is, or `None` when it is no number or a wrong one.
pub(crate) fn number_token(text: &str) -> Option<TokenKind> {
    let mut lexer = Lexer::<true>::new(text, JavaVersion::NEWEST);
    let Start::Number = lexer.start() else {
        return None;
    };
    let kind = lexer.number();
    (lexer.errors.is_empty() && lexer.cursor.peek().is_none()).then_some(kind)
}

/// The state of one run over a text.
///
/// With `FAST`, runs of ordinary characters are read as bytes. Without it, every character is read
/// through the cursor, which is the definition of what the lexer does.
pub(crate) struct Lexer<'a, const FAST: bool> {
    text: &'a str,
    pub(crate) version: JavaVersion,
    pub(crate) cursor: Cursor<'a>,
    pub(crate) errors: Vec<LexError>,
    /// Up to where a search has found that no `'` closes a character literal.
    pub(crate) no_quote_before: usize,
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
    Number,
    Character,
    String,
    TextBlock,
    /// A separator or an operator of so many characters.
    Fixed(TokenKind, usize),
    /// No token.
    Unexpected,
}

impl<'a, const FAST: bool> Lexer<'a, FAST> {
    fn new(text: &'a str, version: JavaVersion) -> Self {
        Self {
            text,
            version,
            cursor: Cursor::new(text),
            errors: Vec::new(),
            no_quote_before: 0,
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
            Start::Number => self.number(),
            Start::Character => self.character(),
            Start::String => self.string(),
            Start::TextBlock => self.text_block(),
            Start::Fixed(kind, length) => {
                self.bump_times(length);
                kind
            }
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
            '0'..='9' => return Start::Number,
            '\'' => return Start::Character,
            _ => {}
        }
        if class(character, self.version) == CharacterClass::Start {
            return Start::Name;
        }
        let [second, third] = next_two::<FAST>(ahead);
        match (character, second, third) {
            // JLS 3.7.
            ('/', '/', _) => Start::LineComment,
            ('/', '*', _) => Start::BlockComment,
            // JLS 3.10.2.
            ('.', '0'..='9', _) => Start::Number,
            // JLS 3.10.5 and 3.10.6.
            ('"', '"', '"') => Start::TextBlock,
            ('"', _, _) => Start::String,
            _ => fixed([character, second, third]),
        }
    }

    /// Moves past the next unit, and reports the malformed escape that starts at it.
    pub(crate) fn bump(&mut self) -> Option<Unit> {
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
    pub(crate) fn bump_times(&mut self, count: usize) {
        for _ in 0..count {
            self.bump();
        }
    }

    /// Whether the next unit is `character`.
    pub(crate) fn at(&self, character: char) -> bool {
        self.cursor.peek().is_some_and(|unit| unit.is(character))
    }

    /// Whether the next unit starts a line terminator.
    pub(crate) fn at_line_terminator(&self) -> bool {
        self.cursor.peek().is_some_and(Unit::is_line_terminator)
    }

    /// Moves past the next unit when it is `character`.
    pub(crate) fn eat(&mut self, character: char) -> bool {
        let is_next = self.at(character);
        if is_next {
            self.bump();
        }
        is_next
    }

    /// With the fast paths, moves past the ASCII characters that come next, are written as
    /// themselves, are no backslash and are kept by `keep`, and gives them. What it leaves is read
    /// through the cursor.
    pub(crate) fn skip_plain(&mut self, keep: impl Fn(u8) -> bool) -> &'a str {
        if FAST {
            self.cursor.skip_plain(keep)
        } else {
            ""
        }
    }

    /// Reports what is wrong between two offsets.
    pub(crate) fn error(&mut self, kind: LexErrorKind, start: usize, end: usize) {
        self.errors.push(LexError {
            kind,
            range: range(start, end),
        });
    }

    /// Reports what is wrong from an offset to the cursor.
    pub(crate) fn error_from(&mut self, kind: LexErrorKind, start: usize) {
        self.error(kind, start, self.cursor.offset());
    }

    /// Spaces, tabs and form feeds (JLS 3.6), or the Ctrl-Z that ends the file (JLS 3.5).
    fn whitespace(&mut self) -> TokenKind {
        self.bump();
        self.blanks();
        TokenKind::Whitespace
    }

    /// Moves past spaces, tabs and form feeds, if there are any.
    pub(crate) fn blanks(&mut self) {
        self.skip_plain(|byte| matches!(byte, b' ' | b'\t' | b'\x0C'));
        while self.at(' ') || self.at('\t') || self.at('\u{C}') {
            self.bump();
        }
    }

    /// Moves past one line terminator: a line feed, a carriage return, or both in that order
    /// (JLS 3.4), each written as itself or as an escape.
    pub(crate) fn line_terminator(&mut self) {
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
            self.skip_plain(|byte| !matches!(byte, b'\n' | b'\r'));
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
            self.skip_plain(|byte| byte != b'*');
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
            self.skip_plain(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$'));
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

/// The two characters at a cursor. Where there is none, U+0000 stands for it, which no token that is
/// told by its first characters holds.
fn next_two<const FAST: bool>(mut cursor: Cursor<'_>) -> [char; 2] {
    if FAST && let Some(bytes) = cursor.two_plain_bytes() {
        return bytes.map(char::from);
    }
    let mut next = || match cursor.bump().map(|unit| unit.value) {
        Some(UnitValue::Character(character)) => character,
        _ => '\0',
    };
    [next(), next()]
}

/// The separator or the operator (JLS 3.11, 3.12) that three characters start with, the longest one
/// that there is (JLS 3.2).
///
/// A `>` is never joined to another `>`. Where type arguments close, each is a token of its own
/// (JLS 3.5), and the characters alone do not tell whether they do.
fn fixed(characters: [char; 3]) -> Start {
    use TokenKind as Kind;
    let (kind, length) = match characters {
        ['.', '.', '.'] => (Kind::Ellipsis, 3),
        ['<', '<', '='] => (Kind::LtLtEq, 3),
        [':', ':', _] => (Kind::ColonColon, 2),
        ['-', '>', _] => (Kind::Arrow, 2),
        ['=', '=', _] => (Kind::EqEq, 2),
        ['>', '=', _] => (Kind::GtEq, 2),
        ['<', '=', _] => (Kind::LtEq, 2),
        ['!', '=', _] => (Kind::BangEq, 2),
        ['&', '&', _] => (Kind::AmpAmp, 2),
        ['|', '|', _] => (Kind::PipePipe, 2),
        ['+', '+', _] => (Kind::PlusPlus, 2),
        ['-', '-', _] => (Kind::MinusMinus, 2),
        ['<', '<', _] => (Kind::LtLt, 2),
        ['+', '=', _] => (Kind::PlusEq, 2),
        ['-', '=', _] => (Kind::MinusEq, 2),
        ['*', '=', _] => (Kind::StarEq, 2),
        ['/', '=', _] => (Kind::SlashEq, 2),
        ['&', '=', _] => (Kind::AmpEq, 2),
        ['|', '=', _] => (Kind::PipeEq, 2),
        ['^', '=', _] => (Kind::CaretEq, 2),
        ['%', '=', _] => (Kind::PercentEq, 2),
        ['(', ..] => (Kind::LParen, 1),
        [')', ..] => (Kind::RParen, 1),
        ['{', ..] => (Kind::LBrace, 1),
        ['}', ..] => (Kind::RBrace, 1),
        ['[', ..] => (Kind::LBracket, 1),
        [']', ..] => (Kind::RBracket, 1),
        [';', ..] => (Kind::Semi, 1),
        [',', ..] => (Kind::Comma, 1),
        ['.', ..] => (Kind::Dot, 1),
        ['@', ..] => (Kind::At, 1),
        ['=', ..] => (Kind::Eq, 1),
        ['>', ..] => (Kind::Gt, 1),
        ['<', ..] => (Kind::Lt, 1),
        ['!', ..] => (Kind::Bang, 1),
        ['~', ..] => (Kind::Tilde, 1),
        ['?', ..] => (Kind::Question, 1),
        [':', ..] => (Kind::Colon, 1),
        ['+', ..] => (Kind::Plus, 1),
        ['-', ..] => (Kind::Minus, 1),
        ['*', ..] => (Kind::Star, 1),
        ['/', ..] => (Kind::Slash, 1),
        ['&', ..] => (Kind::Amp, 1),
        ['|', ..] => (Kind::Pipe, 1),
        ['^', ..] => (Kind::Caret, 1),
        ['%', ..] => (Kind::Percent, 1),
        _ => return Start::Unexpected,
    };
    Start::Fixed(kind, length)
}

#[cfg(test)]
mod tests {
    use ferrocup_java_version::JavaVersion;

    use super::run;
    use crate::units::work;

    /// The most bytes that are read for each byte of a text. A unit is read a few times, to tell
    /// what starts at it, whether the token before it goes on, and to move past it.
    const MOST_READS: usize = 20;

    /// Pieces that make the lexer look ahead when they are repeated: an escape sequence of a quote,
    /// quotes that nothing closes, and escapes that are long or have a partner to look for.
    #[test]
    fn the_work_grows_with_the_text_and_no_faster() {
        let backslash = '\\';
        let escape = |digits: &str| format!("{backslash}u{digits}");
        let pieces = [
            r"\'".to_owned(),
            r"'a\'".to_owned(),
            "'".to_owned(),
            "'a".to_owned(),
            "\"".to_owned(),
            "\"\"\"\n".to_owned(),
            "\\\"\"\"".to_owned(),
            "\\".to_owned(),
            "u".to_owned(),
            "*".to_owned(),
            "/".to_owned(),
            "/*".to_owned(),
            ">".to_owned(),
            ".".to_owned(),
            "0x".to_owned(),
            "_".to_owned(),
            "#".to_owned(),
            "é".to_owned(),
            " ".to_owned(),
            "\r".to_owned(),
            escape("0027"),
            escape("005c"),
            escape("d83d"),
            escape(""),
            escape("00"),
        ];
        let starts = [
            "", "'", "'a", "\"", "\"\"\"\n", "\"\"\"", "/*", "//", "a", "0",
        ];
        for start in starts.map(str::to_owned).into_iter().chain([escape("")]) {
            for piece in &pieces {
                for end in ["", "\n", "'", "0041"] {
                    let text = format!("{start}{}{end}", piece.repeat(1_000));
                    let version = JavaVersion::OLDEST;
                    for reads in [
                        work::of(|| drop(run::<true>(&text, version))),
                        work::of(|| drop(run::<false>(&text, version))),
                    ] {
                        assert!(
                            reads <= MOST_READS * text.len(),
                            "{reads} reads of {} bytes: {start:?}, {piece:?}, {end:?}",
                            text.len()
                        );
                    }
                }
            }
        }
    }
}
