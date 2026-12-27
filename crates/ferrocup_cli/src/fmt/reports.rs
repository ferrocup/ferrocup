//! What a run says about its files. One thread adds what became of each, so what is said of one file
//! stays together.

use std::collections::HashSet;
use std::fmt::Write;
use std::ops::ControlFlow;

use ferrocup_config::ReadFailure;
use ferrocup_diagnostics::{Diagnostic, Subject, to_text};
use ferrocup_text::{PrintedKind, printed_form};
use ferrocup_workspace::{FilePath, Outcome, WalkErrorKind, Workspace, WriteError, WriteFailure};

use super::Mode;
use super::file::{Done, End};
use super::lines::PastTheEnd;
use crate::exit::FmtExit;
use crate::output::not_written as not_written_output;
use crate::{Exit, Failures, Output, report, report_first};

/// The reports of a run, which are written as they are added, and what is counted for its end.
pub(super) struct Reports<'r, 'o> {
    workspace: &'r Workspace,
    mode: Mode,
    output: &'r mut Output<'o>,
    failures: &'r Failures,
    /// The reports about a file that many others depend on, such as a `ferrocup.toml`. Each is written
    /// once.
    shared: HashSet<String>,
    totals: Totals,
    /// The highest exit code that was asked for.
    exit: Option<FmtExit>,
}

/// How many files came to each end.
#[derive(Default, PartialEq, Eq)]
struct Totals {
    /// Those written, or that a check found would change.
    changed: usize,
    /// Those of them that differ only in their line endings.
    only_line_endings: usize,
    formatted: usize,
    reported: usize,
    failed: usize,
}

impl<'r, 'o> Reports<'r, 'o> {
    pub(super) fn new(
        workspace: &'r Workspace,
        mode: Mode,
        output: &'r mut Output<'o>,
        failures: &'r Failures,
    ) -> Self {
        Self {
            workspace,
            mode,
            output,
            failures,
            shared: HashSet::new(),
            totals: Totals::default(),
            exit: None,
        }
    }

    /// Reports what became of one path. The run goes on unless the list of a check can't be written.
    pub(super) fn add(&mut self, outcome: Outcome<Done>) -> ControlFlow<()> {
        match outcome {
            Outcome::Done(done) => self.add_done(done),
            Outcome::Panicked => {
                // The frame reports the panic when the run has ended.
                self.totals.failed += 1;
                ControlFlow::Continue(())
            }
        }
    }

    fn add_done(&mut self, Done { path, end }: Done) -> ControlFlow<()> {
        if let End::PastTheEnd(lines) = end {
            self.past_the_end(&path, &lines);
            self.totals.formatted += 1;
            return ControlFlow::Continue(());
        }
        let path = self.workspace.shown(&path);
        match end {
            End::Skipped | End::PastTheEnd(_) => {}
            End::Formatted => self.totals.formatted += 1,
            End::Changed { only_line_endings } => {
                self.totals.changed += 1;
                self.totals.only_line_endings += usize::from(only_line_endings);
                if self.mode == Mode::Check {
                    return self.list(&path);
                }
            }
            End::Failed(what) => {
                self.totals.failed += 1;
                self.failures.hand_over(format!("`{path}`: {what}"));
            }
            End::NotFound(WalkErrorKind::Facts(error)) => {
                // Everything below a folder gets the same error, and not only its Java files.
                if self.report_shared(error.subject(), &[error.to_diagnostic()]) {
                    self.count_reported();
                }
            }
            End::NotFound(WalkErrorKind::Named(failure)) => {
                let diagnostic = Diagnostic::error(match failure {
                    ReadFailure::NotFound => "nothing is at this path".to_owned(),
                    _ => format!(
                        "cannot use this path: {}",
                        failure.words("file or a folder")
                    ),
                });
                self.report_file(&path, diagnostic);
            }
            End::NotFound(WalkErrorKind::Folder(failure)) => {
                let why = failure.words("folder");
                let diagnostic = Diagnostic::error(format!("cannot list this folder: {why}"));
                self.report_file(&path, diagnostic);
            }
            End::NotRead(failure) => {
                let why = failure.words("file");
                let diagnostic = Diagnostic::error(format!("cannot read this file: {why}"));
                self.report_file(&path, diagnostic);
            }
            End::NotWritten(error) => {
                if let Some(diagnostic) = not_written(error) {
                    self.report_file(&path, diagnostic);
                }
            }
            End::Reported(reported, text) => {
                self.count_reported();
                let subject = reported.subject(&path, text.as_deref());
                if reported.configuration().is_some() {
                    self.report_shared(subject, reported.diagnostics());
                    return ControlFlow::Continue(());
                }
                report_first(
                    subject,
                    reported.diagnostics(),
                    reported.left_out(),
                    self.output,
                    self.failures,
                );
            }
        }
        ControlFlow::Continue(())
    }

