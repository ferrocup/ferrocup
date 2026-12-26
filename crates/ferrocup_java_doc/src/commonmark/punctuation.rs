//! What is punctuation to Markdown.

use std::cmp::Ordering;

use crate::generated::punctuation::RANGES;

/// Whether a character is of one of Unicode's categories of punctuation or symbols (section 2.1).
pub(super) fn is_punctuation(value: char) -> bool {
    if value.is_ascii() {
        return value.is_ascii_punctuation();
    }
    let value = u32::from(value);
    let place = |&(first, last): &(u32, u32)| {
        if last < value {
            Ordering::Less
        } else if first > value {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    };
    RANGES.binary_search_by(place).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_are_punctuation_and_letters_are_not() {
        for value in [
            '!',
            '$',
            '|',
            '\u{A7}',
            '\u{20AC}',
            '\u{2019}',
            '\u{FFFC}',
            '\u{1F600}',
        ] {
            assert!(is_punctuation(value), "{value:?}");
        }
        for value in [
            'a',
            '1',
            ' ',
            '\u{A0}',
            '\u{E9}',
            '\u{4E00}',
            '\u{301}',
            '\u{10FFFF}',
        ] {
            assert!(!is_punctuation(value), "{value:?}");
        }
    }
}
