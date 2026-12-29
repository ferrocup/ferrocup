//! What a document reads of a file's tokens.

use ferrocup_java_syntax::SyntaxKind;
use ferrocup_text::{SourceText, TextRange};

use crate::lines::escape_at_end;

/// The tokens of a file, whitespace and comments included, each named by its index. They are in
/// order and cover the text with no gap.
pub trait Tokens {
    /// The file's text.
    fn text(&self) -> &SourceText;

    /// The number of tokens.
    fn count(&self) -> u32;

    /// The kind of a token, or `None` past the last one.
    fn kind(&self, token: u32) -> Option<SyntaxKind>;

    /// The bytes of a token, or `None` past the last one.
    fn range(&self, token: u32) -> Option<TextRange>;
}

/// What a token is to a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Text that has to be written.
    Text,
    /// Whitespace or a line terminator that is written as a Unicode escape. It has to be written
    /// too, and takes part in no decision about layout.
    Escaped,
    /// Whitespace that the layout replaces, or the end of the file. A document never holds it.
    Layout,
}

/// The text of a token. It is empty for a token that is not there.
pub(crate) fn token_text(tokens: &(impl Tokens + ?Sized), token: u32) -> &str {
    tokens
        .range(token)
        .and_then(|range| tokens.text().as_str().get(range.to_usize()))
        .unwrap_or_default()
}

/// What a token is to a document. A token that is not there is layout.
pub(crate) fn role(tokens: &(impl Tokens + ?Sized), token: u32) -> Role {
    match tokens.kind(token) {
        // No whitespace is written with a backslash but in an escape.
        Some(SyntaxKind::Whitespace)
            if token_text(tokens, token).contains('\\') && !is_end_mark(tokens, token) =>
        {
            Role::Escaped
        }
        // One that holds a byte of its own is written out, even when half of it is an escape.
        Some(SyntaxKind::LineTerminator) if !token_text(tokens, token).contains(['\r', '\n']) => {
            Role::Escaped
        }
        None | Some(SyntaxKind::Whitespace | SyntaxKind::LineTerminator | SyntaxKind::Eof) => {
            Role::Layout
        }
        Some(_) => Role::Text,
    }
}

/// Whether a token is the control character SUB, or Ctrl-Z, that ends the file, as an escape.
///
/// The character is ignored when it is the last of the file, and is an error anywhere else (JLS
/// 3.5). The line ending that the printer writes would come after it, so it goes with the layout.
fn is_end_mark(tokens: &(impl Tokens + ?Sized), token: u32) -> bool {
    tokens.kind(token.saturating_add(1)) == Some(SyntaxKind::Eof)
        && escape_at_end(token_text(tokens, token)).is_some_and(|unit| unit.is('\u{1A}'))
}

/// The characters of whitespace other than those of a line terminator (JLS 3.6).
const WHITESPACE: [char; 3] = [' ', '\t', '\u{C}'];

/// Text without the whitespace at its start that is written out.
pub(crate) fn trim_start(text: &str) -> &str {
    text.trim_start_matches(WHITESPACE)
}

/// Text without the whitespace at its end that is written out.
pub(crate) fn trim_end(text: &str) -> &str {
    text.trim_end_matches(WHITESPACE)
}

/// The text of a line comment, without the whitespace at its end.
///
/// One that is ended by a line terminator that is an escape keeps that whitespace. Without it, a
/// backslash before that would come to stand before the one of the escape, which would then be none
/// (JLS 3.3).
///
/// Two spaces that end a line of a Markdown documentation comment keep it too. They are a line break
/// of the documentation.
pub(crate) fn line_comment_text(tokens: &(impl Tokens + ?Sized), token: u32) -> &str {
    let text = token_text(tokens, token);
    let trimmed = trim_end(text);
    let is_markdown_break = tokens.kind(token) == Some(SyntaxKind::DocLineComment)
        && text.ends_with("  ")
        && trimmed != "///";
    // To Markdown a form feed is text, and `***` with one after it is no line across the page.
    let has_form_feed = tokens.kind(token) == Some(SyntaxKind::DocLineComment)
        && text
            .strip_prefix(trimmed)
            .is_some_and(|end| end.contains('\u{C}'));
    let has_hidden = tokens.kind(token) == Some(SyntaxKind::DocLineComment)
        && (hides_space(trimmed)
            || trimmed.len() < text.len()
                && trimmed.strip_prefix("///").is_some_and(|line| {
                    is_marker_alone(line, lines_before(tokens, token))
                        || is_after_break(line, lines_before(tokens, token))
                        || line.is_empty() && follows_hidden(lines_before(tokens, token))
                }));
    if is_markdown_break
        || has_hidden
        || has_form_feed
        || role(tokens, token.saturating_add(1)) == Role::Escaped
    {
        text
    } else {
        trimmed
    }
}

