//! Small inputs, and the tokens and errors that the lexer gives for each.
#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a test may stop at the first thing that is wrong"
)]

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use ferrocup_java_lexer::{TokenKind, check, lex};
use ferrocup_text::SourceText;

/// The text in which `§` stands for a backslash and a `u`, so that no Unicode escape is written in
/// this file.
fn java(text: &str) -> SourceText {
    SourceText::from_string(text.replace('§', "\\u")).unwrap()
}

/// The tokens of a text with their texts, and then its errors. The end of the file is left out.
fn show(text: &str) -> String {
    let text = java(text);
    let lexed = lex(&text);
    check(&text, &lexed).expect("the lexer keeps what it promises");
    let part = |range: ferrocup_text::TextRange| {
        let part = text.as_str().get(range.to_usize()).unwrap();
        format!("{:?}", part.replace("\\u", "§"))
    };
    let mut shown = String::new();
    for token in &lexed.tokens {
        if !token.range.is_empty() {
            writeln!(shown, "{:?} {}", token.kind, part(token.range)).unwrap();
        }
    }
    for error in &lexed.errors {
        writeln!(shown, "error: {}: {}", part(error.range), error.kind).unwrap();
    }
    shown
}

/// Compares what the lexer gives.
fn assert_tokens(text: &str, expected: &Expect) {
    expected.assert_eq(&show(text));
}

/// JLS 3.2: what starts no token is an error, and is one token for the run of it.
#[test]
fn characters_that_start_no_token_are_one_token_with_an_error() {
    assert_tokens(
        "#\\😀§0060",
        &expect![[r##"
        ErrorToken "#\\😀§0060"
        error: "#\\😀§0060": unexpected characters
    "##]],
    );
}

#[test]
fn an_empty_text_is_the_end_of_the_file_alone() {
    let lexed = lex(&java(""));
    assert_eq!(lexed.tokens.len(), 1);
    assert_eq!(lexed.tokens[0].kind, TokenKind::Eof);
    assert!(lexed.tokens[0].range.is_empty());
    assert_eq!(lexed.errors, []);
}

/// JLS 3.3.
#[test]
fn a_malformed_escape_is_reported_once_with_its_digits() {
    assert_tokens(
        "§uu12\\§",
        &expect![[r#"
            ErrorToken "§uu12\\§"
            error: "§uu12": a Unicode escape needs four hexadecimal digits
            error: "§uu12\\§": unexpected characters
        "#]],
    );
}

/// JLS 3.3.
#[test]
fn a_malformed_escape_among_other_characters_has_an_error_of_its_own() {
    assert_tokens(
        "#§#",
        &expect![[r##"
        ErrorToken "#§#"
        error: "#§#": unexpected characters
        error: "§": a Unicode escape needs four hexadecimal digits
    "##]],
    );
}

/// JLS 3.3.
#[test]
fn a_surrogate_with_no_partner_starts_no_token() {
    assert_tokens(
        "§D83D",
        &expect![[r#"
        ErrorToken "§D83D"
        error: "§D83D": unexpected characters
    "#]],
    );
}
