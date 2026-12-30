//! The rewrites: the changes to a file's tokens that the style lists.

use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_lexer::{continues_name, starts_name};
use ferrocup_java_syntax::SyntaxKind;
use ferrocup_java_version::JavaVersion;

use crate::tokens::{Role, Tokens, is_comment, role};

/// Text that is not in the file, for a document to hold inside a rewrite. It is on one line.
///
/// Only this module can make one, so a layout rule cannot write text that is not in the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadeText(String);

impl MadeText {
    fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A line comment with a space after its `//`, or `None` when it stays as it is. The style says which
/// do, under "Changes that have no option".
pub(crate) fn spaced_comment(comment: &str, settings: &FormatterSettings) -> Option<MadeText> {
    let text = comment.strip_prefix("//")?;
    let starts_apart = text.is_empty() || text.starts_with([' ', '\t', '\u{C}', '/']);
    // What Eclipse reads as `//$NON-NLS-1$`, and IntelliJ IDEA as `//noinspection`.
    let is_mark = text.starts_with("noinspection")
        || text
            .strip_prefix("$NON-NLS-")
            .is_some_and(|number| number.starts_with(|first: char| first.is_ascii_digit()));
    let is_marker = text.trim() == settings.off_marker || text.trim() == settings.on_marker;
    (!starts_apart && !is_mark && !is_marker).then(|| MadeText::new(format!("// {text}")))
}

/// A block comment that names what follows it, written `/* name= */`, or `None` when it is no such
/// comment or is written so already. The style says which are, under "Changes that have no option".
pub(crate) fn named_comment(
    comment: &str,
    version: JavaVersion,
    settings: &FormatterSettings,
) -> Option<MadeText> {
    // The white space of the language (JLS 3.6 and 3.4), and the vertical tab, which the tool takes
    // for white space too.
    const WHITE: [char; 6] = [' ', '\t', '\u{B}', '\u{C}', '\r', '\n'];
    let text = comment.strip_prefix("/*")?.strip_suffix("*/")?;
    let name = text.trim_matches(WHITE).strip_suffix('=')?;
    let name = name.trim_end_matches(WHITE);
    let word = name.strip_suffix("...").unwrap_or(name);
    let is_word = word.starts_with(|first| starts_name(first, version))
        && word.chars().all(|part| continues_name(part, version));
    let named = format!("/* {name}= */");
    // A marker is never changed, and no comment is made into one.
    let now = format!("{name}=");
    let is_marker = [&settings.off_marker, &settings.on_marker]
        .into_iter()
        .any(|marker| marker == text.trim() || *marker == now);
    (is_word && !is_marker && named != comment).then(|| MadeText::new(named))
}

/// Whether a comment is on several lines in what is written. One that names what follows it is on one.
pub(crate) fn spans_lines(
    comment: &str,
    version: JavaVersion,
    settings: &FormatterSettings,
) -> bool {
    comment.contains(['\r', '\n']) && named_comment(comment, version, settings).is_none()
}

/// A `long` literal with the suffix `L`, or `None` when it has it. The suffix can be written as a
/// Unicode escape (JLS 3.3 and 3.10.1).
pub(crate) fn uppercase_long(literal: &str) -> Option<MadeText> {
    let digits = literal.strip_suffix('l').or_else(|| {
        let (digits, escape) = literal.rsplit_once('\\')?;
        let code = escape.trim_start_matches('u');
        code.eq_ignore_ascii_case("006c").then_some(digits)
    })?;
    Some(MadeText::new(format!("{digits}L")))
}

/// The braces around a statement.
pub(crate) fn braces() -> [MadeText; 2] {
    ["{", "}"].map(MadeText::new)
}

/// Text for the tests of other modules.
#[cfg(test)]
pub(crate) fn made(text: &str) -> MadeText {
    MadeText::new(text)
}

/// The rewrites that a document holds a container for. `docs/design/format-style.md` lists what
/// each changes, and why it is safe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewriteKind {
    /// Imports in the style's order, each with the comments that go with it.
    Imports,
    /// An import that is removed. The comments in it stay.
    UnusedImport,
    /// The directives of a module in the guide's order, each with the comments that go with it.
    Directives,
    /// A run of keyword modifiers in the style's order. A comment among them keeps its place.
    Modifiers,
    /// A redundant semicolon that is removed.
    Semicolon,
    /// The empty parentheses of an annotation, which are removed.
    AnnotationParentheses,
    /// The parentheses around the one parameter of a lambda, which are removed.
    LambdaParentheses,
    /// A statement that is put in braces. One that is a semicolon alone becomes an empty block.
    Braces,
    /// The suffix of a `long` literal, written `L`.
    LongSuffix,
    /// A space that is put after `//`.
    LineCommentSpace,
    /// The white space of a comment that names what follows it, written as the style has it.
    NameComment,
    /// A documentation comment whose text is laid out: one between `/**` and `*/`, or all of the lines of
    /// one with `///`.
    DocComment,
    /// Neighbouring string literals of a chain of `+`, or one literal, cut again.
    Strings,
    /// A text block whose content is moved.
    TextBlock,
}