/// Whether white space after a text of a Markdown documentation comment is hidden from the JDK.
///
/// A backslash hides the two characters after it, and a `{@@` the one after it. Without white space there
/// the end of the line would be hidden. A tag or an empty line on the next line is none then, and after a
/// backslash alone the line would end on the page. A backslash can be written as a Unicode escape.
pub(crate) fn hides_space(text: &str) -> bool {
    let mut rest = text;
    for _ in 0..2 {
        let escape = without_escape(rest);
        // After another backslash it may be no escape, which only keeps white space that need not stay.
        let is_backslash = escape.is_some_and(|(_, digits)| digits.eq_ignore_ascii_case("005c"));
        if is_backslash || rest.ends_with('\\') {
            return true;
        }
        let last = rest.char_indices().next_back();
        let before = last.and_then(|(at, _)| rest.get(..at)).unwrap_or_default();
        rest = escape.map_or(before, |(before, _)| before);
    }
    text.ends_with("{@@")
}

/// The text before what can be a Unicode escape at its end, and the four digits of that.
fn without_escape(text: &str) -> Option<(&str, &str)> {
    let (before, digits) = text.split_at_checked(text.len().checked_sub(4)?)?;
    let start = before.trim_end_matches('u');
    let is_escape =
        start.len() < before.len() && digits.chars().all(|digit| digit.is_ascii_hexdigit());
    let before = start.strip_suffix('\\').filter(|_| is_escape)?;
    Some((before, digits))
}

/// Whether a line of a Markdown documentation comment, without its `///`, has the marker of an item last, but
/// for a `-`, and nothing before it but other markers, or a block tag and what it takes: up to one word, or
/// several after `@see` and `@serialField`.
///
/// The JDK leaves the marker out when white space is after it and the description ends there. Without the
/// white space it is on the page. The tag can also be on one of the few lines before, which are given from the
/// last to the first.
pub(crate) fn is_marker_alone<'t>(line: &str, before: impl Iterator<Item = &'t str>) -> bool {
    if !line.ends_with(['+', '*', '.', ')']) {
        return false;
    }
    if ends_in_marker_alone(line) {
        return true;
    }
    let mut text = line.to_owned();
    for line in before.take(LINES_OF_TAG) {
        text = format!("{line} {text}");
        if trim_start(line).starts_with('@') {
            return ends_in_marker_alone(&text);
        }
    }
    false
}

/// How many lines before a marker are searched for the tag that takes what is before the marker.
const LINES_OF_TAG: usize = 8;

/// Whether the line before one with only white space ends in a `{@@`, which hides the end of its line from the
/// JDK. With no white space after that, a tag on the next line is text.
fn follows_hidden<'t>(mut before: impl Iterator<Item = &'t str>) -> bool {
    before.next().is_some_and(|line| line.ends_with("{@@"))
}

/// Whether a line of a Markdown documentation comment, without its `///`, ends in one of some marks and is
/// after a line that ends in two spaces, or after others that end in a mark or a `\` and are after one.
///
/// The JDK looks for the two spaces only where a line ends in text. So it ends a line in code, a link or HTML
/// on the page as the last line of text did, and a space after it is such text.
fn is_after_break<'t>(line: &str, before: impl Iterator<Item = &'t str>) -> bool {
    const MARKS: [char; 9] = ['`', '*', '_', ']', '[', ')', '>', ';', '!'];
    if !line.ends_with(MARKS) {
        return false;
    }
    let mut before = before.take(LINES_AFTER_BREAK);
    let goes_on = |line: &str| line.ends_with(MARKS) || line.ends_with('\\');
    let last_of_text = before.find(|line| line.ends_with("  ") || !goes_on(line));
    last_of_text.is_some_and(|line| line.ends_with("  ") && !trim_end(line).is_empty())
}

/// How many lines before one are searched for the one that ends in two spaces.
const LINES_AFTER_BREAK: usize = 8;

/// The lines of a Markdown documentation comment before a token of it, from the last to the first, without
/// their `///`.
fn lines_before(tokens: &(impl Tokens + ?Sized), token: u32) -> impl Iterator<Item = &str> {
    let mut line_ends = 0;
    let before = (0..token).rev().take_while(move |token| {
        match tokens.kind(*token) {
            Some(SyntaxKind::LineTerminator) => line_ends += 1,
            Some(SyntaxKind::DocLineComment) => line_ends = 0,
            Some(SyntaxKind::Whitespace) => {}
            _ => return false,
        }
        line_ends < 2
    });
    before.filter_map(|token| token_text(tokens, token).strip_prefix("///"))
}

fn ends_in_marker_alone(line: &str) -> bool {
    let is_marker = |word: &str| {
        let word = word.trim_start_matches('>');
        let number = word.strip_suffix(['.', ')']).unwrap_or_default();
        matches!(word, "" | "-" | "+" | "*")
            || !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit())
    };
    let mut words = line.split(WHITESPACE).filter(|word| !word.is_empty());
    let last = words.next_back().unwrap_or_default();
    let mut before = words.skip_while(|word| is_marker(word)).peekable();
    if let Some(tag) = before.next_if(|word| word.starts_with('@')) {
        let takes_several = matches!(tag, "@see" | "@serialField");
        while before.next_if(|word| !is_marker(word)).is_some() && takes_several {}
    }
    is_marker(last) && !last.ends_with(['-', '>']) && !last.is_empty() && before.all(is_marker)
}

