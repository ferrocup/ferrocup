//! Properties that hold for any input.
//!
//! A failing case is not saved to a file. One that finds a bug is written again by hand, as a unit
//! test beside the code.

use ferrocup_text::{LineColumn, LineIndex, Offset, SourceText, TextError, TextRange};
use proptest::prelude::*;

/// The settings of every property here: `proptest`'s own, without the file of failing cases.
fn config() -> ProptestConfig {
    ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// One piece of a text: a line ending, a character chosen for its size in bytes and in UTF-16 or
/// because a terminal does not show it as it is, or any character at all.
fn piece() -> impl Strategy<Value = String> {
    let chosen = vec![
        'a', ' ', '\t', '\u{C}', '\u{1B}', '\u{85}', 'é', 'Ж', '\u{301}', '\u{200B}', '\u{202E}',
        '\u{2028}', '\u{FEFF}', '中', '😀', '𝄞',
    ];
    prop_oneof![
        3 => prop::sample::select(vec!["\n", "\r", "\r\n"]).prop_map(str::to_owned),
        4 => prop::sample::select(chosen).prop_map(String::from),
        2 => any::<char>().prop_map(String::from),
    ]
}

/// A text of up to 64 pieces.
fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(piece(), 0..64).prop_map(|pieces| pieces.concat())
}

/// The lines of `text` without their line endings, found by splitting it and not by an index.
fn split_lines(text: &str) -> Vec<&str> {
    text.split("\r\n")
        .flat_map(|part| part.split(['\r', '\n']))
        .collect()
}

/// Bytes that are not valid UTF-8 from the first one on, whatever comes after them.
fn invalid_bytes() -> impl Strategy<Value = &'static [u8]> {
    prop::sample::select(vec![
        b"\xFF".as_slice(),
        b"\x80",
        b"\xC3",
        b"\xF0\x9F",
        b"\xED\xA0\x80",
    ])
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn a_range_is_made_exactly_when_its_ends_are_in_order(start: u32, end: u32) {
        let range = TextRange::new(Offset::new(start), Offset::new(end));
        prop_assert_eq!(range.is_some(), start <= end);
        if let Some(range) = range {
            prop_assert_eq!(range.start().get(), start);
            prop_assert_eq!(range.end().get(), end);
            prop_assert_eq!(range.start().checked_add(range.len()), Some(range.end()));
            prop_assert_eq!(range.is_empty(), start == end);
        }
    }

    #[test]
    fn adding_to_an_offset_is_exact_or_refused(offset: u32, bytes: u32) {
        let sum = Offset::new(offset).checked_add(bytes).map(|sum| u64::from(sum.get()));
        let exact = u64::from(offset) + u64::from(bytes);
        prop_assert_eq!(sum, u32::try_from(exact).ok().map(u64::from));
    }

    #[test]
    fn the_index_has_as_many_lines_as_a_plain_split(text in text()) {
        let index = LineIndex::new(&text).unwrap();
        prop_assert_eq!(usize::try_from(index.last_line()).unwrap(), split_lines(&text).len() - 1);
    }

    #[test]
    fn bytes_and_a_string_are_refused_alike(text in text()) {
        let from_bytes = SourceText::from_bytes(text.clone().into_bytes());
        prop_assert_eq!(from_bytes.is_err(), text.starts_with('\u{FEFF}'));
        prop_assert_eq!(from_bytes, SourceText::from_string(text));
    }

    #[test]
    fn any_bytes_are_read_exactly_when_they_are_utf8_with_no_byte_order_mark(
        bytes in prop::collection::vec(any::<u8>(), 0..32),
    ) {
        let readable = std::str::from_utf8(&bytes).is_ok_and(|text| !text.starts_with('\u{FEFF}'));
        prop_assert_eq!(SourceText::from_bytes(bytes).is_ok(), readable);
    }

    #[test]
    fn invalid_utf8_is_refused_at_its_first_byte(
        before in text(),
        invalid in invalid_bytes(),
        after in text(),
    ) {
        let lines = split_lines(&before);
        let expected = if before.starts_with('\u{FEFF}') {
            TextError::ByteOrderMark
        } else {
            TextError::InvalidUtf8 {
                offset: Offset::from_usize(before.len()).unwrap(),
                at: LineColumn {
                    line: u32::try_from(lines.len() - 1).unwrap(),
                    column: u32::try_from(lines.last().unwrap().len()).unwrap(),
                },
            }
        };
        let bytes = [before.as_bytes(), invalid, after.as_bytes()].concat();
        prop_assert_eq!(SourceText::from_bytes(bytes), Err(expected));
    }
}
