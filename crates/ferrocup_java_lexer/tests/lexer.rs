//! Small inputs, and the tokens and errors that the lexer gives for each.
#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a test may stop at the first thing that is wrong"
)]

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use ferrocup_java_lexer::{LexErrorKind, TokenKind, check, lex, name_text};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

/// The text in which `§` stands for a backslash and a `u`, so that no Unicode escape is written in
/// this file.
fn java(text: &str) -> SourceText {
    SourceText::from_string(text.replace('§', "\\u")).unwrap()
}

/// The tokens of a text with their texts, and then its errors. The end of the file is left out.
fn show(text: &str, version: JavaVersion) -> String {
    let text = java(text);
    let lexed = lex(&text, version);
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

/// Compares what the newest version gives.
fn assert_tokens(text: &str, expected: &Expect) {
    expected.assert_eq(&show(text, JavaVersion::NEWEST));
}

/// Whether a text is lexed as one token with no error, at every version.
fn is_one_token(text: &str) -> bool {
    let text = java(text);
    JavaVersion::all().all(|version| {
        let lexed = lex(&text, version);
        lexed.tokens.len() == 2 && lexed.errors.is_empty()
    })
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
    let lexed = lex(&java(""), JavaVersion::NEWEST);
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
        ErrorToken "\\"
        Identifier "uuu12"
        ErrorToken "\\\\"
        Identifier "u"
        error: "§uu12": a Unicode escape needs four hexadecimal digits
        error: "\\\\": unexpected characters
    "#]],
    );
}

