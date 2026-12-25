//! The kinds of token, compared with lists written here from the Java Language Specification.

use ferrocup_java_lexer::{ContextualKeyword, TokenKind};

/// The reserved words of section 3.9, without `_`.
const RESERVED: [&str; 50] = [
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "try",
    "void",
    "volatile",
    "while",
];

/// The contextual keywords of section 3.9.
const CONTEXTUAL: [&str; 17] = [
    "exports",
    "module",
    "non-sealed",
    "open",
    "opens",
    "permits",
    "provides",
    "record",
    "requires",
    "sealed",
    "to",
    "transitive",
    "uses",
    "var",
    "when",
    "with",
    "yield",
];

/// The separators of section 3.11.
const SEPARATORS: [&str; 12] = [
    "(", ")", "{", "}", "[", "]", ";", ",", ".", "...", "@", "::",
];

/// The operators of section 3.12.
const OPERATORS: [&str; 38] = [
    "=", ">", "<", "!", "~", "?", ":", "->", "==", ">=", "<=", "!=", "&&", "||", "++", "--", "+",
    "-", "*", "/", "&", "|", "^", "%", "<<", ">>", ">>>", "+=", "-=", "*=", "/=", "&=", "|=", "^=",
    "%=", "<<=", ">>=", ">>>=",
];

/// The operators that the lexer gives as more than one token.
const IN_PARTS: [&str; 4] = [">>", ">>>", ">>=", ">>>="];

#[test]
fn every_fixed_text_of_the_specification_has_a_kind_and_nothing_else_does() {
    let mut expected: Vec<_> = [
        &RESERVED[..],
        &["true", "false", "null"],
        &SEPARATORS,
        &OPERATORS,
    ]
    .concat()
    .into_iter()
    .filter(|text| !IN_PARTS.contains(text))
    .collect();
    let mut texts: Vec<_> = TokenKind::ALL
        .iter()
        .filter_map(|kind| kind.fixed_text())
        .collect();
    expected.sort_unstable();
    texts.sort_unstable();
    assert_eq!(texts, expected);
}

#[test]
fn a_reserved_word_and_a_literal_word_are_found_by_their_text() {
    for word in [&RESERVED[..], &["true", "false", "null"]].concat() {
        let kind = TokenKind::from_word(word);
        assert_eq!(kind.and_then(TokenKind::fixed_text), Some(word));
    }
}

#[test]
fn no_other_text_is_a_reserved_word() {
    let others = ["", "Class", "classes", "name", "_"];
    for text in [&CONTEXTUAL[..], &SEPARATORS, &OPERATORS, &others].concat() {
        assert_eq!(TokenKind::from_word(text), None, "{text}");
    }
}

#[test]
fn the_contextual_keywords_are_those_of_the_specification_and_the_underscore() {
    let mut expected = [&CONTEXTUAL[..], &["_"]].concat();
    let mut words: Vec<_> = ContextualKeyword::ALL
        .iter()
        .map(|keyword| keyword.text())
        .collect();
    expected.sort_unstable();
    words.sort_unstable();
    assert_eq!(words, expected);
}

#[test]
fn a_contextual_keyword_of_one_token_is_found_by_its_text() {
    for &keyword in ContextualKeyword::ALL {
        let expected = (keyword != ContextualKeyword::NonSealedKw).then_some(keyword);
        assert_eq!(ContextualKeyword::from_word(keyword.text()), expected);
    }
    for text in RESERVED.iter().chain(&["", "Record", "records", "true"]) {
        assert_eq!(ContextualKeyword::from_word(text), None, "{text}");
    }
}
