//! The lines that `--lines` asks for.

use std::ffi::OsStr;
use std::sync::Arc;

use ferrocup_diagnostics::Diagnostic;
use ferrocup_engine::Part;
use ferrocup_text::{Offset, SourceText, TextRange};

use super::{LINES, STDIN_FILEPATH};
use crate::arguments::mistake;

/// Lines of a file, counted from 0. The first is not after the last.
///
/// A number that is too large for this is the largest one, which is past the end of every file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Lines {
    first: u64,
    last: u64,
    /// The first as a message has it: counted from 1, with all of its digits.
    first_digits: Arc<str>,
}

/// Lines that a file does not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PastTheEnd {
    /// The first that was asked for, counted from 1.
    first: Arc<str>,
    /// The last of the file, counted from 0.
    last: u32,
}

impl Lines {
    /// The lines that a value of `--lines` asks for.
    pub(super) fn of(value: &OsStr) -> Result<Self, Diagnostic> {
        let text = value.to_string_lossy();
        let numbers = text
            .split_once(':')
            .and_then(|(first, last)| Some((digits(first)?, digits(last)?)));
        let Some((first, last)) = numbers else {
            return Err(mistake(
                format!("option `{LINES}` takes two line numbers, and this is `{text}`"),
                "write the first line and the last, such as `3:10`, counted from 1",
            ));
        };
        // Of two numbers without a zero at the start, the longer one is the larger one.
        if (first.len(), first) > (last.len(), last) {
            return Err(mistake(
                format!(
                    "option `{LINES}` takes the first line and then the last, and this is `{text}`"
                ),
                "write the smaller number first",
            ));
        }
        Ok(Self {
            first: index(first),
            last: index(last),
            first_digits: first.into(),
        })
    }

    /// Where these lines are in a text, without the ending of the last. The error is for a text that
    /// has none of them.
    pub(super) fn part_of(&self, text: &SourceText) -> Result<Part, PastTheEnd> {
        let last = text.lines().last_line();
        let past_the_end = || PastTheEnd {
            first: Arc::clone(&self.first_digits),
            last,
        };
        let line = |line: u64| {
            let line = u32::try_from(line).map_err(|_| past_the_end())?;
            text.line_range(line).map_err(|_| past_the_end())
        };
        let start = line(self.first)?.start();
        let end = line(self.last.min(last.into()))?.end();
        let range = TextRange::new(start, end).ok_or_else(past_the_end)?;
        Ok(Part::Range(range))
    }
}

impl PastTheEnd {
    /// The part of a file that is formatted then, which is none of it. Its errors are found all the same.
    pub(super) fn part() -> Part {
        Part::Range(TextRange::empty(Offset::new(0)))
    }

    pub(super) fn to_diagnostic(&self) -> Diagnostic {
        let last = u64::from(self.last) + 1;
        Diagnostic::warning(format!(
            "line {} is past the end of this file, so nothing was formatted",
            self.first
        ))
        .with_note(format!("its last line is {last}"))
    }
}

/// The digits of a number above zero, without the zeros that it starts with.
fn digits(text: &str) -> Option<&str> {
    let digits = text.trim_start_matches('0');
    let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then_some(digits)
}

/// The number of a line, counted from 0, for the digits of one that is counted from 1.
fn index(digits: &str) -> u64 {
    // Digits alone can only be too large.
    digits.parse::<u64>().unwrap_or(u64::MAX).saturating_sub(1)
}

/// The mistake of lines that are asked for of no file, or of more than one.
pub(super) fn not_one_file() -> Diagnostic {
    mistake(
        format!("option `{LINES}` needs exactly one file"),
        format!("name one file and no folder, or use `{STDIN_FILEPATH} <PATH>`"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_numbers_from_1_are_lines() {
        for (value, first, last) in [
            ("1:1", 0, 0),
            ("3:10", 2, 9),
            ("03:010", 2, 9),
            ("2:99999999999", 1, 99_999_999_998),
            ("2:18446744073709551615", 1, u64::MAX - 1),
            ("2:18446744073709551616", 1, u64::MAX - 1),
            (
                "99999999999999999998:0099999999999999999999",
                u64::MAX - 1,
                u64::MAX - 1,
            ),
        ] {
            let lines = Lines::of(value.as_ref()).unwrap();
            assert_eq!((lines.first, lines.last), (first, last), "{value}");
        }
        for value in [
            "99999999999999999999:99999999999999999998",
            "100000000000000000000:9",
        ] {
            assert!(Lines::of(value.as_ref()).is_err(), "{value}");
        }
    }

    #[test]
    fn lines_are_a_range_without_the_last_line_ending() {
        let text = SourceText::from_string("ab\r\nc\n\rd\n".to_owned()).unwrap();
        for (value, range) in [
            ("1:1", Ok((0, 2))),
            ("1:2", Ok((0, 5))),
            ("3:3", Ok((6, 6))),
            ("4:4", Ok((7, 8))),
            ("4:10", Ok((7, 9))),
            ("5:99999999999999999999", Ok((9, 9))),
            ("06:6", Err("6")),
            ("4294967297:4294967297", Err("4294967297")),
            (
                "99999999999999999999:99999999999999999999",
                Err("99999999999999999999"),
            ),
        ] {
            let range = range.map(|(start, end)| {
                let [start, end] = [start, end].map(Offset::new);
                Part::Range(TextRange::new(start, end).unwrap())
            });
            let range = range.map_err(|first| PastTheEnd {
                first: first.into(),
                last: 4,
            });
            let lines = Lines::of(value.as_ref()).unwrap();
            assert_eq!(lines.part_of(&text), range, "{value}");
        }
    }
}
