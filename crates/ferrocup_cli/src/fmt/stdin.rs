//! The text of standard input, formatted as a file at a path would be.

use std::io::Read;
use std::iter;
use std::num::NonZeroUsize;
use std::sync::Arc;

use ferrocup_config::Kind;
use ferrocup_diagnostics::{Diagnostic, Subject};
use ferrocup_engine::{Admission, admit};
use ferrocup_java_syntax::STACK_SIZE;
use ferrocup_text::SourceText;
use ferrocup_workspace::{
    FilePath, Outcome, SpawnError, WalkErrorKind, Workspace, Written, run as run_in_parallel,
};

use super::file::{Done, End, New, after_write, new_text};
use super::lines::{Lines, PastTheEnd};
use super::reports::Reports;
use super::{Mode, no_thread};
use crate::exit::FmtExit;
use crate::{Exit, Failures, Output, report};

/// What becomes of the text.
enum Answer {
    /// This is written to standard output.
    Text(Vec<u8>),
    /// The text has none of the lines that were asked for, and is written to standard output as it came.
    PastTheEnd(FilePath, PastTheEnd, Vec<u8>),
    /// The path is left out. The text is written to standard output as it came.
    LeftOut(Vec<u8>),
    /// Standard output gets no text.
    Done(Done),
}

/// Formats or checks the text that `input` gives. It belongs to `path`, where nothing is read.
pub(super) fn format(
    workspace: &Workspace,
    path: FilePath,
    mode: Mode,
    lines: Option<&Lines>,
    input: &mut dyn Read,
    output: &mut Output<'_>,
    failures: &Failures,
) -> Exit {
    let mut bytes = Vec::new();
    if input.read_to_end(&mut bytes).is_err() {
        // What was read before that may be a part of the text, so nothing is made of it.
        let diagnostic = Diagnostic::error("Ferrocup could not read standard input");
        report(Subject::Nothing, &[diagnostic], output, failures);
        return FmtExit::Reported.into();
    }
    let mut reports = Reports::new(workspace, mode, output, failures);
    // This thread may have a stack that is too small for the parser, so one is started.
    let result = run_in_parallel(
        iter::once((path, bytes)),
        NonZeroUsize::MIN,
        STACK_SIZE,
        |(path, bytes)| answer(workspace, path, mode, lines, bytes),
        || failures.caught(),
        |outcome| match outcome {
            Outcome::Done(Answer::Text(text)) => reports.text(&text),
            Outcome::Done(Answer::PastTheEnd(path, lines, text)) => {
                reports.past_the_end(&path, &lines);
                reports.text(&text)
            }
            Outcome::Done(Answer::LeftOut(text)) => reports.left_out(&text),
            Outcome::Done(Answer::Done(done)) => reports.add(Outcome::Done(done)),
            Outcome::Panicked => reports.add(Outcome::Panicked),
        },
    );
    match result {
        Ok(()) => reports.finish_text(),
        Err(SpawnError) => no_thread(output, failures),
    }
}

fn answer(
    workspace: &Workspace,
    path: FilePath,
    mode: Mode,
    lines: Option<&Lines>,
    bytes: Vec<u8>,
) -> Answer {
    let end = match workspace.facts(&path, Kind::File) {
        Err(error) => End::NotFound(WalkErrorKind::Facts(error)),
        Ok(facts) => match (admit(&facts), mode) {
            (Admission::Skip(_), Mode::Write) => return Answer::LeftOut(bytes),
            (Admission::Skip(_), Mode::Check) => End::Skipped,
            (Admission::Report(reported), _) => End::Reported(reported, None),
            (Admission::Read(settings), _) => {
                let text = SourceText::from_bytes(bytes).map(Arc::new);
                match (new_text(text, settings, lines), mode) {
                    (Err(end), _) => end,
                    (Ok((_, New::Text(after))), Mode::Write) => {
                        return Answer::Text(after.into_bytes());
                    }
                    (Ok((before, New::Same)), Mode::Write) => {
                        return Answer::Text(before.as_str().into());
                    }
                    (Ok((before, New::PastTheEnd(lines))), Mode::Write) => {
                        return Answer::PastTheEnd(path, lines, before.as_str().into());
                    }
                    (Ok((_, New::Same)), Mode::Check) => End::Formatted,
                    (Ok((_, New::PastTheEnd(lines))), Mode::Check) => End::PastTheEnd(lines),
                    (Ok((before, New::Text(after))), Mode::Check) => {
                        after_write(Ok(Written::Changed), before.as_str(), &after)
                    }
                }
            }
        },
    };
    Answer::Done(Done { path, end })
}