/// Whether a comment is laid out as a documentation comment written between `/**` and `*/`. One that
/// starts with a further `*` is a banner, and is laid out as any block comment.
pub(crate) fn is_doc_block(kind: SyntaxKind, text: &str) -> bool {
    kind == SyntaxKind::DocComment && !text.starts_with("/***")
}

/// Whether a token is a comment that goes on to the end of its line.
pub(crate) fn is_line_comment(kind: Option<SyntaxKind>) -> bool {
    matches!(
        kind,
        Some(SyntaxKind::LineComment | SyntaxKind::DocLineComment)
    )
}

/// Whether a token is a comment.
pub(crate) fn is_comment(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::LineComment
            | SyntaxKind::DocLineComment
            | SyntaxKind::BlockComment
            | SyntaxKind::DocComment
    )
}

/// Whether a token is the `-` or the `sealed` of a `non-sealed`, which is three tokens of one kind
/// with nothing between them.
pub(crate) fn is_later_part(tokens: &(impl Tokens + ?Sized), token: u32) -> bool {
    let is_part = |token| tokens.kind(token) == Some(SyntaxKind::NonSealedKw);
    is_part(token) && token.checked_sub(1).is_some_and(is_part)
}

/// The tokens of a text, as the lexer gives them.
#[cfg(test)]
pub(crate) struct Lexed {
    text: SourceText,
    tokens: Vec<ferrocup_java_lexer::Token>,
    /// Kinds that a parser gives, which the lexer cannot know.
    given: Vec<(u32, SyntaxKind)>,
    /// Whether the lexer found nothing wrong.
    pub(crate) is_right: bool,
}

#[cfg(test)]
impl Lexed {
    /// The tokens of `text`, in which `§` stands for a backslash and a `u`, so that no Unicode
    /// escape is written in these files.
    pub(crate) fn new(text: &str) -> Self {
        let text = SourceText::from_string(text.replace('§', "\\u")).unwrap();
        let version = ferrocup_java_version::JavaVersion::NEWEST;
        let lexed = ferrocup_java_lexer::lex(&text, version);
        Self {
            text,
            tokens: lexed.tokens,
            given: Vec::new(),
            is_right: lexed.errors.is_empty(),
        }
    }

    /// These tokens with `kind` for some of them, as a parser gives it.
    pub(crate) fn with_kind(mut self, tokens: &[u32], kind: SyntaxKind) -> Self {
        self.given.extend(tokens.iter().map(|&token| (token, kind)));
        self
    }

    /// The indexes of the tokens that a document has to hold.
    pub(crate) fn written(&self) -> Vec<u32> {
        (0..self.count())
            .filter(|&token| role(self, token) != Role::Layout)
            .collect()
    }
}

#[cfg(test)]
impl Tokens for Lexed {
    fn text(&self) -> &SourceText {
        &self.text
    }

    fn count(&self) -> u32 {
        u32::try_from(self.tokens.len()).unwrap()
    }

    fn kind(&self, token: u32) -> Option<SyntaxKind> {
        if let Some((_, kind)) = self.given.iter().find(|(given, _)| *given == token) {
            return Some(*kind);
        }
        let token = self.tokens.get(token as usize)?;
        Some(SyntaxKind::from_token_kind(token.kind))
    }

    fn range(&self, token: u32) -> Option<TextRange> {
        Some(self.tokens.get(token as usize)?.range)
    }
}

#[cfg(test)]
mod tests {
    use super::Role::{Escaped, Layout, Text};
    use super::*;

    #[test]
    fn whitespace_is_layout_unless_it_is_an_escape() {
        let roles = |text: &str| {
            let tokens = Lexed::new(text);
            (0..tokens.count())
                .map(|token| role(&tokens, token))
                .collect::<Vec<_>>()
        };
        assert_eq!(roles("a \n//b"), [Text, Layout, Layout, Text, Layout]);
        // A space next to an escaped one is in the same token.
        assert_eq!(roles("a §0020b"), [Text, Escaped, Text, Layout]);
        assert_eq!(roles("a§000ab"), [Text, Escaped, Text, Layout]);
        assert_eq!(roles("a§000d§000ab"), [Text, Escaped, Text, Layout]);
        // Half escape and half byte.
        assert_eq!(roles("a§000d\nb"), [Text, Layout, Text, Layout]);
        // A SUB that ends the file goes, however it is written.
        assert_eq!(roles("a §001a"), [Text, Layout, Layout, Layout]);
        assert_eq!(roles("a§0020\u{1A}"), [Text, Escaped, Layout, Layout]);
        assert_eq!(roles("a§0020"), [Text, Escaped, Layout]);
    }
}