impl RewriteKind {
    /// Whether this rewrite is of one comment, so that it can be in any other.
    pub(crate) fn is_of_comment(self) -> bool {
        matches!(
            self,
            Self::LineCommentSpace | Self::NameComment | Self::DocComment
        )
    }

    /// Whether this rewrite can be of the tokens of a range, which starts and ends with text.
    pub(crate) fn is_of(self, tokens: &(impl Tokens + ?Sized), range: &Range<u32>) -> bool {
        let is_one = |kind| range.len() == 1 && tokens.kind(range.start) == Some(kind);
        // The number of tokens between two parentheses at the ends.
        let in_parentheses = || {
            let last = range.end.saturating_sub(1);
            let ends = [range.start, last].map(|token| tokens.kind(token));
            let inside = range.start.saturating_add(1)..last;
            (ends == [Some(SyntaxKind::LParen), Some(SyntaxKind::RParen)])
                .then(|| inside.filter(|&token| role(tokens, token) == Role::Text))
        };
        match self {
            Self::Imports => are_declarations(tokens, range, |kind| kind == SyntaxKind::ImportKw),
            Self::Directives => are_declarations(tokens, range, |kind| {
                matches!(
                    kind,
                    SyntaxKind::RequiresKw
                        | SyntaxKind::ExportsKw
                        | SyntaxKind::OpensKw
                        | SyntaxKind::UsesKw
                        | SyntaxKind::ProvidesKw
                )
            }),
            Self::UnusedImport => {
                let mut code = range.clone().filter_map(|token| code(tokens, token));
                tokens.kind(range.start) == Some(SyntaxKind::ImportKw)
                    && code.position(|kind| kind == SyntaxKind::Semi).is_some()
                    && tokens.kind(range.end.saturating_sub(1)) == Some(SyntaxKind::Semi)
                    && code.next().is_none()
            }
            Self::Modifiers => range.clone().all(|token| {
                role(tokens, token) != Role::Text
                    || tokens
                        .kind(token)
                        .is_some_and(|kind| is_comment(kind) || is_modifier(kind))
            }),
            Self::Semicolon => is_one(SyntaxKind::Semi),
            Self::AnnotationParentheses => {
                in_parentheses().is_some_and(|mut inside| inside.next().is_none())
                    && is_after_annotation(tokens, range.start)
            }
            Self::LambdaParentheses => in_parentheses().is_some_and(|mut inside| {
                let is_name = |token| {
                    let names = [SyntaxKind::Identifier, SyntaxKind::Underscore];
                    tokens.kind(token).is_some_and(|kind| names.contains(&kind))
                };
                let mut after = (range.end..tokens.count()).filter_map(|token| code(tokens, token));
                inside.next().is_some_and(is_name)
                    && inside.next().is_none()
                    && after.next() == Some(SyntaxKind::Arrow)
            }),
            // What starts and ends as a statement that is no block does, a comment apart.
            Self::Braces => {
                let last = tokens.kind(range.end.saturating_sub(1));
                let is_end = matches!(last, Some(SyntaxKind::Semi | SyntaxKind::RBrace));
                let first = range.clone().find_map(|token| code(tokens, token));
                first.is_some_and(|kind| kind != SyntaxKind::LBrace)
                    && (is_end || last.is_some_and(is_comment))
            }
            Self::LongSuffix => is_one(SyntaxKind::LongLiteral),
            Self::LineCommentSpace => is_one(SyntaxKind::LineComment),
            Self::NameComment => is_one(SyntaxKind::BlockComment),
            Self::DocComment => {
                let is_line = |token| match tokens.kind(token) {
                    Some(SyntaxKind::DocLineComment) => true,
                    _ => role(tokens, token) == Role::Layout,
                };
                is_one(SyntaxKind::DocComment) || range.clone().all(is_line)
            }
            Self::TextBlock => is_one(SyntaxKind::TextBlock),
            Self::Strings => {
                let text = range
                    .clone()
                    .filter(|&token| role(tokens, token) != Role::Layout);
                let mut kinds = text.map(|token| tokens.kind(token));
                let string = Some(Some(SyntaxKind::StringLiteral));
                let mut is_right = kinds.next() == string;
                while let Some(operator) = kinds.next() {
                    is_right &= operator == Some(SyntaxKind::Plus) && kinds.next() == string;
                }
                is_right
            }
        }
    }

