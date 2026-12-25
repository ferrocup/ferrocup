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

/// JLS 3.4.
#[test]
fn a_line_terminator_is_one_token_however_it_is_written() {
    assert_tokens(
        "\n\r\r\n\n\r§000a§000d\n§000D§000A\r§000a§000d",
        &expect![[r#"
            LineTerminator "\n"
            LineTerminator "\r"
            LineTerminator "\r\n"
            LineTerminator "\n"
            LineTerminator "\r§000a"
            LineTerminator "§000d\n"
            LineTerminator "§000D§000A"
            LineTerminator "\r§000a"
            LineTerminator "§000d"
        "#]],
    );
}

/// JLS 3.4: nothing else ends a line. A vertical tab and the separators of Unicode start no token.
#[test]
fn no_other_character_is_a_line_terminator() {
    assert_tokens(
        "//\u{B}\u{85}\u{2028}\u{2029}\u{C}\n\u{B}\u{2028}",
        &expect![[r#"
            LineComment "//\u{b}\u{85}\u{2028}\u{2029}\u{c}"
            LineTerminator "\n"
            ErrorToken "\u{b}\u{2028}"
            error: "\u{b}\u{2028}": unexpected characters
        "#]],
    );
}

/// JLS 3.6.
#[test]
fn whitespace_is_a_run_of_spaces_tabs_and_form_feeds() {
    assert_tokens(
        " \t\u{C}§0020§0009 \n  \u{A0}",
        &expect![[r#"
        Whitespace " \t\u{c}§0020§0009 "
        LineTerminator "\n"
        Whitespace "  "
        ErrorToken "\u{a0}"
        error: "\u{a0}": unexpected characters
    "#]],
    );
}

/// JLS 3.5. javac 8 to 27 each accept the byte at the end of a file.
#[test]
fn a_ctrl_z_is_whitespace_as_the_last_thing_in_the_file_alone() {
    assert_tokens(
        " \u{1A}",
        &expect![[r#"
        Whitespace " "
        Whitespace "\u{1a}"
    "#]],
    );
    assert_tokens(
        "\n§001a",
        &expect![[r#"
        LineTerminator "\n"
        Whitespace "§001a"
    "#]],
    );
    assert_tokens(
        "\u{1A}\u{1A}",
        &expect![[r#"
        ErrorToken "\u{1a}"
        Whitespace "\u{1a}"
        error: "\u{1a}": unexpected characters
    "#]],
    );
    assert_tokens(
        "\u{1A} ",
        &expect![[r#"
        ErrorToken "\u{1a}"
        Whitespace " "
        error: "\u{1a}": unexpected characters
    "#]],
    );
}

/// JLS 3.7.
#[test]
fn a_line_comment_goes_up_to_the_line_terminator() {
    assert_tokens(
        "// a /* b\n//\r///c\r\n////",
        &expect![[r#"
        LineComment "// a /* b"
        LineTerminator "\n"
        LineComment "//"
        LineTerminator "\r"
        DocLineComment "///c"
        LineTerminator "\r\n"
        DocLineComment "////"
    "#]],
    );
}

/// JLS 3.4 and 3.7.
#[test]
fn an_escaped_line_terminator_ends_a_line_comment() {
    assert_tokens(
        "// a§000a///b§005c§u000d//",
        &expect![[r#"
        LineComment "// a"
        LineTerminator "§000a"
        DocLineComment "///b§005c"
        LineTerminator "§u000d"
        LineComment "//"
    "#]],
    );
}

/// JLS 3.7.
#[test]
fn a_block_comment_goes_up_to_the_first_end() {
    assert_tokens(
        "/* a /* // b */",
        &expect![[r#"
        BlockComment "/* a /* // b */"
    "#]],
    );
    assert_tokens(
        "/*\r\n * a **//***/",
        &expect![[r#"
        BlockComment "/*\r\n * a **/"
        DocComment "/***/"
    "#]],
    );
}

/// JLS 3.7. javac reads the first as a documentation comment.
#[test]
fn a_comment_of_four_characters_is_a_block_comment() {
    assert_tokens(
        "/**//***//*/*/",
        &expect![[r#"
        BlockComment "/**/"
        DocComment "/***/"
        BlockComment "/*/*/"
    "#]],
    );
}

/// JLS 3.3 and 3.7.
#[test]
fn a_comment_may_be_written_with_escapes() {
    assert_tokens(
        "§002f§002a a §002a/§002f**b*§002f/§002f/ c",
        &expect![[r#"
            BlockComment "§002f§002a a §002a/"
            DocComment "§002f**b*§002f"
            DocLineComment "/§002f/ c"
        "#]],
    );
}

/// JLS 3.3.
#[test]
fn a_comment_may_hold_any_unit_but_a_malformed_escape() {
    assert_tokens(
        "/* §D800 \\§0041 § */",
        &expect![[r#"
        BlockComment "/* §D800 \\§0041 § */"
        error: "§": a Unicode escape needs four hexadecimal digits
    "#]],
    );
}

/// JLS 3.7.
#[test]
fn a_block_comment_with_no_end_goes_up_to_the_end_of_the_file() {
    assert_tokens(
        "/* a\n// b *",
        &expect![[r#"
        BlockComment "/* a\n// b *"
        error: "/*": this comment has no closing `*/`
    "#]],
    );
    assert_tokens(
        "/**\n",
        &expect![[r#"
        DocComment "/**\n"
        error: "/*": this comment has no closing `*/`
    "#]],
    );
    assert_tokens(
        "/*/",
        &expect![[r#"
        BlockComment "/*/"
        error: "/*": this comment has no closing `*/`
    "#]],
    );
}
