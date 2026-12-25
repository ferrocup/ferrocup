//! The closest known name to one that is not known.

/// The candidate with the smallest edit distance to `name`, and the first of those that are equally
/// close.
pub(crate) fn closest<'a>(
    name: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    candidates
        .into_iter()
        .min_by_key(|candidate| edit_distance(name, candidate))
}

/// The fewest characters added, removed or changed that turn `from` into `to`.
///
/// It takes memory for `to` alone, because `from` comes from a file and may be of any length.
fn edit_distance(from: &str, to: &str) -> usize {
    // The distance from what was read of `from` to each start of `to`, the shortest first.
    let mut row: Vec<usize> = (0..=to.chars().count()).collect();
    for (read, character) in from.chars().enumerate() {
        // The distance one step back in both, and the one just worked out.
        let mut both = read;
        let mut left = read + 1;
        for (index, distance) in row.iter_mut().enumerate() {
            if index > 0 {
                let same = to.chars().nth(index - 1) == Some(character);
                left = (both + usize::from(!same)).min(*distance + 1).min(left + 1);
                both = *distance;
            }
            *distance = left;
        }
    }
    row.last().copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_distance_counts_characters() {
        for (from, to, distance) in [
            ("", "", 0),
            ("", "abc", 3),
            ("abc", "", 3),
            ("abc", "abc", 0),
            ("kitten", "sitting", 3),
            ("flaw", "lawn", 2),
            ("ab", "ba", 2),
            ("é", "e", 1),
        ] {
            assert_eq!(edit_distance(from, to), distance, "{from} to {to}");
            assert_eq!(edit_distance(to, from), distance, "{to} to {from}");
        }
    }

    #[test]
    fn the_closest_is_the_first_of_those_equally_close() {
        assert_eq!(closest("incude", ["exclude", "include"]), Some("include"));
        assert_eq!(closest("ac", ["ab", "bc"]), Some("ab"));
        assert_eq!(closest("ac", ["bc", "ab"]), Some("bc"));
        assert_eq!(closest("nothing like them", ["a", "b"]), Some("a"));
        assert_eq!(closest("a", []), None);
    }
}
