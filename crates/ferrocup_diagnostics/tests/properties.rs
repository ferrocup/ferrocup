//! Properties that hold for any input.
//!
//! A failing case is not saved to a file. One that finds a bug is written again by hand, as a unit
//! test beside the code.

use std::cmp::Ordering;

use ferrocup_diagnostics::{Diagnostic, sort};
use ferrocup_text::{Offset, TextRange};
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
}
