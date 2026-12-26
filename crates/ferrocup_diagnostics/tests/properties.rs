//! Properties that hold for any input.
//!
//! A failing case is not saved to a file. One that finds a bug is written again by hand, as a unit
//! test beside the code.
#![expect(
    clippy::unwrap_used,
    reason = "a helper that can't build its input fails the test"
)]

use std::cmp::Ordering;

use ferrocup_diagnostics::{Diagnostic, Part, Subject, sort, to_text};
use ferrocup_text::{ColumnUnit, Offset, PrintedKind, SourceText, TextRange, printed_form};
use proptest::prelude::*;

/// The settings of every property here: `proptest`'s own, without the file of failing cases.
fn config() -> ProptestConfig {
    ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// A diagnostic made of few enough values that two of them are often alike in part or in whole.
fn diagnostic() -> impl Strategy<Value = Diagnostic> {
    let word = || prop::sample::select(vec!["a", "b"]);
    (
        any::<bool>(),
        prop::option::of((0_u32..3, 0_u32..3)),
        prop::option::of((any::<bool>(), word())),
        word(),
        prop::collection::vec((any::<bool>(), word()), 0..3),
    )
        .prop_map(|(is_error, range, code, message, notes)| {
            let mut diagnostic = if is_error {
                Diagnostic::error(message)
            } else {
                Diagnostic::warning(message)
            };
            if let Some((start, len)) = range
                && let Some(range) = TextRange::new(Offset::new(start), Offset::new(start + len))
            {
                diagnostic = diagnostic.at(range);
            }
            diagnostic = match code {
                Some((true, rule)) => diagnostic.as_finding(rule),
                Some((false, code)) => diagnostic.with_code(code),
                None => diagnostic,
            };
            notes
                .into_iter()
                .fold(diagnostic, |diagnostic, (is_help, text)| {
                    if is_help {
                        diagnostic.with_help(text)
                    } else {
                        diagnostic.with_note(text)
                    }
                })
        })
}

/// One piece of a text: a line ending, a character chosen for how it is printed, or any character.
fn piece() -> impl Strategy<Value = String> {
    let chosen = vec![
        'a', '^', ' ', '\t', '\u{1B}', '\u{85}', 'é', '\u{301}', '\u{200B}', '\u{202E}',
        '\u{2028}', '\u{FEFF}', '中', '😀',
    ];
    prop_oneof![
        1 => prop::sample::select(vec!["\n", "\r", "\r\n"]).prop_map(str::to_owned),
        6 => prop::sample::select(chosen).prop_map(String::from),
        2 => any::<char>().prop_map(String::from),
    ]
}

/// A text of up to `most` pieces.
fn text(most: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(piece(), 0..=most).prop_map(|pieces| pieces.concat())
}

/// A source text and diagnostics about it. `anywhere` lets a range start or end where there is no
/// place, and past the end of the text.
fn text_and_diagnostics(
    anywhere: bool,
) -> impl Strategy<Value = (SourceText, Vec<Diagnostic>, Vec<Diagnostic>)> {
    // A line of 300 characters is too long to show whole, whatever they are.
    let long = prop::collection::vec(piece(), 0..=300)
        .prop_map(|pieces| pieces.concat().replace(['\n', '\r'], "x"));
    let source = prop_oneof![text(48), long].prop_filter_map("a byte-order mark", |text| {
        SourceText::from_string(text).ok()
    });
    source.prop_flat_map(move |source| {
        let len = source.as_str().len();
        let places: Vec<usize> = (0..=len + 2)
            .filter(|&at| anywhere || place(&source, at).is_some())
            .collect();
        let at = move || prop::sample::select(places.clone());
        let range = prop::option::of((at(), at()));
        let notes = prop::collection::vec((any::<bool>(), text(6)), 0..3);
        let one = (any::<bool>(), range, any::<bool>(), text(8), notes).prop_map(
            |(is_error, range, is_finding, message, notes)| {
                let mut diagnostic = if is_error {
                    Diagnostic::error(message)
                } else {
                    Diagnostic::warning(message)
                };
                if let Some((one, other)) = range {
                    let offset = |at| Offset::from_usize(at).unwrap();
                    let range = TextRange::new(offset(one.min(other)), offset(one.max(other)));
                    diagnostic = diagnostic.at(range.unwrap());
                }
                if is_finding {
                    diagnostic = diagnostic.as_finding("a-rule");
                }
                notes
                    .into_iter()
                    .fold(diagnostic, |diagnostic, (is_help, text)| {
                        if is_help {
                            diagnostic.with_help(text)
                        } else {
                            diagnostic.with_note(text)
                        }
                    })
            },
        );
        let list = prop::collection::vec(one, 0..5);
        (Just(source), list).prop_flat_map(|(source, list)| {
            (Just(source), Just(list.clone()), Just(list).prop_shuffle())
        })
    })
}

/// The place in `text` at an index, if there is one.
fn place(text: &SourceText, at: usize) -> Option<Offset> {
    let offset = Offset::from_usize(at)?;
    text.line_column(offset, ColumnUnit::Utf8).ok()?;
    Some(offset)
}

/// Whether `character` is in the design document's table of replaced characters.
fn is_replaced(character: char) -> bool {
    character.is_control()
        || "\u{61C}\u{200B}\u{200E}\u{200F}\u{2028}\u{2029}\u{FEFF}".contains(character)
        || ('\u{202A}'..='\u{202E}').contains(&character)
        || ('\u{2066}'..='\u{2069}').contains(&character)
}

/// What is printed for the marked part of a range's first line, without the characters that take no
/// cell: a marker can't show whether it covers one of those.
fn marked(text: &SourceText, range: TextRange) -> String {
    let start = text.line_column(range.start(), ColumnUnit::Utf8).unwrap();
    let line = text.line_range(start.line).unwrap();
    let end = range.end().min(line.end());
    let marked = TextRange::new(range.start(), end).unwrap().to_usize();
    printed_form(text.as_str().get(marked).unwrap(), PrintedKind::SourceLine)
        .filter(|character| character.cells > 0)
        .map(|character| character.text.into_owned())
        .collect()
}

/// What is printed above a marker, in the same form. The spaces at the end of the line are not
/// printed, so the line is filled up with them.
fn above(excerpt: &str, marker: &str) -> String {
    let start = marker.find('^').unwrap();
    let mut cells = 0;
    let mut above = String::new();
    let filled = excerpt.chars().chain(std::iter::repeat(' '));
    for character in filled {
        if cells >= marker.len() {
            break;
        }
        let character = character.to_string();
        let printed = printed_form(&character, PrintedKind::SourceLine)
            .next()
            .unwrap();
        if cells >= start && printed.cells > 0 {
            above.push_str(&printed.text);
        }
        cells += printed.cells;
    }
    above
}

/// The display cells that a printed text takes.
fn cells(printed: &str) -> usize {
    printed_form(printed, PrintedKind::SourceLine)
        .map(|character| character.cells)
        .sum()
}

/// The first line of a range as it would be printed whole, up to the last character that is not a
/// space or a tab or to the end of the range, whichever is later.
fn whole_line(text: &SourceText, range: TextRange) -> String {
    let start = text.line_column(range.start(), ColumnUnit::Utf8).unwrap();
    let line = text.line_range(start.line).unwrap().to_usize();
    let content = text.as_str().get(line.clone()).unwrap();
    let marked_end = range.end().to_usize().min(line.end) - line.start;
    let end = content.trim_end_matches([' ', '\t']).len().max(marked_end);
    printed_form(content.get(..end).unwrap(), PrintedKind::SourceLine)
        .map(|character| character.text.into_owned())
        .collect()
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn only_equal_diagnostics_sort_as_equal(one in diagnostic(), other in diagnostic()) {
        let alike = one.severity() == other.severity()
            && one.message() == other.message()
            && one.range() == other.range()
            && one.notes() == other.notes()
            && one.code() == other.code()
            && one.is_finding() == other.is_finding();
        prop_assert_eq!(one.cmp(&other) == Ordering::Equal, alike);
        prop_assert_eq!(one == other, alike);
    }

    #[test]
    fn diagnostics_sort_the_same_from_any_order(
        (mut diagnostics, mut shuffled) in prop::collection::vec(diagnostic(), 0..8)
            .prop_flat_map(|list| (Just(list.clone()), Just(list).prop_shuffle())),
    ) {
        sort(&mut diagnostics);
        sort(&mut shuffled);
        prop_assert_eq!(diagnostics, shuffled);
    }

    #[test]
    fn the_text_is_the_same_whatever_order_the_diagnostics_are_in(
        path in text(6),
        (text, diagnostics, shuffled) in text_and_diagnostics(false),
    ) {
        let subject = Subject::Text { path: &path, text: &text };
        prop_assert_eq!(to_text(subject, &diagnostics, 0), to_text(subject, &shuffled, 0));
    }

    #[test]
    fn what_is_left_out_adds_one_header_and_changes_nothing_before_it(
        path in text(6),
        (text, diagnostics, _) in text_and_diagnostics(false),
        left_out in 1_u32..,
    ) {
        let subject = Subject::Text { path: &path, text: &text };
        let without = to_text(subject, &diagnostics, 0).unwrap();
        let shown = to_text(subject, &diagnostics, left_out).unwrap();
        let header = shown.text.strip_prefix(&without.text).unwrap();
        let header = if without.text.is_empty() { header } else { header.strip_prefix('\n').unwrap() };
        prop_assert_eq!(header.lines().count(), 1);
        let words = format!(": error: {left_out} more ");
        prop_assert!(header.contains(&words));
        prop_assert_eq!(shown.parts.len(), without.parts.len() + 1);
        prop_assert!(shown.parts.starts_with(&without.parts));
    }

    #[test]
    fn a_range_is_shown_exactly_when_it_starts_and_ends_at_a_place(
        (text, diagnostics, _) in text_and_diagnostics(true),
    ) {
        let subject = Subject::Text { path: "A.java", text: &text };
        let ranges: Vec<_> = diagnostics.iter().filter_map(Diagnostic::range).collect();
        let is_place = |at: Offset| place(&text, at.to_usize()).is_some();
        let all_are_places = ranges.iter().all(|range| is_place(range.start()) && is_place(range.end()));
        prop_assert_eq!(to_text(subject, &diagnostics, 0).is_ok(), all_are_places);
        prop_assert_eq!(to_text(Subject::File { path: "A.java" }, &diagnostics, 0).is_ok(), ranges.is_empty());
        prop_assert_eq!(to_text(Subject::Nothing, &diagnostics, 0).is_ok(), ranges.is_empty());
    }

    #[test]
    fn every_line_is_clean_and_every_diagnostic_is_one_block(
        path in text(6),
        (text, diagnostics, _) in text_and_diagnostics(false),
    ) {
        let shown = to_text(Subject::Text { path: &path, text: &text }, &diagnostics, 0).unwrap();
        prop_assert!(!shown.text.contains(|character| character != '\n' && is_replaced(character)));
        prop_assert!(shown.text.is_empty() || shown.text.ends_with('\n'));
        for line in shown.text.lines() {
            prop_assert!(!line.ends_with([' ', '\t']), "{:?}", line);
        }

        // Each part, and the line it is on.
        let line_of = |at: usize| shown.text.get(..at).unwrap().matches('\n').count();
        let mut parts = shown.parts.iter().map(|(range, part)| {
            (line_of(range.start), shown.text.get(range.clone()).unwrap(), *part)
        });
        let mut sorted = diagnostics;
        sort(&mut sorted);
        let mut first_line = 0;
        let blocks: Vec<&str> = shown.text.split_terminator("\n\n").collect();
        prop_assert_eq!(blocks.len(), sorted.len());
        for (block, diagnostic) in blocks.into_iter().zip(&sorted) {
            // The header is one line, the first, and holds the severity.
            let severity = diagnostic.severity();
            let (line, word, part) = parts.next().unwrap();
            prop_assert_eq!((line, part), (first_line, Part::Severity(severity)));
            prop_assert!(["error", "warning"].contains(&word));
            // Then come the empty gutter, the line of source and its marks.
            let lines: Vec<&str> = block.lines().collect();
            if let Some(range) = diagnostic.range() {
                let (line, marks, part) = parts.next().unwrap();
                prop_assert_eq!((line, part), (first_line + 3, Part::Marks(severity)));
                prop_assert_eq!(marks.trim_matches('^'), "");
                let gutter = lines[1].len() + 1;
                let excerpt = lines[2].get(gutter..).unwrap_or_default();
                let marker = lines[3].get(gutter..).unwrap();
                let marked = marked(&text, range);
                let whole = whole_line(&text, range);
                prop_assert!(cells(excerpt) <= 120);
                if marked.is_empty() {
                    prop_assert_eq!(marks, "^");
                } else if cells(&whole) <= 120 {
                    prop_assert_eq!(&above(excerpt, marker), &marked);
                } else {
                    // At most 80 cells of the marked text are kept, from its start.
                    let above = above(excerpt, marker);
                    prop_assert!(marked.starts_with(&above), "{:?} in {:?}", above, marked);
                    prop_assert!(marks.len() <= 80);
                    // The longest replacement takes 8 cells, so a cut leaves no more than 7 unused.
                    prop_assert!(above == marked || (marks.len() >= 73 && excerpt.ends_with('…')));
                }
                if cells(&whole) <= 120 {
                    prop_assert_eq!(excerpt, whole.trim_end_matches(' '));
                } else {
                    // It is one piece of the line with a `…` in place of the rest.
                    let rest = excerpt.strip_prefix('…').unwrap_or(excerpt);
                    let piece = rest.strip_suffix('…').unwrap_or(rest);
                    prop_assert!(piece.len() < excerpt.len() && whole.contains(piece));
                    let marked_is_cut = cells(&marked) > 80;
                    // The spaces at the end of the marked text are not in the excerpt.
                    let shown = cells(excerpt).max(marker.len());
                    prop_assert!(marked_is_cut || shown >= 106, "{} cells", shown);
                }
            }
            first_line += lines.len() + 1;
        }
        prop_assert_eq!(parts.next(), None);
    }
}
