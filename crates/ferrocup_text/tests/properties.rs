//! Properties that hold for any input.
//!
//! A failing case is not saved to a file. One that finds a bug is written again by hand, as a unit
//! test beside the code.

use ferrocup_text::{Offset, TextRange};
use proptest::prelude::*;

/// The settings of every property here: `proptest`'s own, without the file of failing cases.
fn config() -> ProptestConfig {
    ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    }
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
}