    /// Whether this rewrite is there to leave out the tokens of a kind.
    pub(crate) fn removes(self, kind: SyntaxKind) -> bool {
        match self {
            Self::Imports | Self::Directives | Self::Modifiers | Self::Braces => false,
            Self::UnusedImport => !is_comment(kind),
            Self::Semicolon => kind == SyntaxKind::Semi,
            Self::AnnotationParentheses | Self::LambdaParentheses => {
                matches!(kind, SyntaxKind::LParen | SyntaxKind::RParen)
            }
            Self::LongSuffix => kind == SyntaxKind::LongLiteral,
            Self::LineCommentSpace => kind == SyntaxKind::LineComment,
            Self::NameComment => kind == SyntaxKind::BlockComment,
            Self::DocComment => {
                matches!(kind, SyntaxKind::DocComment | SyntaxKind::DocLineComment)
            }
            Self::TextBlock => kind == SyntaxKind::TextBlock,
            Self::Strings => matches!(kind, SyntaxKind::StringLiteral | SyntaxKind::Plus),
        }
    }

    /// How many pieces of text this rewrite makes.
    pub(crate) fn makes(self) -> u32 {
        match self {
            Self::Braces => 2,
            Self::LongSuffix
            | Self::LineCommentSpace
            | Self::NameComment
            | Self::DocComment
            | Self::Strings
            | Self::TextBlock => 1,
            Self::Imports
            | Self::Directives
            | Self::UnusedImport
            | Self::Modifiers
            | Self::Semicolon
            | Self::AnnotationParentheses
            | Self::LambdaParentheses => 0,
        }
    }
}

/// Whether each token that is after a `;`, or is the first, starts a declaration as `starts` says or
/// is a `;`, and the last is a `;`. Comments apart.
fn are_declarations(
    tokens: &(impl Tokens + ?Sized),
    range: &Range<u32>,
    starts: impl Fn(SyntaxKind) -> bool,
) -> bool {
    let mut previous = SyntaxKind::Semi;
    for kind in range.clone().filter_map(|token| code(tokens, token)) {
        if previous == SyntaxKind::Semi && kind != SyntaxKind::Semi && !starts(kind) {
            return false;
        }
        previous = kind;
    }
    previous == SyntaxKind::Semi && !range.is_empty()
}

/// The kind of a token that is neither whitespace nor a comment.
pub(crate) fn code(tokens: &(impl Tokens + ?Sized), token: u32) -> Option<SyntaxKind> {
    tokens
        .kind(token)
        .filter(|&kind| role(tokens, token) == Role::Text && !is_comment(kind))
}

/// Whether an annotation's `@` and name are right before a token (JLS 9.7).
fn is_after_annotation(tokens: &(impl Tokens + ?Sized), token: u32) -> bool {
    let mut before = (0..token).rev().filter_map(|token| code(tokens, token));
    loop {
        if before.next() != Some(SyntaxKind::Identifier) {
            return false;
        }
        match before.next() {
            Some(SyntaxKind::At) => return true,
            Some(SyntaxKind::Dot) => {}
            _ => return false,
        }
    }
}

