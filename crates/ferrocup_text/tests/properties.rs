//! Properties that hold for any input.
//!
//! A failing case is not saved to a file. One that finds a bug is written again by hand, as a unit
//! test beside the code.

use ferrocup_text::{
    ColumnUnit, LineColumn, LineIndex, Offset, PositionError, PrintedKind, SourceText, TextEdit,
    TextError, TextRange, apply_edits, printed_form,
};
use proptest::prelude::*;
use std::collections::BTreeMap;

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

/// The units a column is counted in.
const UNITS: [ColumnUnit; 2] = [ColumnUnit::Utf8, ColumnUnit::Utf16];

/// The line and the column in each of `UNITS` of every place in `text`, by its offset. They are
/// counted by walking the text from its start, and not by an index. An offset that is not a place
/// is not in the map.
fn walk(text: &str) -> BTreeMap<usize, (u32, [u32; 2])> {
    let mut places = BTreeMap::new();
    let (mut line, mut columns) = (0, [0, 0]);
    let mut previous = None;
    for (index, character) in text.char_indices() {
        // Between the two characters of a pair is no place.
        if (previous, character) != (Some('\r'), '\n') {
            places.insert(index, (line, columns));
        }
        match character {
            // The carriage return has started the new line already.
            '\n' if previous == Some('\r') => {}
            '\r' | '\n' => (line, columns) = (line + 1, [0, 0]),
            _ => {
                let [bytes, code_units] = columns;
                let code_point = u32::from(character);
                let more_bytes = [0x80, 0x800, 0x1_0000]
                    .iter()
                    .filter(|&&from| code_point >= from);
                let size = u32::try_from(1 + more_bytes.count()).unwrap_or(4);
                columns = [
                    bytes + size,
                    code_units + 1 + u32::from(code_point >= 0x1_0000),
                ];
            }
        }
        previous = Some(character);
    }
    places.insert(text.len(), (line, columns));
    places
}

/// A text and edits to it, which may overlap: the same list in two orders. A place inside a
/// character, or past the end, is rare, and an empty replacement is common.
fn text_and_edits() -> impl Strategy<Value = (String, Vec<TextEdit>, Vec<TextEdit>)> {
    text().prop_flat_map(|text| {
        let places: Vec<usize> = walk(&text).into_keys().collect();
        let place = prop_oneof![
            30 => prop::sample::select(places),
            1 => 0..=text.len() + 1,
        ];
        let replacement = prop_oneof![Just(String::new()), piece()];
        let edits = prop::collection::vec((place.clone(), place, any::<bool>(), replacement), 0..6)
            .prop_map(|edits| {
                edits
                    .into_iter()
                    .filter_map(|(one, other, inserts, replacement)| {
                        let start = Offset::from_usize(one.min(other))?;
                        let end = Offset::from_usize(one.max(other))?;
                        let range = TextRange::new(start, if inserts { start } else { end })?;
                        Some(TextEdit::new(range, replacement))
                    })
                    .collect::<Vec<_>>()
            });
        edits.prop_flat_map(move |edits| {
            (
                Just(text.clone()),
                Just(edits.clone()),
                Just(edits).prop_shuffle(),
            )
        })
    })
}

/// Whether two edits may not be in one list, found by looking at every byte and every place that
/// each of them takes.
fn overlap(one: TextRange, other: TextRange) -> bool {
    let (a, b) = (one.to_usize(), other.to_usize());
    match (one.is_empty(), other.is_empty()) {
        (true, true) => a.start == b.start,
        (true, false) => b.start < a.start && a.start < b.end,
        (false, true) => a.start < b.start && b.start < a.end,
        (false, false) => a.clone().any(|byte| b.contains(&byte)),
    }
}

/// The result of edits that do not overlap, applied one at a time from the end of the text to its
/// start.
fn apply_backwards(text: &str, edits: &[TextEdit]) -> String {
    let mut sorted = edits.to_vec();
    sorted.sort_by_key(TextEdit::range);
    let mut result = text.to_owned();
    for edit in sorted.iter().rev() {
        result.replace_range(edit.range().to_usize(), edit.replacement());
    }
    result
}

