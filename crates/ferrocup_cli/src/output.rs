//! The one layer that all output goes through.

use std::ffi::OsStr;
use std::io::{self, ErrorKind, Write};
use std::mem;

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
    /// Whether bytes of a result were written after the last flush and after the last write that
    /// failed. The error of a flush or a write went to whoever asked for it, so after either
    /// nothing is left for the frame to flush.
    not_flushed: bool,
    errors: Errors<'a>,
}

/// The part of the layer that writes to standard error.
pub(crate) struct Errors<'a> {
    stderr: &'a mut dyn Write,
    /// Whether the colored parts of a diagnostic are colored.
    color: bool,
    /// Whether something was written to standard error already. An empty line comes before the next
    /// text then.
    has_error_text: bool,
}

impl<'a> Output<'a> {
    /// Output that is written to these two streams. What is written to standard output is held back
    /// until there is enough of it, or until the run ends: [`run`](crate::run) flushes what it
    /// writes, and [`guard`](crate::guard) what any other run left.
    pub fn new(stdout: &'a mut dyn Write, stderr: &'a mut dyn Write) -> Self {
        Self {
            stdout,
            held_back: Vec::new(),
            not_flushed: false,
            errors: Errors {
                stderr,
                color: false,
                has_error_text: false,
            },
        }
    }

    /// The same output, with color in what goes to standard error if that is a terminal, unless
    /// `no_color` turns it off. That is the environment variable `NO_COLOR`, or
    /// `None` when it is not set. Any value turns color off, `0` and `false` too, but an empty one
    /// is ignored.
    #[must_use]
    pub fn with_color(mut self, on_a_terminal: bool, no_color: Option<&OsStr>) -> Self {
        self.errors.color = on_a_terminal && no_color.is_none_or(OsStr::is_empty);
        self
    }

    /// Writes a result, or a part of one, to standard output.
    ///
    /// # Errors
    ///
    /// Gives the error of a write that failed. What was held back is then let go.
    pub fn result(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.held_back.extend_from_slice(bytes);
        self.not_flushed |= !bytes.is_empty();
        if self.held_back.len() > HELD_BACK {
            self.hand_on()?;
        }
        Ok(())
    }

    /// Hands on what was held back of standard output. Until then, a write that would fail may not
    /// have been tried.
    pub(crate) fn flush(&mut self) -> io::Result<()> {
        self.not_flushed = false;
        self.hand_on()?;
        self.stdout.flush()
    }

    /// Whether bytes of a result were written after the last flush and after the last write that
    /// failed. The frame flushes when a run ends so.
    pub(crate) fn is_not_flushed(&self) -> bool {
        self.not_flushed
    }

    /// Writes what was held back. It is let go even when that fails, so it is never tried twice.
    fn hand_on(&mut self) -> io::Result<()> {
        // Taken before the write, so that it is let go even when the stream panics.
        let mut held_back = mem::take(&mut self.held_back);
        let result = self.stdout.write_all(&held_back);
        // Given back empty, so that what it can hold is kept.
        held_back.clear();
        self.held_back = held_back;
        if result.is_err() {
            self.not_flushed = false;
        }
        result
    }

    /// Lends standard output, for a command that writes to it itself and flushes what it wrote, with the
    /// part of the layer that writes to standard error. What was held back is handed on first.
    pub(crate) fn lend(&mut self) -> io::Result<(&mut (dyn Write + 'a), &mut Errors<'a>)> {
        self.hand_on()?;
        Ok((&mut *self.stdout, &mut self.errors))
    }

    /// Writes the diagnostics of one subject, as [`Errors::diagnostics`] does.
    pub(crate) fn diagnostics(&mut self, shown: &Shown) {
        self.errors.diagnostics(shown);
    }

    /// Writes the last line of a run to standard error, which says for a person what was done. An
    /// empty line separates it from the diagnostics before it, and from the report of a failure of
    /// Ferrocup's own after it.
    pub(crate) fn summary(&mut self, line: &str) {
        self.errors.text(format!("{line}\n"));
    }
}

impl Errors<'_> {
    /// Writes the diagnostics of one subject to standard error, in one piece. An empty line separates
    /// them from those of the subject before. A failure is ignored,
    /// because there is nowhere left to report it.
    pub(crate) fn diagnostics(&mut self, shown: &Shown) {
        let text = if self.color {
            add_color(shown)
        } else {
            shown.text.clone()
        };
        self.text(text);
    }

    fn text(&mut self, mut text: String) {
        if self.has_error_text {
            text.insert(0, '\n');
        }
        self.has_error_text = true;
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
    use std::panic::{self, AssertUnwindSafe};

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
    fn what_a_stream_that_panicked_was_given_is_not_written_again() {
        /// Panics at the first write, and keeps each write after it.
        #[derive(Default)]
        struct PanicsOnce {
            panicked: bool,
            writes: Vec<Vec<u8>>,
        }
        impl Write for PanicsOnce {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                assert!(mem::replace(&mut self.panicked, true), "the first write");
                self.writes.push(bytes.to_vec());
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let (mut stdout, mut stderr) = (PanicsOnce::default(), Vec::new());
        let mut output = Output::new(&mut stdout, &mut stderr);
        output.result(b"a result\n").unwrap();
        panic::catch_unwind(AssertUnwindSafe(|| output.flush())).unwrap_err();
        // The frame flushes after a panic, before it writes its report.
        output.flush().unwrap();
        assert_eq!(stdout.writes, Vec::<Vec<u8>>::new());
    }

    #[test]
    fn a_result_waits_for_a_flush_until_one_is_tried_or_a_write_of_it_fails() {
        /// Fails each write once it is told to, and each flush.
        struct Fails(bool);
        impl Write for Fails {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                if self.0 {
                    Err(io::ErrorKind::BrokenPipe.into())
                } else {
                    Ok(bytes.len())
                }
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }

        let (mut stdout, mut stderr) = (Fails(false), Vec::new());
        let mut output = Output::new(&mut stdout, &mut stderr);
        assert!(!output.is_not_flushed());
        // Nothing was written, so there is nothing to flush.
        output.result(b"").unwrap();
        assert!(!output.is_not_flushed());
        output.result(b"x").unwrap();
        assert!(output.is_not_flushed());
        // The flush fails, and whoever asked for it has the error.
        output.flush().unwrap_err();
        assert!(!output.is_not_flushed());

        let (mut stdout, mut stderr) = (Fails(true), Vec::new());
        let mut output = Output::new(&mut stdout, &mut stderr);
        // More than is held back, so the write is tried, and whoever wrote has the error.
        output.result(&[b'x'; HELD_BACK + 1]).unwrap_err();
        assert!(!output.is_not_flushed());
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
            0,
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