/// Whether a token is a keyword modifier (JLS 8.1.1, 8.3.1, 8.4.3, 9.4 and 7.7.1). A `non-sealed` is
/// three tokens of one kind.
pub(crate) fn is_modifier(kind: SyntaxKind) -> bool {
    use SyntaxKind as Kind;
    matches!(
        kind,
        Kind::PublicKw
            | Kind::ProtectedKw
            | Kind::PrivateKw
            | Kind::AbstractKw
            | Kind::DefaultKw
            | Kind::StaticKw
            | Kind::SealedKw
            | Kind::NonSealedKw
            | Kind::FinalKw
            | Kind::TransientKw
            | Kind::VolatileKw
            | Kind::SynchronizedKw
            | Kind::NativeKw
            | Kind::StrictfpKw
            | Kind::TransitiveKw
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_is_not_written_another_way_and_none_is_made() {
        for (marker, comment) in [("off =", "/*off =*/"), ("off=", "/*\noff= */")] {
            let settings = FormatterSettings {
                off_marker: marker.to_owned(),
                ..FormatterSettings::default()
            };
            let made = named_comment(comment, JavaVersion::NEWEST, &settings);
            assert_eq!(made.as_ref().map(MadeText::as_str), None, "{comment:?}");
        }
    }

    #[test]
    fn a_comment_that_names_what_follows_is_written_one_way() {
        for (comment, written) in [
            ("/* a = */", Some("/* a= */")),
            ("/*a=*/", Some("/* a= */")),
            ("/*\t$_1\u{C}=\r\n*/", Some("/* $_1= */")),
            ("/* int... = */", Some("/* int...= */")),
            ("/* é = */", Some("/* é= */")),
            ("/* €\u{B}= */", Some("/* €= */")),
            ("/* a‿b = */", Some("/* a‿b= */")),
            ("/* a² = */", None),
            ("/* a= */", None),
            ("/* = */", None),
            ("/* ... = */", None),
            ("/* a ... = */", None),
            ("/* a.b = */", None),
            ("/* a b = */", None),
            ("/* 9 = */", None),
            ("/* a == */", None),
            ("/* a = b */", None),
            ("/*\n * a = */", None),
            ("// a =", None),
        ] {
            let settings = FormatterSettings::default();
            let made = named_comment(comment, JavaVersion::NEWEST, &settings);
            assert_eq!(made.as_ref().map(MadeText::as_str), written, "{comment:?}");
        }
    }

    #[test]
    fn a_long_gets_the_uppercase_suffix() {
        for (literal, uppercase) in [
            ("1l", Some("1L")),
            ("0xF_Fl", Some("0xF_FL")),
            ("0b1l", Some("0b1L")),
            ("017l", Some("017L")),
            ("1§006c", Some("1L")),
            ("1§uu006C", Some("1L")),
            ("§0031l", Some("§0031L")),
            ("§0031§006c", Some("§0031L")),
            ("1L", None),
            ("0xCL", None),
            ("1§004c", None),
        ] {
            // An escape is built here, so that no tool translates it.
            let text = |text: &str| text.replace('§', "\\u");
            let made = uppercase_long(&text(literal));
            assert_eq!(
                made.as_ref().map(MadeText::as_str),
                uppercase.map(text).as_deref(),
                "{literal}"
            );
        }
    }

    #[test]
    fn a_comment_gets_a_space_unless_another_tool_reads_it() {
        let settings = FormatterSettings {
            on_marker: "a marker".to_owned(),
            ..FormatterSettings::default()
        };
        for (comment, spaced) in [
            ("//a", Some("// a")),
            ("//-----", Some("// -----")),
            ("//\u{A0}a", Some("// \u{A0}a")),
            ("//$NON-NLS-a", Some("// $NON-NLS-a")),
            ("//a noinspection", Some("// a noinspection")),
            ("//@formatter:off a", Some("// @formatter:off a")),
            ("//@formatter:on", Some("// @formatter:on")),
            ("//", None),
            ("// a", None),
            ("//\ta", None),
            ("//\u{C}a", None),
            ("////a", None),
            ("//noinspection a", None),
            ("//$NON-NLS-1$", None),
            ("//@formatter:off", None),
            ("//a marker", None),
        ] {
            let made = spaced_comment(comment, &settings);
            assert_eq!(made.as_ref().map(MadeText::as_str), spaced, "{comment}");
        }
    }

    /// A rewrite cannot be of any other token than these, so the count shows no mistake in this rule of its
    /// own. It is what keeps a token that comes to be in one from being lost.
    #[test]
    fn a_rewrite_that_lays_text_out_leaves_out_no_token_of_another_kind() {
        use SyntaxKind as Kind;
        let kinds = [
            Kind::DocComment,
            Kind::DocLineComment,
            Kind::TextBlock,
            Kind::StringLiteral,
            Kind::Plus,
            Kind::LineComment,
            Kind::BlockComment,
            Kind::Identifier,
            Kind::LParen,
            Kind::Semi,
        ];
        for (rewrite, removed) in [
            (RewriteKind::DocComment, 0..2),
            (RewriteKind::TextBlock, 2..3),
            (RewriteKind::Strings, 3..5),
        ] {
            for (index, kind) in kinds.into_iter().enumerate() {
                assert_eq!(
                    rewrite.removes(kind),
                    removed.contains(&index),
                    "{rewrite:?} and {kind:?}"
                );
            }
        }
    }
}
