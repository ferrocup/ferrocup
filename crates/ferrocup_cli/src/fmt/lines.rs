//! The lines that `--lines` asks for.

use std::ffi::OsStr;

use ferrocup_diagnostics::Diagnostic;
use ferrocup_engine::Part;
use ferrocup_text::{Offset, SourceText, TextRange};

use super::{LINES, STDIN_FILEPATH};
use crate::arguments::mistake;

/// Lines of a file, counted from 0. The first is not after the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Lines {
    first: u64,
    last: u64,
}

/// Lines that a file does not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PastTheEnd {
    /// The first that was asked for, counted from 0.
    first: u64,
    /// The last of the file, counted from 0.
    last: u32,
}

impl Lines {
    /// The lines that a value of `--lines` asks for.
    pub(super) fn of(value: &OsStr) -> Result<Self, Diagnostic> {
        let text = value.to_string_lossy();
        let numbers = text
            .split_once(':')
            .and_then(|(first, last)| Some((line(first)?, line(last)?)));
        let Some((first, last)) = numbers else {
            return Err(mistake(
                format!("option `{LINES}` takes two line numbers, and this is `{text}`"),
                "write the first line and the last, such as `3:10`, counted from 1",
            ));
        };
        if first > last {
            return Err(mistake(
                format!(
                    "option `{LINES}` takes the first line and then the last, and this is `{text}`"
                ),
                "write the smaller number first",
            ));
        }
        Ok(Self { first, last })
    }

    /// Where these lines are in a text, without the ending of the last. The error is for a text that
    /// has none of them.
    pub(super) fn part_of(self, text: &SourceText) -> Result<Part, PastTheEnd> {
        let last = text.lines().last_line();
        let past_the_end = PastTheEnd {
            first: self.first,
            last,
        };
        let line = |line: u64| {
            let line = u32::try_from(line).map_err(|_| past_the_end)?;
            text.line_range(line).map_err(|_| past_the_end)
        };
        let start = line(self.first)?.start();
        let end = line(self.last.min(last.into()))?.end();
        let range = TextRange::new(start, end).ok_or(past_the_end)?;
        Ok(Part::Range(range))
    }
}

impl PastTheEnd {
    /// The part of a file that is formatted then, which is none of it. Its errors are found all the same.
    pub(super) fn part() -> Part {
        Part::Range(TextRange::empty(Offset::new(0)))
    }

    pub(super) fn to_diagnostic(self) -> Diagnostic {
        let [first, last] = [self.first, self.last.into()].map(|line| line.saturating_add(1));
        Diagnostic::warning(format!(
            "line {first} is past the end of this file, so nothing was formatted"
        ))
        .with_note(format!("its last line is {last}"))
    }
}

/// The number of a line, counted from 0, for one that is written counted from 1.
fn line(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse::<u64>().ok()?.checked_sub(1)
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
        ] {
            assert_eq!(Lines::of(value.as_ref()), Ok(Lines { first, last }));
        }
    }

    #[test]
    fn lines_are_a_range_without_the_last_line_ending() {
        let text = SourceText::from_string("ab\r\nc\n\rd\n".to_owned()).unwrap();
        for (first, last, range) in [
            (0, 0, Ok((0, 2))),
            (0, 1, Ok((0, 5))),
            (2, 2, Ok((6, 6))),
            (3, 3, Ok((7, 8))),
            (3, 9, Ok((7, 9))),
            (4, u64::MAX, Ok((9, 9))),
            (5, 5, Err(PastTheEnd { first: 5, last: 4 })),
            (
                1 << 32,
                u64::MAX,
                Err(PastTheEnd {
                    first: 1 << 32,
                    last: 4,
                }),
            ),
        ] {
            let range = range.map(|(start, end)| {
                let [start, end] = [start, end].map(Offset::new);
                Part::Range(TextRange::new(start, end).unwrap())
            });
            assert_eq!(
                Lines { first, last }.part_of(&text),
                range,
                "{first}:{last}"
            );
        }
    }
}