/// JLS 3.3.
#[test]
fn a_malformed_escape_among_other_characters_has_an_error_of_its_own() {
    assert_tokens(
        "#§#",
        &expect![[r##"
        ErrorToken "#\\"
        Identifier "u"
        ErrorToken "#"
        error: "#\\": unexpected characters
        error: "§": a Unicode escape needs four hexadecimal digits
        error: "#": unexpected characters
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

/// JLS 3.8 and 3.9.
#[test]
fn a_word_is_a_reserved_word_or_a_name() {
    assert_tokens(
        "class Class classes $ _ _a a1 été 中 𝐀",
        &expect![[r#"
        ClassKw "class"
        Whitespace " "
        Identifier "Class"
        Whitespace " "
        Identifier "classes"
        Whitespace " "
        Identifier "$"
        Whitespace " "
        Identifier "_"
        Whitespace " "
        Identifier "_a"
        Whitespace " "
        Identifier "a1"
        Whitespace " "
        Identifier "été"
        Whitespace " "
        Identifier "中"
        Whitespace " "
        Identifier "𝐀"
    "#]],
    );
}

/// JLS 3.9: a contextual keyword is a name to the lexer.
#[test]
fn a_contextual_keyword_is_a_name() {
    assert_tokens(
        "record var non",
        &expect![[r#"
        Identifier "record"
        Whitespace " "
        Identifier "var"
        Whitespace " "
        Identifier "non"
    "#]],
    );
}

/// JLS 3.10.3 and 3.10.8.
#[test]
fn true_false_and_null_have_kinds_of_their_own() {
    assert_tokens(
        "true false null True",
        &expect![[r#"
        True "true"
        Whitespace " "
        False "false"
        Whitespace " "
        Null "null"
        Whitespace " "
        Identifier "True"
    "#]],
    );
}

/// JLS 3.3 and 3.9.
#[test]
fn a_name_and_a_keyword_may_be_written_with_escapes() {
    assert_tokens(
        "§0063la§uu0073s §D835§DC00b §0061",
        &expect![[r#"
        ClassKw "§0063la§uu0073s"
        Whitespace " "
        Identifier "§D835§DC00b"
        Whitespace " "
        Identifier "§0061"
    "#]],
    );
}

/// JLS 3.8. A mark and an ignorable character start no name.
#[test]
fn a_name_starts_with_a_letter() {
    assert_tokens(
        "\u{301}a\n\u{200B}b\n\u{0}c",
        &expect![[r#"
        ErrorToken "\u{301}"
        Identifier "a"
        LineTerminator "\n"
        ErrorToken "\u{200b}"
        Identifier "b"
        LineTerminator "\n"
        ErrorToken "\0"
        Identifier "c"
        error: "\u{301}": unexpected characters
        error: "\u{200b}": unexpected characters
        error: "\0": unexpected characters
    "#]],
    );
}

/// JLS 3.8. javac 8 and 27 were seen to read the first as the keyword.
#[test]
fn a_keyword_may_hold_ignorable_characters() {
    assert_tokens(
        "cl\u{200B}ass if\u{0} tr§00ADue a\u{1A}b",
        &expect![[r#"
            ClassKw "cl\u{200b}ass"
            Whitespace " "
            IfKw "if\0"
            Whitespace " "
            True "tr§00ADue"
            Whitespace " "
            Identifier "a\u{1a}b"
        "#]],
    );
}

/// JLS 3.8. The javac of each JDK from 8 to 27 keeps an ignorable character outside the Basic
/// Multilingual Plane, so this word is no keyword, and the name is not `ab`.
#[test]
fn a_name_keeps_an_ignorable_character_outside_the_basic_multilingual_plane() {
    for word in ["cl\u{E0001}ass", "cl§DB40§DC01ass"] {
        for version in JavaVersion::all() {
            let lexed = lex(&java(word), version);
            assert_eq!(lexed.tokens[0].kind, TokenKind::Identifier, "{word}");
            assert_eq!(lexed.tokens.len(), 2);
        }
    }
    let text = name_text("a\u{E0001}b", JavaVersion::NEWEST);
    assert_eq!(text, "a\u{E0001}b");
}

/// JLS 3.3: a malformed escape ends a name.
#[test]
fn a_malformed_escape_is_no_part_of_a_name() {
    assert_tokens(
        "ab§12",
        &expect![[r#"
        Identifier "ab"
        ErrorToken "\\"
        Identifier "u12"
        error: "§12": a Unicode escape needs four hexadecimal digits
    "#]],
    );
}

/// JLS 3.8. U+20BF is a currency symbol from Unicode 10.0, which Java 11 follows.
#[test]
fn a_name_follows_the_unicode_version_of_java() {
    let java_10 = expect![[r#"
        Identifier "a"
        ErrorToken "₿"
        error: "₿": unexpected characters
    "#]];
    java_10.assert_eq(&show("a\u{20BF}", JavaVersion::JAVA_10));
    let java_11 = expect![[r#"
        Identifier "a₿"
    "#]];
    java_11.assert_eq(&show("a\u{20BF}", JavaVersion::JAVA_11));
}

#[test]
fn two_names_with_the_same_text_for_comparing_are_the_same_name() {
    let text = |written: &str, version| {
        let written = java(written);
        name_text(written.as_str(), version).into_owned()
    };
    for written in ["abc", "a§0062c", "a\u{200B}b\u{0}c", "§uu0061§00ADbc"] {
        assert_eq!(text(written, JavaVersion::JAVA_8), "abc", "{written}");
    }
    assert_eq!(text("§D835§DC00", JavaVersion::JAVA_8), "𝐀");
    // U+180E is in no name at Java 8, and is ignored in one from Java 9.
    assert_eq!(text("a\u{180E}", JavaVersion::JAVA_8), "a\u{180E}");
    assert_eq!(text("a\u{180E}", JavaVersion::JAVA_9), "a");
}

/// JLS 3.10.1.
#[test]
fn an_integer_has_a_kind_for_its_type() {
    assert_tokens(
        "0 7 1_0__0 0L 9l 017 0_7 0x1F 0XaBl 0b01 0B1L 0x1_f",
        &expect![[r#"
            IntLiteral "0"
            Whitespace " "
            IntLiteral "7"
            Whitespace " "
            IntLiteral "1_0__0"
            Whitespace " "
            LongLiteral "0L"
            Whitespace " "
            LongLiteral "9l"
            Whitespace " "
            IntLiteral "017"
            Whitespace " "
            IntLiteral "0_7"
            Whitespace " "
            IntLiteral "0x1F"
            Whitespace " "
            LongLiteral "0XaBl"
            Whitespace " "
            IntLiteral "0b01"
            Whitespace " "
            LongLiteral "0B1L"
            Whitespace " "
            IntLiteral "0x1_f"
        "#]],
    );
}

/// JLS 3.10.2.
#[test]
fn a_floating_point_number_has_a_kind_for_its_type() {
    assert_tokens(
        "1. 1.5 .5 1e3 1E+3 1.e-3f 1f 1D 09.5 09e1 08f 1_0.0_1e1_0 0x1p3 0x.8P-1f 0x1.p+1d",
        &expect![[r#"
            DoubleLiteral "1."
            Whitespace " "
            DoubleLiteral "1.5"
            Whitespace " "
            DoubleLiteral ".5"
            Whitespace " "
            DoubleLiteral "1e3"
            Whitespace " "
            DoubleLiteral "1E+3"
            Whitespace " "
            FloatLiteral "1.e-3f"
            Whitespace " "
            FloatLiteral "1f"
            Whitespace " "
            DoubleLiteral "1D"
            Whitespace " "
            DoubleLiteral "09.5"
            Whitespace " "
            DoubleLiteral "09e1"
            Whitespace " "
            FloatLiteral "08f"
            Whitespace " "
            DoubleLiteral "1_0.0_1e1_0"
            Whitespace " "
            DoubleLiteral "0x1p3"
            Whitespace " "
            FloatLiteral "0x.8P-1f"
            Whitespace " "
            DoubleLiteral "0x1.p+1d"
        "#]],
    );
}

/// JLS 3.3.
#[test]
fn a_number_may_be_written_with_escapes() {
    assert_tokens(
        "§0030§0078§0031§0046 1§002e5§0066",
        &expect![[r#"
        IntLiteral "§0030§0078§0031§0046"
        Whitespace " "
        FloatLiteral "1§002e5§0066"
    "#]],
    );
}

/// JLS 3.10.1 and 3.10.2. javac 27 was seen to reject one of each.
#[test]
fn a_wrong_number_is_one_token_with_one_error() {
    assert_tokens(
        "0x 0b 0xL 0x.p1 1_ 0x_1 1_.5 1._5 1e_5 1_L 09 0_8L 0b12 0b9_ 1e 1e+f 0x1p 0x1.8 0x1.",
        &expect![[r#"
            IntLiteral "0x"
            Whitespace " "
            IntLiteral "0b"
            Whitespace " "
            LongLiteral "0xL"
            Whitespace " "
            DoubleLiteral "0x.p1"
            Whitespace " "
            IntLiteral "1_"
            Whitespace " "
            IntLiteral "0x_1"
            Whitespace " "
            DoubleLiteral "1_.5"
            Whitespace " "
            DoubleLiteral "1._5"
            Whitespace " "
            DoubleLiteral "1e_5"
            Whitespace " "
            LongLiteral "1_L"
            Whitespace " "
            IntLiteral "09"
            Whitespace " "
            LongLiteral "0_8L"
            Whitespace " "
            IntLiteral "0b12"
            Whitespace " "
            IntLiteral "0b9_"
            Whitespace " "
            DoubleLiteral "1e"
            Whitespace " "
            FloatLiteral "1e+f"
            Whitespace " "
            DoubleLiteral "0x1p"
            Whitespace " "
            DoubleLiteral "0x1.8"
            Whitespace " "
            DoubleLiteral "0x1."
            error: "0x": this number has no digits
            error: "0b": this number has no digits
            error: "0xL": this number has no digits
            error: "0x.p1": this number has no digits
            error: "1_": an underscore in a number must be between two digits
            error: "0x_1": an underscore in a number must be between two digits
            error: "1_.5": an underscore in a number must be between two digits
            error: "1._5": an underscore in a number must be between two digits
            error: "1e_5": an underscore in a number must be between two digits
            error: "1_L": an underscore in a number must be between two digits
            error: "09": a number that starts with `0` is octal, and cannot hold an `8` or a `9`
            error: "0_8L": a number that starts with `0` is octal, and cannot hold an `8` or a `9`
            error: "0b12": a binary number can only hold the digits `0` and `1`
            error: "0b9_": an underscore in a number must be between two digits
            error: "1e": the exponent of this number has no digits
            error: "1e+f": the exponent of this number has no digits
            error: "0x1p": the exponent of this number has no digits
            error: "0x1.8": a hexadecimal floating-point number needs a `p` exponent
            error: "0x1.": a hexadecimal floating-point number needs a `p` exponent
        "#]],
    );
}

/// JLS 3.2: the longest token is taken, and what cannot go on with it starts the next.
#[test]
fn a_number_ends_where_no_part_of_a_number_goes_on() {
    assert_tokens(
        "1a 1.5L 0b1f 0x1g 1..2 1é",
        &expect![[r#"
        IntLiteral "1"
        Identifier "a"
        Whitespace " "
        DoubleLiteral "1.5"
        Identifier "L"
        Whitespace " "
        IntLiteral "0b1"
        Identifier "f"
        Whitespace " "
        IntLiteral "0x1"
        Identifier "g"
        Whitespace " "
        DoubleLiteral "1."
        DoubleLiteral ".2"
        Whitespace " "
        IntLiteral "1"
        Identifier "é"
    "#]],
    );
}

/// JLS 3.10.4.
#[test]
fn a_character_literal_holds_one_unit_or_one_escape_sequence() {
    assert_tokens(
        r#"'a' '"' 'é' '§0041' '§D800' '\'' '\\' '\0' '\47' '\377' '§005c'' '§005c§005c'"#,
        &expect![[r#"
            CharLiteral "'a'"
            Whitespace " "
            CharLiteral "'\"'"
            Whitespace " "
            CharLiteral "'é'"
            Whitespace " "
            CharLiteral "'§0041'"
            Whitespace " "
            CharLiteral "'§D800'"
            Whitespace " "
            CharLiteral "'\\''"
            Whitespace " "
            CharLiteral "'\\\\'"
            Whitespace " "
            CharLiteral "'\\0'"
            Whitespace " "
            CharLiteral "'\\47'"
            Whitespace " "
            CharLiteral "'\\377'"
            Whitespace " "
            CharLiteral "'§005c''"
            Whitespace " "
            CharLiteral "'§005c§005c'"
        "#]],
    );
}

/// JLS 3.10.4.
#[test]
fn a_wrong_character_literal_is_one_token_that_ends_at_its_quote() {
    assert_tokens(
        r"'' 'ab' 'a\'b' '😀' '😀b' '§D83D§DE00' '\400' '§12' 'a§'",
        &expect![[r#"
            CharLiteral "''"
            Whitespace " "
            CharLiteral "'ab'"
            Whitespace " "
            CharLiteral "'a\\'b'"
            Whitespace " "
            CharLiteral "'😀'"
            Whitespace " "
            CharLiteral "'😀b'"
            Whitespace " "
            CharLiteral "'§D83D§DE00'"
            Whitespace " "
            CharLiteral "'\\400'"
            Whitespace " "
            CharLiteral "'§12'"
            Whitespace " "
            CharLiteral "'a§'"
            error: "''": a character literal cannot be empty
            error: "'ab'": a character literal can only hold one character
            error: "'a\\'b'": a character literal can only hold one character
            error: "'😀'": this character does not fit in a `char`, and can only be written in a string
            error: "'😀b'": a character literal can only hold one character
            error: "'§D83D§DE00'": this character does not fit in a `char`, and can only be written in a string
            error: "'\\400'": a character literal can only hold one character
            error: "§12": a Unicode escape needs four hexadecimal digits
            error: "§": a Unicode escape needs four hexadecimal digits
        "#]],
    );
}

/// JLS 3.10.4.
#[test]
fn a_character_outside_the_basic_multilingual_plane_is_no_character_literal() {
    for version in JavaVersion::all() {
        for literal in ["'😀'", "'§D83D§DE00'"] {
            let lexed = lex(&java(literal), version);
            let kinds: Vec<_> = lexed.errors.iter().map(|error| error.kind).collect();
            assert_eq!(kinds, [LexErrorKind::LargeCharacterLiteral], "{literal}");
        }
    }
}

/// JLS 3.10.4.
#[test]
fn a_character_literal_with_no_end_is_its_first_unit() {
    assert_tokens(
        "'abc\n'\\n;",
        &expect![[r#"
        CharLiteral "'a"
        Identifier "bc"
        LineTerminator "\n"
        CharLiteral "'\\n"
        Semi ";"
        error: "'a": this character literal has no closing `'`
        error: "'\\n": this character literal has no closing `'`
    "#]],
    );
    assert_tokens(
        "'\n'§000a'\\\n'",
        &expect![[r#"
        CharLiteral "'"
        LineTerminator "\n"
        CharLiteral "'"
        LineTerminator "§000a"
        CharLiteral "'\\"
        LineTerminator "\n"
        CharLiteral "'"
        error: "'": this character literal has no closing `'`
        error: "'": this character literal has no closing `'`
        error: "'\\": this character literal has no closing `'`
        error: "'": this character literal has no closing `'`
    "#]],
    );
    assert_tokens(
        r"'a\'b\'c",
        &expect![[r#"
        CharLiteral "'a"
        ErrorToken "\\"
        CharLiteral "'b"
        ErrorToken "\\"
        CharLiteral "'c"
        error: "'a": this character literal has no closing `'`
        error: "\\": unexpected characters
        error: "'b": this character literal has no closing `'`
        error: "\\": unexpected characters
        error: "'c": this character literal has no closing `'`
    "#]],
    );
}

/// JLS 3.10.5.
#[test]
fn a_string_goes_up_to_its_closing_quote() {
    assert_tokens(
        r#""" "a 'b' /* é😀" "\"\\" "§0022 "\§0022§0022 "§005c"§005c§005c" "§D800""#,
        &expect![[r#"
            StringLiteral "\"\""
            Whitespace " "
            StringLiteral "\"a 'b' /* é😀\""
            Whitespace " "
            StringLiteral "\"\\\"\\\\\""
            Whitespace " "
            StringLiteral "\"§0022"
            Whitespace " "
            StringLiteral "\"\\§0022§0022"
            Whitespace " "
            StringLiteral "\"§005c\"§005c§005c\""
            Whitespace " "
            StringLiteral "\"§D800\""
        "#]],
    );
}

/// JLS 3.10.5.
#[test]
fn a_string_with_no_end_goes_up_to_the_end_of_its_line() {
    assert_tokens(
        "\"a\n\"b\r\n\"c§000a\"d\\\n\"",
        &expect![[r#"
        StringLiteral "\"a"
        LineTerminator "\n"
        StringLiteral "\"b"
        LineTerminator "\r\n"
        StringLiteral "\"c"
        LineTerminator "§000a"
        StringLiteral "\"d\\"
        LineTerminator "\n"
        StringLiteral "\""
        error: "\"a": this string has no closing `"`
        error: "\"b": this string has no closing `"`
        error: "\"c": this string has no closing `"`
        error: "\"d\\": this string has no closing `"`
        error: "\"": this string has no closing `"`
    "#]],
    );
    assert_tokens(
        r#""a\"#,
        &expect![[r#"
        StringLiteral "\"a\\"
        error: "\"a\\": this string has no closing `"`
    "#]],
    );
}

/// JLS 3.10.7.
#[test]
fn an_escape_sequence_is_one_of_those_of_the_specification() {
    assert_tokens(
        r#""\b\s\t\n\f\r\"\'\\\0\78\1234\u" "\q\x\8\é\😀\ \§0062\§12""#,
        &expect![[r#"
            StringLiteral "\"\\b\\s\\t\\n\\f\\r\\\"\\'\\\\\\0\\78\\1234§\""
            Whitespace " "
            StringLiteral "\"\\q\\x\\8\\é\\😀\\ \\§0062\\§12\""
            error: "§": a Unicode escape needs four hexadecimal digits
            error: "\\q": a backslash here must start an escape sequence
            error: "\\x": a backslash here must start an escape sequence
            error: "\\8": a backslash here must start an escape sequence
            error: "\\é": a backslash here must start an escape sequence
            error: "\\😀": a backslash here must start an escape sequence
            error: "\\ ": a backslash here must start an escape sequence
        "#]],
    );
}

/// JLS 3.10.6.
#[test]
fn a_text_block_goes_up_to_the_next_three_quotes() {
    assert_tokens(
        "\"\"\"\n\"\"\"",
        &expect![[r#"
        TextBlock "\"\"\"\n\"\"\""
    "#]],
    );
    assert_tokens(
        "\"\"\" \t\u{C}\r\n a \"b\" \"\"c\\\"\"\"\\\n\\\r\n\"\"\"\"",
        &expect![[r#"
            TextBlock "\"\"\" \t\u{c}\r\n a \"b\" \"\"c\\\"\"\"\\\n\\\r\n\"\"\""
            StringLiteral "\""
            error: "\"": this string has no closing `"`
        "#]],
    );
}

/// JLS 3.3 and 3.10.6. javac 27 was seen to read an escaped line terminator after the quotes.
#[test]
fn a_text_block_may_be_written_with_escapes() {
    assert_tokens(
        "§0022\"§0022§0020§000d§000a \\§000a \\§0022\"\"\"§0022§0022",
        &expect![[r#"
            TextBlock "§0022\"§0022§0020§000d§000a \\§000a \\§0022\"\"\""
            StringLiteral "§0022§0022"
        "#]],
    );
}

/// JLS 3.10.6.
#[test]
fn text_after_the_opening_quotes_is_an_error_and_the_block_is_one_token() {
    assert_tokens(
        "\"\"\" a \\\"\"\" \\\n b\\q \"\"\";",
        &expect![[r#"
        TextBlock "\"\"\" a \\\"\"\" \\\n b\\q \"\"\""
        Semi ";"
        error: "a \\\"\"\" \\": the text of a text block must start on the line after its opening quotes
        error: "\\q": a backslash here must start an escape sequence
    "#]],
    );
    assert_tokens(
        "\"\"\"\"\"\";",
        &expect![[r#"
        TextBlock "\"\"\"\"\"\""
        Semi ";"
        error: "\"\"\"": the text of a text block must start on the line after its opening quotes
    "#]],
    );
    assert_tokens(
        "\"\"\"a\"\"\";",
        &expect![[r#"
        TextBlock "\"\"\"a\"\"\""
        Semi ";"
        error: "a": the text of a text block must start on the line after its opening quotes
    "#]],
    );
}

/// JLS 3.10.6.
#[test]
fn a_text_block_with_no_end_goes_up_to_the_end_of_the_file() {
    assert_tokens(
        "\"\"\"\n a \"\"\n;",
        &expect![[r#"
        TextBlock "\"\"\"\n a \"\"\n;"
        error: "\"\"\"": this text block has no closing `"""`
    "#]],
    );
    assert_tokens(
        "\"\"\"",
        &expect![[r#"
        TextBlock "\"\"\""
        error: "\"\"\"": this text block has no closing `"""`
    "#]],
    );
    assert_tokens(
        "\"\"\"\n\\",
        &expect![[r#"
        TextBlock "\"\"\"\n\\"
        error: "\"\"\"": this text block has no closing `"""`
    "#]],
    );
}

/// JEP 378. Each is reported wherever it is.
#[test]
fn what_java_15_added_is_read_before_it_with_an_error_that_names_it() {
    let text = "\"\"\"\n\\s\"\"\" \"\\s\" '\\s'";
    let java_14 = expect![[r#"
        TextBlock "\"\"\"\n\\s\"\"\""
        Whitespace " "
        StringLiteral "\"\\s\""
        Whitespace " "
        CharLiteral "'\\s'"
        error: "\"\"\"": a text block needs Java 15
        error: "\\s": the escape sequence `\s` needs Java 15
        error: "\\s": the escape sequence `\s` needs Java 15
        error: "\\s": the escape sequence `\s` needs Java 15
    "#]];
    java_14.assert_eq(&show(text, JavaVersion::JAVA_14));
    let java_15 = expect![[r#"
        TextBlock "\"\"\"\n\\s\"\"\""
        Whitespace " "
        StringLiteral "\"\\s\""
        Whitespace " "
        CharLiteral "'\\s'"
    "#]];
    java_15.assert_eq(&show(text, JavaVersion::JAVA_15));
}

/// JLS 3.9, 3.10.3, 3.10.8, 3.11 and 3.12.
#[test]
fn every_kind_with_a_fixed_text_is_the_kind_of_that_text() {
    for &kind in TokenKind::ALL {
        let Some(text) = kind.fixed_text() else {
            continue;
        };
        let mut escaped = String::new();
        for character in text.chars() {
            write!(escaped, "§{:04x}", u32::from(character)).unwrap();
        }
        for text in [text, &escaped] {
            assert!(is_one_token(text), "{text}");
            let lexed = lex(&java(text), JavaVersion::NEWEST);
            assert_eq!(lexed.tokens[0].kind, kind, "{text}");
        }
    }
}

/// JLS 3.2: the longest token is taken.
#[test]
fn an_operator_is_the_longest_that_there_is() {
    assert_tokens(
        "a+++b --->c <<<= ==== ..... ::: &&&= !== /=* .5.",
        &expect![[r#"
            Identifier "a"
            PlusPlus "++"
            Plus "+"
            Identifier "b"
            Whitespace " "
            MinusMinus "--"
            Arrow "->"
            Identifier "c"
            Whitespace " "
            LtLt "<<"
            LtEq "<="
            Whitespace " "
            EqEq "=="
            EqEq "=="
            Whitespace " "
            Ellipsis "..."
            Dot "."
            Dot "."
            Whitespace " "
            ColonColon "::"
            Colon ":"
            Whitespace " "
            AmpAmp "&&"
            AmpEq "&="
            Whitespace " "
            BangEq "!="
            Eq "="
            Whitespace " "
            SlashEq "/="
            Star "*"
            Whitespace " "
            DoubleLiteral ".5"
            Dot "."
        "#]],
    );
}

/// JLS 3.5: where a `>` closes type arguments, it is a token of its own.
#[test]
fn a_greater_than_sign_is_never_joined_to_another() {
    assert_tokens(
        ">> >>> >>= >>>= >== ->>",
        &expect![[r#"
        Gt ">"
        Gt ">"
        Whitespace " "
        Gt ">"
        Gt ">"
        Gt ">"
        Whitespace " "
        Gt ">"
        GtEq ">="
        Whitespace " "
        Gt ">"
        Gt ">"
        GtEq ">="
        Whitespace " "
        GtEq ">="
        Eq "="
        Whitespace " "
        Arrow "->"
        Gt ">"
    "#]],
    );
}

/// JLS 3.3.
#[test]
fn an_operator_may_be_written_with_escapes() {
    assert_tokens(
        "+§002b§002B= -§u003e<§003C§003d",
        &expect![[r#"
        PlusPlus "+§002b"
        PlusEq "§002B="
        Whitespace " "
        Arrow "-§u003e"
        LtLtEq "<§003C§003d"
    "#]],
    );
}

#[test]
fn a_whole_file_is_lexed() {
    assert_tokens(
        "/** A. */\nclass A<T> {\n  int a = b[0] >>> 1; // c\n}\n",
        &expect![[r#"
            DocComment "/** A. */"
            LineTerminator "\n"
            ClassKw "class"
            Whitespace " "
            Identifier "A"
            Lt "<"
            Identifier "T"
            Gt ">"
            Whitespace " "
            LBrace "{"
            LineTerminator "\n"
            Whitespace "  "
            IntKw "int"
            Whitespace " "
            Identifier "a"
            Whitespace " "
            Eq "="
            Whitespace " "
            Identifier "b"
            LBracket "["
            IntLiteral "0"
            RBracket "]"
            Whitespace " "
            Gt ">"
            Gt ">"
            Gt ">"
            Whitespace " "
            IntLiteral "1"
            Semi ";"
            Whitespace " "
            LineComment "// c"
            LineTerminator "\n"
            RBrace "}"
            LineTerminator "\n"
        "#]],
    );
}

/// JLS 3.3. The `a` ends the run of backslashes, however it is read, so the escape is one.
#[test]
fn an_escape_after_a_backslash_and_a_letter_is_read() {
    assert_tokens(
        "//\\a§000ab",
        &expect![[r#"
        LineComment "//\\a"
        LineTerminator "§000a"
        Identifier "b"
    "#]],
    );
    assert_tokens(
        "/*\\a§002a/",
        &expect![[r#"
        BlockComment "/*\\a§002a/"
    "#]],
    );
}
