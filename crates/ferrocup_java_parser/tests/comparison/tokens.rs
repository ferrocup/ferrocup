//! Ferrocup's tokens in the terms of javac's scanner.
//!
//! Each rule is what the javac of the version gave for the hand-written inputs.

use ferrocup_java_lexer::{Lexed, TokenKind, UnitValue, name_text, units};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

use crate::answers::{Range, Token};

/// The tokens and the comments of a text, as the scanner of the version's own javac would give them.
pub(crate) fn in_javac_terms(
    text: &SourceText,
    lexed: &Lexed,
    version: JavaVersion,
) -> Vec<Token<'static>> {
    let mut given = Vec::new();
    // How many line terminators there are since the last token that is not white space.
    let mut line_terminators = 0;
    // The operator that a `>` started, if nothing is between it and the next token.
    let mut greater: Option<(TextRange, usize)> = None;
    let mut last_kind = TokenKind::Whitespace;
    for token in &lexed.tokens {
        let (kind, range) = (token.kind, token.range);
        let written = &text.as_str()[range.to_usize()];
        let javac_kind = match name_of(kind, version) {
            Name::Nothing => {
                line_terminators += usize::from(kind == TokenKind::LineTerminator);
                continue;
            }
            Name::Comment(style) => {
                let mut range = (number(range.start()), number(range.end()));
                // One comment is all of the lines, until a line is blank.
                if style == "JAVADOC_LINE"
                    && last_kind == TokenKind::DocLineComment
                    && line_terminators == 1
                    && let Some(Token::Comment {
                        range: Some((start, _)),
                        ..
                    }) = given.pop_if(|_| true)
                {
                    range.0 = start;
                }
                given.push(Token::Comment {
                    range: Some(range),
                    style,
                });
                (last_kind, line_terminators, greater) = (kind, 0, None);
                continue;
            }
            Name::Token(_) if name_text(written, version) == "_" => "UNDERSCORE",
            Name::Token(name) => name,
        };
        let joined = greater
            .take()
            .filter(|(before, count)| before.end() == range.start() && *count < 3)
            .and_then(|(before, count)| {
                Some((TextRange::new(before.start(), range.end())?, count))
            });
        let (range, javac_kind) = match (kind, joined) {
            (TokenKind::Gt, Some((range, count))) => {
                given.pop();
                greater = Some((range, count + 1));
                (range, if count == 1 { "GTGT" } else { "GTGTGT" })
            }
            (TokenKind::GtEq, Some((range, count))) => {
                given.pop();
                (range, if count == 1 { "GTGTEQ" } else { "GTGTGTEQ" })
            }
            (TokenKind::Gt, None) => {
                greater = Some((range, 1));
                (range, javac_kind)
            }
            _ => (range, javac_kind),
        };
        given.push(Token::Token {
            range: javac_range(text, range, version),
            kind: javac_kind,
        });
        (last_kind, line_terminators) = (kind, 0);
    }
    given
}