    /// Writes a path to the list of a check.
    fn list(&mut self, path: &str) -> ControlFlow<()> {
        if self.exit == Some(FmtExit::OutputNotWritten) {
            // The files that were begun before the run ended still arrive.
            return ControlFlow::Break(());
        }
        self.ask_for(FmtExit::WouldChange);
        let mut line: String = printed_form(path, PrintedKind::OtherText)
            .map(|character| character.text)
            .collect();
        line.push('\n');
        self.write(line.as_bytes())
    }

    /// Warns of a file that has none of the lines that were asked for.
    pub(super) fn past_the_end(&mut self, path: &FilePath, lines: &PastTheEnd) {
        let path = self.workspace.shown(path);
        let subject = Subject::File { path: &path };
        report(
            subject,
            &[lines.to_diagnostic()],
            self.output,
            self.failures,
        );
    }

    /// Writes the formatted text of standard input to standard output.
    pub(super) fn text(&mut self, text: &[u8]) -> ControlFlow<()> {
        self.totals.formatted += 1;
        self.write(text)
    }

    /// Writes the text of standard input back, whose path is left out.
    pub(super) fn left_out(&mut self, text: &[u8]) -> ControlFlow<()> {
        self.write(text)
    }

    /// Writes to standard output, and hands it on at once, so that nobody waits for the slowest file
    /// to see it. The run ends when that fails, because this is what was asked for, and nothing would
    /// come of the rest.
    fn write(&mut self, bytes: &[u8]) -> ControlFlow<()> {
        let written = self.output.result(bytes);
        let Err(error) = written.and_then(|()| self.output.flush()) else {
            return ControlFlow::Continue(());
        };
        self.ask_for(FmtExit::OutputNotWritten);
        let diagnostic = not_written_output(&error);
        report(Subject::Nothing, &[diagnostic], self.output, self.failures);
        ControlFlow::Break(())
    }

    fn ask_for(&mut self, exit: FmtExit) {
        self.exit = self.exit.max(Some(exit));
    }

    fn report_file(&mut self, path: &str, diagnostic: Diagnostic) {
        self.count_reported();
        let subject = Subject::File { path };
        report(subject, &[diagnostic], self.output, self.failures);
    }

    fn count_reported(&mut self) {
        self.totals.reported += 1;
        self.ask_for(FmtExit::Reported);
    }

    /// Writes a report, unless the same one was written before. Says whether it was written.
    fn report_shared(&mut self, subject: Subject<'_>, diagnostics: &[Diagnostic]) -> bool {
        match to_text(subject, diagnostics, 0) {
            Ok(shown) => {
                let is_new = !self.shared.contains(&shown.text);
                if is_new {
                    self.output.diagnostics(&shown);
                    self.shared.insert(shown.text);
                }
                is_new
            }
            Err(error) => {
                self.failures.hand_over(error.to_string());
                false
            }
        }
    }

    /// Writes what is said once for a run, with its last line, and gives its exit code.
    pub(super) fn finish(mut self) -> Exit {
        if self.say_what_is_left() {
            self.output.summary(&self.totals.words(self.mode));
        }
        self.exit()
    }

    /// The same for a run that an interrupt ended. Its last line counts what was done until then.
    pub(super) fn finish_interrupted(mut self) -> Exit {
        self.warn();
        self.ask_for(FmtExit::Interrupted);
        let diagnostic = Diagnostic::error("the run was interrupted")
            .with_note("the interrupt cut no write short");
        report(Subject::Nothing, &[diagnostic], self.output, self.failures);
        self.output.summary(&self.totals.words(self.mode));
        self.exit()
    }

    /// The same for a run on standard input, which has no last line. Nothing is said of a path that is
    /// left out: an editor that formats on save would show it for each save of such a file.
    pub(super) fn finish_text(mut self) -> Exit {
        self.warn();
        self.exit()
    }

    /// Writes the warnings of the workspace.
    fn warn(&mut self) {
        for warning in self.workspace.take_warnings() {
            let diagnostic = warning.to_diagnostic();
            report(warning.subject(), &[diagnostic], self.output, self.failures);
        }
    }

