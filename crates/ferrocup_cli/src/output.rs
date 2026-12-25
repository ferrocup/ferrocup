//! The one layer that all output goes through.

use std::io::{self, ErrorKind, Write};

use ferrocup_diagnostics::{Diagnostic, Shown};

/// The most bytes of standard output that are held back.
const HELD_BACK: usize = 8 * 1024;

/// Standard output and standard error, as `main` opened them or as a test made them.
///
/// Standard output holds only the result that was asked for. Everything else goes to standard error,
/// as a diagnostic. Nothing else writes to either.
pub struct Output<'a> {
    stdout: &'a mut dyn Write,
    /// What is written to standard output and not handed on yet. A `BufWriter` would keep its bytes
    /// after a write that failed, and write them once more when it is dropped, after the failure
    /// was reported.
    held_back: Vec<u8>,
    stderr: &'a mut dyn Write,
}

impl<'a> Output<'a> {
    /// Output that is written to these two streams. What is written to standard output is held back
    /// until there is enough of it, or until [`run`](crate::run) ends.
    pub fn new(stdout: &'a mut dyn Write, stderr: &'a mut dyn Write) -> Self {
        Self {
            stdout,
            held_back: Vec::new(),
            stderr,
        }
    }

    /// Writes a result, or a part of one, to standard output.
    pub(crate) fn result(&mut self, bytes: &[u8]) -> io::Result<()> {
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
        if self.stderr.write_all(shown.text.as_bytes()).is_ok() {
            let _ = self.stderr.flush();
        }
    }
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
}