/// The edits that turn the result of `edits` back into `text`, or `None` when that needs two
/// insertions at one place: two deletions that meet leave such a place.
fn undo(text: &str, edits: &[TextEdit]) -> Option<Vec<TextEdit>> {
    let mut sorted = edits.to_vec();
    sorted.sort_by_key(TextEdit::range);
    let mut undone: Vec<TextEdit> = Vec::new();
    let (mut kept_until, mut start) = (0, 0);
    for edit in &sorted {
        let range = edit.range().to_usize();
        start += range.start - kept_until;
        kept_until = range.end;
        let end = start + edit.replacement().len();
        let new_range = TextRange::new(Offset::from_usize(start)?, Offset::from_usize(end)?)?;
        if undone.iter().any(|other| overlap(other.range(), new_range)) {
            return None;
        }
        undone.push(TextEdit::new(new_range, text.get(range)?));
        start = end;
    }
    Some(undone)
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

    #[test]
    fn every_place_has_a_line_and_column_that_gives_it_back(text in text()) {
        let index = LineIndex::new(&text).unwrap();
        let places = walk(&text);
        for at in 0..=text.len() + 2 {
            let offset = Offset::from_usize(at).unwrap();
            for (number, unit) in UNITS.into_iter().enumerate() {
                let found = index.line_column(&text, offset, unit);
                let expected = places.get(&at).map(|&(line, columns)| LineColumn {
                    line,
                    column: columns[number],
                });
                prop_assert_eq!(found.ok(), expected, "offset {} in {:?}", at, unit);
                if let Ok(found) = found {
                    prop_assert_eq!(index.offset(&text, found, unit), Ok(offset));
                }
            }
        }
    }

    #[test]
    fn a_line_and_column_that_is_not_a_place_is_refused(text in text()) {
        let index = LineIndex::new(&text).unwrap();
        let places = walk(&text);
        for (number, unit) in UNITS.into_iter().enumerate() {
            let offsets: BTreeMap<_, _> =
                places.iter().map(|(&at, &(line, columns))| ((line, columns[number]), at)).collect();
            for line in 0..=index.last_line() + 1 {
                let end = index.line_range(&text, line).map(TextRange::end);
                for column in 0..12 {
                    let at = LineColumn { line, column };
                    let found = index.offset(&text, at, unit);
                    let expected = offsets.get(&(line, column)).copied();
                    prop_assert_eq!(found.ok().map(Offset::to_usize), expected);
                    if let Err(PositionError::PastTheEndOfTheLine { end: given, .. }) = found {
                        prop_assert_eq!(Ok(given), end);
                    }
                }
            }
        }
    }

    #[test]
    fn a_line_range_is_the_line_without_its_ending(text in text()) {
        let index = LineIndex::new(&text).unwrap();
        let lines: Vec<&str> = (0..=index.last_line())
            .map(|line| text.get(index.line_range(&text, line).unwrap().to_usize()).unwrap())
            .collect();
        prop_assert_eq!(lines, split_lines(&text));
    }

    #[test]
    fn source_text_answers_as_its_index_does(text in text(), at in 0_u32..80, column in 0_u32..8) {
        prop_assume!(!text.starts_with('\u{FEFF}'));
        let source = SourceText::from_string(text.clone()).unwrap();
        let index = LineIndex::new(&text).unwrap();
        let place = LineColumn { line: at / 4, column };
        prop_assert_eq!(source.line_range(at / 4), index.line_range(&text, at / 4));
        for unit in UNITS {
            let offset = Offset::new(at);
            prop_assert_eq!(source.line_column(offset, unit), index.line_column(&text, offset, unit));
            prop_assert_eq!(source.offset(place, unit), index.offset(&text, place, unit));
        }
    }

    #[test]
    fn edits_give_one_result_in_any_order((text, edits, shuffled) in text_and_edits()) {
        let applied = apply_edits(&text, &edits);
        let ranges: Vec<_> = edits.iter().map(TextEdit::range).collect();
        let refused = ranges.iter().enumerate().any(|(number, &range)| {
            text.get(range.to_usize()).is_none()
                || ranges.iter().skip(number + 1).any(|&other| overlap(range, other))
        });
        prop_assert_eq!(applied.is_err(), refused);
        if let Ok(applied) = &applied {
            prop_assert_eq!(applied, &apply_backwards(&text, &edits));
        }
        prop_assert_eq!(apply_edits(&text, &shuffled), applied);
    }

    #[test]
    fn edits_and_then_the_edits_that_undo_them_change_nothing((text, edits, _) in text_and_edits()) {
        if let Ok(applied) = apply_edits(&text, &edits)
            && let Some(undone) = undo(&text, &edits)
        {
            prop_assert_eq!(apply_edits(&applied, &undone), Ok(text));
        }
    }

    #[test]
    fn the_printed_form_covers_the_text_and_holds_no_character_to_replace(text in text()) {
        for kind in [PrintedKind::SourceLine, PrintedKind::OtherText] {
            let mut rest = text.as_str();
            for printed in printed_form(&text, kind) {
                let (source, after) = rest.split_at(printed.source_len);
                rest = after;
                prop_assert_eq!(source.chars().count(), 1);
                let hidden = |character: char| {
                    character.is_control()
                        || "\u{61C}\u{200B}\u{200E}\u{200F}\u{2028}\u{2029}\u{FEFF}".contains(character)
                        || ('\u{202A}'..='\u{202E}').contains(&character)
                        || ('\u{2066}'..='\u{2069}').contains(&character)
                };
                prop_assert!(!printed.text.contains(hidden), "{:?}", printed);
                if printed.text != source {
                    prop_assert!(source.contains(hidden));
                    prop_assert_eq!(printed.cells, printed.text.len());
                }
            }
            prop_assert_eq!(rest, "");
        }
    }

    #[test]
    fn a_cell_column_is_the_sum_of_the_cells_before_it(text in text()) {
        prop_assume!(!text.starts_with('\u{FEFF}'));
        let source = SourceText::from_string(text.clone()).unwrap();
        for line in 0..=source.lines().last_line() {
            let range = source.line_range(line).unwrap();
            let (mut at, mut cells) = (range.start().to_usize(), 0);
            let shown = text.get(range.to_usize()).unwrap();
            for printed in printed_form(shown, PrintedKind::SourceLine) {
                prop_assert_eq!(source.cell_column(Offset::from_usize(at).unwrap()), Ok(cells));
                at += printed.source_len;
                cells += u64::try_from(printed.cells).unwrap();
            }
            prop_assert_eq!(at, range.end().to_usize());
            prop_assert_eq!(source.cell_column(range.end()), Ok(cells));
        }
    }
}
