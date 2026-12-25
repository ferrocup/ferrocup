//! What the parser promises of any text, and how much it looks at.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose texts can always be parsed"
)]

use std::sync::Arc;

use ferrocup_java_lexer::{Token, lex};
use ferrocup_java_parser::{NESTING_LIMIT, Parsed, parse};
use ferrocup_java_syntax::{WalkEvent, check};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;
use proptest::prelude::*;
use proptest::sample::select;

const PIECES: &[&str] = &[
    "package",
    "import",
    "static",
    "module",
    "class",
    "a",
    "b",
    "_",
    "record",
    ".",
    ";",
    "*",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "+",
    "1",
    "'a'",
    "\"b\"",
    "\"\"\"\nc\"\"\"",
    "\"\\s\"",
    " ",
    "\n",
    "/**/",
    "// d\n",
    "/*",
    "#",
    "''",
    "\u{1A}",
];

fn version() -> impl Strategy<Value = JavaVersion> {
    select(JavaVersion::all().collect::<Vec<_>>())
}

/// Pieces of Java, most of them with a space between, or any characters.
fn text() -> impl Strategy<Value = SourceText> {
    let piece = (select(PIECES), prop_oneof![4 => Just(" "), 1 => Just("")]);
    prop_oneof![
        4 => prop::collection::vec(piece, 0..40)
            .prop_map(|pieces| pieces.into_iter().flat_map(|(piece, space)| [piece, space]).collect()),
        1 => prop::collection::vec(any::<char>(), 0..40).prop_map(String::from_iter),
    ]
    .prop_filter_map("a byte-order mark is refused", |text| {
        SourceText::from_string(text).ok()
    })
}

proptest! {
    #[test]
    fn any_text_gives_a_tree_that_keeps_every_promise(text in text(), version in version()) {
        let text = Arc::new(text);
        let parsed = parse(&text, version);
        prop_assert!(parsed.is_ok(), "{:?}", parsed);
        let Parsed { tree, errors, .. } = parsed.unwrap();
        prop_assert_eq!(check(&tree), Ok(()));
        prop_assert_eq!(tree.text().as_str(), text.as_str());

        let lexed = lex(&text, version);
        let tokens = tree.tokens().map(|token| Token {
            kind: token.lexer_kind(),
            range: token.range(),
        });
        prop_assert!(tokens.eq(lexed.tokens));

        let mut depth = 0;
        for event in tree.root().walk() {
            match event {
                WalkEvent::Enter(_) => depth += 1,
                WalkEvent::Leave(_) => depth -= 1,
            }
            prop_assert!(depth <= NESTING_LIMIT);
        }

        prop_assert!(errors.is_sorted_by_key(|error| error.range.start()));
        for error in &errors {
            prop_assert!(text.as_str().get(error.range.to_usize()).is_some());
        }
        // A tree with a mark comes with an error, and no error of the lexer is lost.
        prop_assert!(!tree.has_errors() || !errors.is_empty());
        prop_assert!(errors.len() >= lexed.errors.len());
    }
}

/// How often the parser looks at a token of a text.
fn looks(text: &str) -> u64 {
    let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
    parse(&text, JavaVersion::NEWEST).unwrap().looks
}

#[test]
fn twice_the_code_takes_twice_the_looks() {
    for (before, repeated, after) in [
        ("", "import a.b;", ""),
        ("", "import a;", ""),
        ("", ";", ""),
        ("", ";", "import a.b;"),
        ("import a", ".a", ";"),
        ("import a", ".", ";"),
        ("import a", " a", ";"),
        ("", "import", ""),
        ("", "package a;", ""),
        ("", "a", ""),
        ("", "(", ""),
        ("", ")", ""),
        ("", "([", ""),
        ("", "()", ""),
        ("", "(;", ""),
        ("((((", ")]", ""),
        ("", "import a.*(", ""),
    ] {
        let of = |count: usize| {
            looks(&format!(
                "{before}{}{after}",
                format!(" {repeated}").repeat(count)
            ))
        };
        let (once, twice) = (of(2_000), of(4_000));
        assert!(2 * twice < 5 * once, "{repeated:?}: {once} and {twice}");
    }
}
