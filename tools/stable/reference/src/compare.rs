//! The comparison of the committed reference files with what the reference formatter gives.

use std::collections::BTreeMap;

use crate::cases::Case;
use crate::run::Outcome;

/// How the committed files of one case are wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Difference {
    /// What is wrong, for a person.
    pub(crate) message: String,
    /// What the reference file has to be: a text, or no file.
    pub(crate) reference: Option<String>,
}

/// Compares a case with what the formatter gives for its input.
pub(crate) fn difference(name: &str, case: &Case, outcome: &Outcome) -> Option<Difference> {
    let (message, reference) = match (outcome, &case.reference) {
        (Outcome::Formatted { text, .. }, Some(reference)) => {
            if text == reference {
                return None;
            }
            let at = first_difference(reference, text);
            (format!("{name}: {at}"), Some(text.clone()))
        }
        (Outcome::Formatted { text, .. }, None) => (
            format!("{name}: there is no reference file, and the formatter takes the input"),
            Some(text.clone()),
        ),
        (Outcome::Refused(error), Some(_)) => (
            format!(
                "{name}: there is a reference file, and the formatter refuses the input: {error}"
            ),
            None,
        ),
        (Outcome::Refused(_), None) => return None,
    };
    Some(Difference { message, reference })
}

/// The first line that differs, in both texts.
fn first_difference(recorded: &str, given: &str) -> String {
    let mut recorded = recorded.split('\n');
    let mut given = given.split('\n');
    let mut line = 1;
    loop {
        let (left, right) = (recorded.next(), given.next());
        if left != right || left.is_none() {
            let show = |side: Option<&str>| {
                side.map_or_else(|| "no such line".to_owned(), |text| format!("{text:?}"))
            };
            return format!(
                "line {line}: the reference file has {}, and the formatter gives {}",
                show(left),
                show(right)
            );
        }
        line += 1;
    }
}

/// What a person has to know of the cases that are not wrong: those that the formatter refuses, and
/// those whose first output it changed when it was run again.
pub(crate) fn notes(outcomes: &BTreeMap<&str, Outcome>) -> Vec<String> {
    outcomes
        .iter()
        .filter_map(|(name, outcome)| match outcome {
            Outcome::Formatted { runs, .. } if *runs > 1 => {
                Some(format!("{name}: settled after {runs} runs"))
            }
            Outcome::Formatted { .. } => None,
            Outcome::Refused(error) => Some(format!("{name}: refused: {error}")),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(reference: Option<&str>) -> Case {
        Case {
            input: String::new(),
            reference: reference.map(str::to_owned),
        }
    }

    fn formatted(text: &str, runs: usize) -> Outcome {
        Outcome::Formatted {
            text: text.to_owned(),
            runs,
        }
    }

    #[test]
    fn a_reference_file_that_is_what_the_formatter_gives_is_right() {
        assert_eq!(
            difference("a", &case(Some("b\n")), &formatted("b\n", 1)),
            None
        );
        let refused = Outcome::Refused("no".to_owned());
        assert_eq!(difference("a", &case(None), &refused), None);
    }

    #[test]
    fn any_other_reference_file_is_a_difference() {
        let refused = Outcome::Refused("no".to_owned());
        for (reference, outcome, message, right) in [
            (
                Some("b\nc\n"),
                formatted("b\nd\n", 1),
                "a: line 2: the reference file has \"c\", and the formatter gives \"d\"",
                Some("b\nd\n"),
            ),
            (
                Some("b"),
                formatted("b\n", 1),
                "a: line 2: the reference file has no such line, and the formatter gives \"\"",
                Some("b\n"),
            ),
            (
                None,
                formatted("b\n", 0),
                "a: there is no reference file, and the formatter takes the input",
                Some("b\n"),
            ),
            (
                Some("b\n"),
                refused,
                "a: there is a reference file, and the formatter refuses the input: no",
                None,
            ),
        ] {
            let difference = difference("a", &case(reference), &outcome).unwrap();
            assert_eq!(difference.message, message);
            assert_eq!(difference.reference.as_deref(), right);
        }
    }

    #[test]
    fn a_refusal_and_a_second_run_are_noted() {
        let outcomes = BTreeMap::from([
            ("a", formatted("", 0)),
            ("b", formatted("", 1)),
            ("c", formatted("", 2)),
            ("d", Outcome::Refused("no".to_owned())),
        ]);
        assert_eq!(
            notes(&outcomes),
            ["c: settled after 2 runs", "d: refused: no"]
        );
    }
}
