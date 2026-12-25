//! The one layer that all output goes through.

use std::ffi::OsStr;
use std::io::{self, ErrorKind, Write};

use ferrocup_diagnostics::{Diagnostic, Part, Severity, Shown};

/// The most bytes of standard output that are held back.
const HELD_BACK: usize = 8 * 1024;

/// Standard output and standard error, as `main` opened them or as a test made them.
///
/// Standard output holds only the result that was asked for. Everything else goes to standard error,
/// as a diagnostic. Nothing else writes to either, but for the one report that
/// [`guard`](crate::guard) can't leave until the run has ended.
pub struct Output<'a> {
    stdout: &'a mut dyn Write,
    /// What is written to standard output and not handed on yet. A `BufWriter` would keep its bytes
    /// after a write that failed, and write them once more when it is dropped, after the failure
    /// was reported.
    held_back: Vec<u8>,
    stderr: &'a mut dyn Write,
    /// Whether the colored parts of a diagnostic are colored.
    color: bool,
}

impl<'a> Output<'a> {
    /// Output that is written to these two streams. What is written to standard output is held back
    /// until there is enough of it, or until [`run`](crate::run) ends.
    pub fn new(stdout: &'a mut dyn Write, stderr: &'a mut dyn Write) -> Self {
        Self {
            stdout,
            held_back: Vec::new(),
            stderr,
            color: false,
        }
    }

    /// The same output, with color in what goes to standard error if that is a terminal that shows
    /// color, unless `no_color` turns it off. That is the environment variable `NO_COLOR`, or
    /// `None` when it is not set. Any value turns color off, `0` and `false` too, but an empty one
    /// is ignored.
    #[must_use]
    pub fn with_color(mut self, on_a_terminal: bool, no_color: Option<&OsStr>) -> Self {
        self.color = on_a_terminal && no_color.is_none_or(OsStr::is_empty);
        self
    }

    /// Writes a result, or a part of one, to standard output.
    ///
    /// # Errors
    ///
    /// Gives the error of a write that failed. What was held back is then let go.
    pub fn result(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.held_back.extend_from_slice(bytes);
        if self.held_back.len() > HELD_BACK {
            self.hand_on()?;
        }
        Ok(())
    }

    /// Hands on what was held back of standard output. Until then, a write that would fail may not
    /// have been tried.
    pub(crate) fn flush(&mut self) -> io::Result<()> {
        self.hand_on()?;
        self.stdout.flush()
    }

    /// Writes what was held back. It is let go even when that fails, so it is never tried twice.
    fn hand_on(&mut self) -> io::Result<()> {
        let result = self.stdout.write_all(&self.held_back);
        self.held_back.clear();
        result
    }

    /// Writes the diagnostics of one subject to standard error, in one piece. A failure is ignored,
    /// because there is nowhere left to report it.
    pub(crate) fn diagnostics(&mut self, shown: &Shown) {
        let colored;
        let text = if self.color {
            colored = add_color(shown);
            &colored
        } else {
            &shown.text
        };
        if self.stderr.write_all(text.as_bytes()).is_ok() {
            let _ = self.stderr.flush();
        }
    }
}

/// The text, with the escape sequences for color around each colored part.
fn add_color(shown: &Shown) -> String {
    let mut colored = String::new();
    let mut written = 0;
    for (range, part) in &shown.parts {
        let (Part::Severity(severity) | Part::Marks(severity)) = part;
        let start = match severity {
            // Bold red.
            Severity::Error => "\x1B[1;31m",
            // Bold yellow.
            Severity::Warning => "\x1B[1;33m",
        };
        // The parts are in order and inside the text, so each piece is there.
        let piece = |range| shown.text.get(range).unwrap_or_default();
        colored += piece(written..range.start);
        colored += start;
        colored += piece(range.clone());
        colored += "\x1B[0m";
        written = range.end;
    }
    colored += shown.text.get(written..).unwrap_or_default();
    colored
}

/// The diagnostic for standard output that could not be written.
///
/// The words are Ferrocup's own, because the operating system's differ between platforms. Only the
/// kind of the error chooses them.
pub(crate) fn not_written(error: &io::Error) -> Diagnostic {
    let diagnostic = Diagnostic::error("Ferrocup could not write its output to standard output");
    if error.kind() == ErrorKind::BrokenPipe {
        diagnostic.with_note("the program reading it stopped before the end")
    } else {
        diagnostic
    }
}

#[cfg(test)]
mod tests {
    use expect_test::expect;
    use ferrocup_diagnostics::{Subject, to_text};
    use ferrocup_text::{Offset, SourceText, TextRange};

    use super::*;

    #[test]
    fn a_result_is_held_back_until_there_is_enough_of_it_or_it_is_asked_for() {
        /// Each write, as it came.
        #[derive(Default)]
        struct Writes(Vec<Vec<u8>>);
        impl Write for Writes {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.push(bytes.to_vec());
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let (mut stdout, mut stderr) = (Writes::default(), Vec::new());
        let mut output = Output::new(&mut stdout, &mut stderr);
        let full = [b'x'; HELD_BACK];
        output.result(&full).unwrap();
        output.result(b"y").unwrap();
        output.result(b"z").unwrap();
        output.flush().unwrap();
        assert_eq!(stdout.0, [[&full[..], b"y"].concat(), b"z".to_vec()]);
    }

    #[test]
    #[expect(
        clippy::needless_raw_string_hashes,
        reason = "expect-test writes every snapshot with hashes"
    )]
    fn color_goes_around_the_severity_and_the_marks_and_nowhere_else() {
        let text = SourceText::from_string("int x = 1".to_owned()).unwrap();
        let at = |start, end| TextRange::new(Offset::new(start), Offset::new(end)).unwrap();
        let shown = to_text(
            Subject::Text {
                path: "A.java",
                text: &text,
            },
            &[
                Diagnostic::error("expected `;`")
                    .at(at(9, 9))
                    .with_help("add it"),
                Diagnostic::warning("an error").at(at(4, 5)),
            ],
        )
        .unwrap();
        expect![[r#"
            A.java:1:5: ESC[1;33mwarningESC[0m: an error
              |
            1 | int x = 1
              |     ESC[1;33m^ESC[0m

            A.java:1:10: ESC[1;31merrorESC[0m: expected `;`
              |
            1 | int x = 1
              |          ESC[1;31m^ESC[0m
              = help: add it
        "#]]
        .assert_eq(&add_color(&shown).replace('\x1B', "ESC"));
        let plain = ["\x1B[1;31m", "\x1B[1;33m", "\x1B[0m"]
            .iter()
            .fold(add_color(&shown), |text, sequence| {
                text.replace(sequence, "")
            });
        assert_eq!(plain, shown.text);
    }
}