    /// Writes the warnings of the run. Says whether there is something to count for its last line.
    fn say_what_is_left(&mut self) -> bool {
        self.warn();
        // The run then ended early, so the counts are not those of the project.
        if self.exit == Some(FmtExit::OutputNotWritten) {
            return false;
        }
        let is_nothing = self.totals == Totals::default();
        if is_nothing {
            let diagnostic = Diagnostic::warning("there was nothing to format")
                .with_help("run `ferr config <PATH>` to see what leaves a path out");
            report(Subject::Nothing, &[diagnostic], self.output, self.failures);
        }
        !is_nothing
    }

    fn exit(&self) -> Exit {
        self.exit.map_or(Exit::SUCCESS, Exit::from)
    }
}

impl Totals {
    /// The last line of a run.
    fn words(&self, mode: Mode) -> String {
        let files = if self.changed == 1 { "file" } else { "files" };
        let what = match mode {
            Mode::Write => "written",
            Mode::Check => "would change",
        };
        let mut words = format!("{} {files} {what}", self.changed);
        // Writing to a `String` never fails.
        if self.only_line_endings > 0 {
            let _ = write!(words, " ({} only for line endings)", self.only_line_endings);
        }
        let _ = write!(
            words,
            ", {} already formatted, {} reported",
            self.formatted, self.reported
        );
        if self.failed > 0 {
            let _ = write!(
                words,
                ", {} not formatted because Ferrocup failed",
                self.failed
            );
        }
        words
    }
}

/// The words for a file that could not be written. Each says what the file holds now. There are none
/// for a write that an interrupt kept from starting, because the interrupt is reported for the run.
fn not_written(error: WriteError) -> Option<Diagnostic> {
    let diagnostic = match error {
        WriteError::ChangedSinceRead => Diagnostic::error(
            "this file was changed while Ferrocup formatted it, so it was not written",
        )
        .with_help("run `ferr fmt` again"),
        WriteError::Stopped => return None,
        WriteError::Failed(failure) => {
            let diagnostic = Diagnostic::error(format!("cannot write this file: {}", why(failure)));
            match failure {
                WriteFailure::NotFound | WriteFailure::WrongKind => diagnostic,
                _ => diagnostic.with_note("the file is as it was"),
            }
        }
        WriteError::Damaged(failure) => Diagnostic::error(format!(
            "this file may be damaged: it could be written only in part, and its old text could not be put back: {}",
            why(failure)
        ))
        .with_note("it may hold a part of the new text and a part of the old one")
        .with_help("restore the file from version control"),
    };
    Some(diagnostic)
}

/// Why a file could not be written.
fn why(failure: WriteFailure) -> &'static str {
    match failure {
        WriteFailure::NotFound => "it is no longer there",
        WriteFailure::PermissionDenied => "permission is denied",
        WriteFailure::WrongKind => "it is not a file",
        WriteFailure::InUse => "another program holds it",
        WriteFailure::NoSpace => "the disk has no room for it",
        WriteFailure::Other => "the system reports an error",
    }
}

#[cfg(test)]
#[expect(
    clippy::needless_raw_string_hashes,
    reason = "expect-test writes every snapshot with hashes"
)]
mod tests {
    use expect_test::{Expect, expect};
    use ferrocup_config::{FactsError, FactsErrorKind};

    use super::*;

    /// The exit code and what is reported when these are what became of the files.
    #[track_caller]
    fn check(ends: Vec<Outcome<(&str, End)>>, expected: &Expect) {
        let current = ferrocup_workspace::current_folder().unwrap();
        let workspace = Workspace::new(Some(current.clone()));
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let mut output = Output::new(&mut stdout, &mut stderr);
        let failures = Failures::default();
        let mut reports = Reports::new(&workspace, Mode::Write, &mut output, &failures);
        for end in ends {
            let next = reports.add(match end {
                Outcome::Done((name, end)) => Outcome::Done(Done {
                    path: FilePath::new(name.as_ref(), Some(&current)).unwrap(),
                    end,
                }),
                Outcome::Panicked => Outcome::Panicked,
            });
            assert!(next.is_continue());
        }
        let exit = reports.finish().number();
        assert_eq!(stdout, b"");
        let stderr = String::from_utf8(stderr).unwrap();
        expected.assert_eq(&format!("exit code: {exit}\n{stderr}"));
    }

    fn done(end: End) -> Outcome<(&'static str, End)> {
        Outcome::Done(("A.java", end))
    }