/// What javac calls a kind of token.
enum Name {
    /// White space, a line terminator and the end of the file, which it does not give.
    Nothing,
    Comment(&'static str),
    Token(&'static str),
}

/// The name of each kind. A kind that is added to the lexer and not here does not compile.
#[expect(clippy::too_many_lines, reason = "it has a line for each kind")]
fn name_of(kind: TokenKind, version: JavaVersion) -> Name {
    // JEP 467 makes a run of `///` lines a documentation comment.
    let has_documentation_lines = version >= JavaVersion::JAVA_23;
    Name::Token(match kind {
        TokenKind::Whitespace | TokenKind::LineTerminator | TokenKind::Eof => {
            return Name::Nothing;
        }
        TokenKind::LineComment => return Name::Comment("LINE"),
        TokenKind::BlockComment => return Name::Comment("BLOCK"),
        TokenKind::DocComment if has_documentation_lines => return Name::Comment("JAVADOC_BLOCK"),
        TokenKind::DocComment => return Name::Comment("JAVADOC"),
        TokenKind::DocLineComment if !has_documentation_lines => return Name::Comment("LINE"),
        TokenKind::DocLineComment => return Name::Comment("JAVADOC_LINE"),
        TokenKind::Identifier => "IDENTIFIER",
        TokenKind::AbstractKw => "ABSTRACT",
        TokenKind::AssertKw => "ASSERT",
        TokenKind::BooleanKw => "BOOLEAN",
        TokenKind::BreakKw => "BREAK",
        TokenKind::ByteKw => "BYTE",
        TokenKind::CaseKw => "CASE",
        TokenKind::CatchKw => "CATCH",
        TokenKind::CharKw => "CHAR",
        TokenKind::ClassKw => "CLASS",
        TokenKind::ConstKw => "CONST",
        TokenKind::ContinueKw => "CONTINUE",
        TokenKind::DefaultKw => "DEFAULT",
        TokenKind::DoKw => "DO",
        TokenKind::DoubleKw => "DOUBLE",
        TokenKind::ElseKw => "ELSE",
        TokenKind::EnumKw => "ENUM",
        TokenKind::ExtendsKw => "EXTENDS",
        TokenKind::FinalKw => "FINAL",
        TokenKind::FinallyKw => "FINALLY",
        TokenKind::FloatKw => "FLOAT",
        TokenKind::ForKw => "FOR",
        TokenKind::GotoKw => "GOTO",
        TokenKind::IfKw => "IF",
        TokenKind::ImplementsKw => "IMPLEMENTS",
        TokenKind::ImportKw => "IMPORT",
        TokenKind::InstanceofKw => "INSTANCEOF",
        TokenKind::IntKw => "INT",
        TokenKind::InterfaceKw => "INTERFACE",
        TokenKind::LongKw => "LONG",
        TokenKind::NativeKw => "NATIVE",
        TokenKind::NewKw => "NEW",
        TokenKind::PackageKw => "PACKAGE",
        TokenKind::PrivateKw => "PRIVATE",
        TokenKind::ProtectedKw => "PROTECTED",
        TokenKind::PublicKw => "PUBLIC",
        TokenKind::ReturnKw => "RETURN",
        TokenKind::ShortKw => "SHORT",
        TokenKind::StaticKw => "STATIC",
        TokenKind::StrictfpKw => "STRICTFP",
        TokenKind::SuperKw => "SUPER",
        TokenKind::SwitchKw => "SWITCH",
        TokenKind::SynchronizedKw => "SYNCHRONIZED",
        TokenKind::ThisKw => "THIS",
        TokenKind::ThrowKw => "THROW",
        TokenKind::ThrowsKw => "THROWS",
        TokenKind::TransientKw => "TRANSIENT",
        TokenKind::TryKw => "TRY",
        TokenKind::VoidKw => "VOID",
        TokenKind::VolatileKw => "VOLATILE",
        TokenKind::WhileKw => "WHILE",
        TokenKind::True => "TRUE",
        TokenKind::False => "FALSE",
        TokenKind::Null => "NULL",
        TokenKind::IntLiteral => "INTLITERAL",
        TokenKind::LongLiteral => "LONGLITERAL",
        TokenKind::FloatLiteral => "FLOATLITERAL",
        TokenKind::DoubleLiteral => "DOUBLELITERAL",
        TokenKind::CharLiteral => "CHARLITERAL",
        TokenKind::StringLiteral | TokenKind::TextBlock => "STRINGLITERAL",
        TokenKind::LParen => "LPAREN",
        TokenKind::RParen => "RPAREN",
        TokenKind::LBrace => "LBRACE",
        TokenKind::RBrace => "RBRACE",
        TokenKind::LBracket => "LBRACKET",
        TokenKind::RBracket => "RBRACKET",
        TokenKind::Semi => "SEMI",
        TokenKind::Comma => "COMMA",
        TokenKind::Dot => "DOT",
        TokenKind::Ellipsis => "ELLIPSIS",
        TokenKind::At => "MONKEYS_AT",
        TokenKind::ColonColon => "COLCOL",
        TokenKind::Eq => "EQ",
        TokenKind::Gt => "GT",
        TokenKind::Lt => "LT",
        TokenKind::Bang => "BANG",
        TokenKind::Tilde => "TILDE",
        TokenKind::Question => "QUES",
        TokenKind::Colon => "COLON",
        TokenKind::Arrow => "ARROW",
        TokenKind::EqEq => "EQEQ",
        TokenKind::GtEq => "GTEQ",
        TokenKind::LtEq => "LTEQ",
        TokenKind::BangEq => "BANGEQ",
        TokenKind::AmpAmp => "AMPAMP",
        TokenKind::PipePipe => "BARBAR",
        TokenKind::PlusPlus => "PLUSPLUS",
        TokenKind::MinusMinus => "SUBSUB",
        TokenKind::Plus => "PLUS",
        TokenKind::Minus => "SUB",
        TokenKind::Star => "STAR",
        TokenKind::Slash => "SLASH",
        TokenKind::Amp => "AMP",
        TokenKind::Pipe => "BAR",
        TokenKind::Caret => "CARET",
        TokenKind::Percent => "PERCENT",
        TokenKind::LtLt => "LTLT",
        TokenKind::PlusEq => "PLUSEQ",
        TokenKind::MinusEq => "SUBEQ",
        TokenKind::StarEq => "STAREQ",
        TokenKind::SlashEq => "SLASHEQ",
        TokenKind::AmpEq => "AMPEQ",
        TokenKind::PipeEq => "BAREQ",
        TokenKind::CaretEq => "CARETEQ",
        TokenKind::PercentEq => "PERCENTEQ",
        TokenKind::LtLtEq => "LTLTEQ",
        TokenKind::ErrorToken => "ERROR",
    })
}

fn number(at: Offset) -> u32 {
    u32::try_from(at.to_usize()).expect("a text has at most 4 GiB")
}

/// Where the javac of a version says that a token or a tree is.
pub(crate) fn javac_range(text: &SourceText, range: TextRange, version: JavaVersion) -> Range {
    (
        javac_position(text, range.start(), version),
        javac_position(text, range.end(), version),
    )
}

/// Where the javac of a version says that a place between two characters is.
///
/// Up to JDK 15, it is the last digit of an escape that starts there: a token that starts with an
/// escape starts late, and one that an escape follows ends late.
fn javac_position(text: &SourceText, at: Offset, version: JavaVersion) -> u32 {
    let rest = &text.as_str()[at.to_usize()..];
    if version >= JavaVersion::JAVA_16 || !starts_with_escape(text, at) {
        return number(at);
    }
    // The backslash, each `u` and four digits.
    let marks = rest[1..].bytes().take_while(|&byte| byte == b'u').count();
    number(at) + u32::try_from(1 + marks + 4 - 1).expect("a text has at most 4 GiB")
}

fn starts_with_escape(text: &SourceText, at: Offset) -> bool {
    let end = Offset::from_usize(text.as_str().len()).expect("a text has at most 4 GiB");
    let rest = TextRange::new(at, end).expect("a token is in the text");
    units(text, rest)
        .expect("a token is in the text")
        .next()
        .is_some_and(|unit| unit.is_escape)
}

/// The text of a comment or a token with its escapes translated.
pub(crate) fn translated(text: &SourceText, range: TextRange) -> String {
    units(text, range)
        .expect("a token is in the text")
        .map(|unit| match unit.value {
            UnitValue::Character(character) => character,
            UnitValue::Surrogate(_) => char::REPLACEMENT_CHARACTER,
        })
        .collect()
}
