//! What the lexer promises of any text, on texts made at random.

use ferrocup_java_lexer::{check, lex, units};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};
use proptest::prelude::*;
use proptest::sample::select;

/// Pieces of Java that a token starts with, ends with, or goes on with.
const PIECES: &[&str] = &[
    " ", "\t", "\n", "\r", "\r\n", "\u{1A}", "/", "/*", "*/", "//", "///", "/**", "*", "'", "\"",
    "\"\"\"", "\\", "\\s", "\\7", "u", "0", "9", "0x", "0b", "_", ".", "e", "p", "f", "L", "+",
    "-", ">", "<", "=", "&", "|", ":", "class", "a", "é", "中", "𝐀", "\u{200B}", "\u{301}",
    "\u{A0}", "#",
];

fn version() -> impl Strategy<Value = JavaVersion> {
    select(JavaVersion::all().collect::<Vec<_>>())
}

/// A text of any characters, or one of pieces of Java. In the second, each piece may be written with
/// Unicode escapes, and an escape may be malformed or a surrogate with no partner.
fn text() -> impl Strategy<Value = SourceText> {
    let escape = |unit: u16| format!("\\u{unit:04x}");
    let plain = select(PIECES).prop_map(str::to_owned);
    // Which backslash starts an escape depends on the run of them, so runs have to be common.
    let backslash = select(&["\\", concat!("\\", "u005c")][..]).prop_map(str::to_owned);
    let escaped = select(PIECES).prop_map(move |piece| piece.encode_utf16().map(escape).collect());
    let odd = select(
        &[
            "\\u",
            "\\u00",
            "\\uu",
            concat!("\\", "ud835"),
            concat!("\\", "udc00"),
        ][..],
    )
    .prop_map(str::to_owned);
    let pieces = prop::collection::vec(
        prop_oneof![6 => plain, 3 => escaped, 1 => odd, 3 => backslash],
        0..40,
    );
    prop_oneof![
        pieces.prop_map(|pieces| pieces.concat()),
        prop::collection::vec(any::<char>(), 0..40).prop_map(String::from_iter),
    ]
    .prop_filter_map("a byte-order mark is refused", |text| {
        SourceText::from_string(text).ok()
    })
}

proptest! {
    /// Every byte is in exactly one token, no token ends inside a character or an escape, and the
    /// errors are in order. With debug assertions on, `lex` compares the fast paths with the cursor
    /// too.
    #[test]
    fn the_result_for_any_text_keeps_what_the_lexer_promises(
        text in text(),
        version in version(),
    ) {
        let lexed = lex(&text, version);
        prop_assert_eq!(check(&text, &lexed), Ok(()));
    }

    #[test]
    fn units_cover_their_range_and_are_the_same_from_any_of_them(text in text()) {
        let range = |start| {
            TextRange::new(start, Offset::from_usize(text.as_str().len())?)
        };
        let whole = range(Offset::default()).and_then(|range| units(&text, range));
        let whole: Vec<_> = whole.into_iter().flatten().collect();
        let mut end = Offset::default();
        for (index, unit) in whole.iter().enumerate() {
            prop_assert_eq!(unit.range.start(), end);
            prop_assert!(!unit.range.is_empty());
            end = unit.range.end();
            let rest = range(unit.range.start()).and_then(|range| units(&text, range));
            prop_assert!(rest.into_iter().flatten().eq(whole[index..].iter().copied()));
        }
        prop_assert_eq!(end.to_usize(), text.as_str().len());
    }
}