    #[test]
    fn each_file_that_could_not_be_written_says_what_it_holds() {
        let kinds = [
            WriteFailure::NotFound,
            WriteFailure::PermissionDenied,
            WriteFailure::WrongKind,
            WriteFailure::InUse,
            WriteFailure::NoSpace,
            WriteFailure::Other,
        ];
        let mut ends = vec![done(End::NotWritten(WriteError::ChangedSinceRead))];
        ends.extend(kinds.map(|kind| done(End::NotWritten(WriteError::Failed(kind)))));
        // It is said once for the run, and not for each file.
        ends.push(done(End::NotWritten(WriteError::Stopped)));
        ends.push(done(End::NotWritten(WriteError::Damaged(
            WriteFailure::NoSpace,
        ))));
        check(
            ends,
            &expect![[r#"
                exit code: 3
                A.java: error: this file was changed while Ferrocup formatted it, so it was not written
                  = help: run `ferr fmt` again

                A.java: error: cannot write this file: it is no longer there

                A.java: error: cannot write this file: permission is denied
                  = note: the file is as it was

                A.java: error: cannot write this file: it is not a file

                A.java: error: cannot write this file: another program holds it
                  = note: the file is as it was

                A.java: error: cannot write this file: the disk has no room for it
                  = note: the file is as it was

                A.java: error: cannot write this file: the system reports an error
                  = note: the file is as it was

                A.java: error: this file may be damaged: it could be written only in part, and its old text could not be put back: the disk has no room for it
                  = note: it may hold a part of the new text and a part of the old one
                  = help: restore the file from version control

                0 files written, 0 already formatted, 8 reported
            "#]],
        );
    }

    #[test]
    fn each_path_that_gives_no_text() {
        let named = |failure| done(End::NotFound(WalkErrorKind::Named(failure)));
        check(
            vec![
                named(ReadFailure::NotFound),
                named(ReadFailure::PermissionDenied),
                named(ReadFailure::WrongKind),
                done(End::NotFound(WalkErrorKind::Folder(
                    ReadFailure::PermissionDenied,
                ))),
                done(End::NotRead(ReadFailure::NotFound)),
                done(End::NotRead(ReadFailure::PermissionDenied)),
            ],
            &expect![[r#"
                exit code: 3
                A.java: error: nothing is at this path

                A.java: error: cannot use this path: permission is denied

                A.java: error: cannot use this path: it is not a file or a folder

                A.java: error: cannot list this folder: permission is denied

                A.java: error: cannot read this file: it is no longer there

                A.java: error: cannot read this file: permission is denied

                0 files written, 0 already formatted, 6 reported
            "#]],
        );
    }

    #[test]
    fn an_error_that_many_files_share_is_reported_once() {
        let facts = |path: &str, failure| {
            done(End::NotFound(WalkErrorKind::Facts(FactsError {
                path: path.to_owned(),
                kind: FactsErrorKind::Gitignore(failure),
            })))
        };
        check(
            vec![
                facts(".gitignore", ReadFailure::PermissionDenied),
                facts(".gitignore", ReadFailure::PermissionDenied),
                facts("a/.gitignore", ReadFailure::PermissionDenied),
            ],
            &expect![[r#"
                exit code: 3
                .gitignore: error: cannot read this `.gitignore`: permission is denied

                a/.gitignore: error: cannot read this `.gitignore`: permission is denied

                0 files written, 0 already formatted, 2 reported
            "#]],
        );
    }

    #[test]
    fn the_report_of_a_failure_is_separated_from_the_last_line() {
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let mut output = Output::new(&mut stdout, &mut stderr);
        output.summary("0 files written");
        report(
            Subject::Nothing,
            &[Diagnostic::error("a failure")],
            &mut output,
            &Failures::default(),
        );
        assert_eq!(stderr, b"0 files written\n\nerror: a failure\n");
    }

    #[test]
    fn a_failure_of_ferrocup_is_counted_and_left_to_the_frame() {
        check(
            vec![
                Outcome::Panicked,
                done(End::Failed("two edits overlap".to_owned())),
                done(End::Formatted),
            ],
            &expect![[r#"
                exit code: 0
                0 files written, 1 already formatted, 0 reported, 2 not formatted because Ferrocup failed
            "#]],
        );
    }

    #[test]
    fn a_run_whose_files_are_all_left_out_says_so() {
        check(
            vec![done(End::Skipped)],
            &expect![[r#"
            exit code: 0
            warning: there was nothing to format
              = help: run `ferr config <PATH>` to see what leaves a path out
        "#]],
        );
    }
}
