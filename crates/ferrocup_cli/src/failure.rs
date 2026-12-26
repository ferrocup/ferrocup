//! A failure of Ferrocup's own: a panic, or an error that should not be possible. Both are bugs in
//! Ferrocup, and never a problem with a person's code or configuration.

use std::backtrace::{Backtrace, BacktraceStatus};
use std::cell::Cell;
use std::io::Write;
use std::mem;
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

use ferrocup_diagnostics::{Diagnostic, Subject, to_text};

use crate::{Exit, Output};

/// How far a panic of this thread has come.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unwinding {
    /// There is none, or it was caught.
    No,
    /// The hook has recorded one. Another before it is caught makes Rust abort.
    Recorded,
    /// The hook has seen another, and has written the report.
    Reported,
}

thread_local! {
    /// The mark the hook keeps for each thread. `std::thread::panicking` can't stand in for it: on
    /// Rust 1.101.0 it is already true in the hook for a first panic.
    static UNWINDING: Cell<Unwinding> = const { Cell::new(Unwinding::No) };
}

/// Where a panic happened and what it said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panic {
    /// The file, line and column, with `/` between the parts of the path on every platform.
    pub place: String,
    /// The message, unless the panic had none.
    pub message: Option<String>,
    /// The backtrace, if the environment asks the standard library for one.
    pub backtrace: Option<String>,
}

enum Failure {
    /// A panic, and the thread it was on.
    Panic(ThreadId, Panic),
    /// An error that should not be possible.
    Impossible(String),
}

/// The failures of Ferrocup's own that a run has had so far, on any of its threads. One that is
/// still here when the run ends is reported, and the run ends with exit code 101.
///
/// A clone is the same list, so a thread can have one.
#[derive(Clone, Default)]
pub struct Failures(Arc<Mutex<Vec<Failure>>>);

impl Failures {
    /// Hands over an error that should not be possible. `what` says what happened.
    pub fn hand_over(&self, what: impl Into<String>) {
        // Made before the list is locked. A caller's conversion can panic, and the panic hook
        // locks the list on this same thread.
        let what = what.into();
        self.list().push(Failure::Impossible(what));
    }

    /// Says that this thread caught its panic and goes on. The panic is still reported when the run
    /// ends.
    ///
    /// Code that catches a panic calls this or [`take_caught`](Self::take_caught) on the thread that
    /// panicked, before it does anything else. Otherwise the thread's next panic is taken for one
    /// that happens while the first unwinds.
    pub fn caught(&self) {
        UNWINDING.set(Unwinding::No);
    }

    /// Takes the panic that this thread caught out of the list, for a caller that reports it in its
    /// own way. It then does not change how the run ends.
    pub fn take_caught(&self) -> Option<Panic> {
        self.caught();
        match self.take_last()? {
            Failure::Panic(_, panic) => Some(panic),
            Failure::Impossible(_) => None,
        }
    }

    fn list(&self) -> MutexGuard<'_, Vec<Failure>> {
        // Nothing that holds the lock can leave the list half changed.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The panic hook: records a panic, and prints nothing.
    ///
    /// The exception is a panic while another unwinds. Rust aborts after it, so nothing else could
    /// report the first one, and its report is written here, once. Rust calls the hook a third time
    /// for the abort itself.
    ///
    /// Each panic is recorded all the same. If there is no abort after all, because the code that
    /// caught the first panic did not say so, the run still ends as one that failed.
    fn record(&self, info: &PanicHookInfo<'_>, stderr: &Mutex<impl Write>) {
        match UNWINDING.get() {
            Unwinding::No => UNWINDING.set(Unwinding::Recorded),
            Unwinding::Recorded => {
                UNWINDING.set(Unwinding::Reported);
                let first = {
                    let list = self.list();
                    let first = list.iter().rfind(|failure| is_on_this_thread(failure));
                    report(first)
                };
                if let Ok(shown) = to_text(Subject::Nothing, &[first], 0) {
                    let mut stderr = stderr.lock().unwrap_or_else(PoisonError::into_inner);
                    // There is nowhere left to report a failure to.
                    let _ = stderr.write_all(shown.text.as_bytes());
                }
            }
            Unwinding::Reported => {}
        }
        let panic = Panic::new(info);
        self.list()
            .push(Failure::Panic(thread::current().id(), panic));
    }

    /// Takes this thread's last panic out of the list.
    fn take_last(&self) -> Option<Failure> {
        let mut list = self.list();
        let index = list.iter().rposition(is_on_this_thread)?;
        Some(list.remove(index))
    }
}

fn is_on_this_thread(failure: &Failure) -> bool {
    matches!(failure, Failure::Panic(thread, _) if *thread == thread::current().id())
}

impl Panic {
    fn new(info: &PanicHookInfo<'_>) -> Self {
        let place = info.location().map_or_else(
            || "an unknown place".to_owned(),
            |location| {
                let file = location.file().replace('\\', "/");
                format!("{file}:{}:{}", location.line(), location.column())
            },
        );
        let backtrace = Backtrace::capture();
        Self {
            place,
            message: info.payload_as_str().map(str::to_owned),
            backtrace: (backtrace.status() == BacktraceStatus::Captured)
                .then(|| backtrace.to_string()),
        }
    }
}

/// The report of these failures.
fn report<'a>(failures: impl IntoIterator<Item = &'a Failure>) -> Diagnostic {
    let mut report = Diagnostic::error("Ferrocup failed, and that is a bug in Ferrocup");
    for failure in failures {
        match failure {
            Failure::Panic(_, panic) => {
                let place = &panic.place;
                report = report.with_note(match &panic.message {
                    Some(message) => format!("panicked at {place}: {message}"),
                    None => format!("panicked at {place}"),
                });
                if let Some(backtrace) = &panic.backtrace {
                    report = report.with_note(format!("backtrace:\n{backtrace}"));
                }
            }
            Failure::Impossible(what) => report = report.with_note(what),
        }
    }
    report.with_help(concat!(
        "please report it at ",
        env!("CARGO_PKG_REPOSITORY"),
        "/issues, with the command you ran and this message"
    ))
}

/// Runs `run`, and reports what it leaves in the list of failures and a panic that it lets out. The
/// run then ends with exit code 101.
///
/// A result that `run` wrote and did not flush is flushed when it ends. A run that has an exit code
/// for output that could not be written flushes its result itself, as [`run`](crate::run) does. The
/// guard has no such code to give, so a flush of its own that fails is a failure of Ferrocup's own.
///
/// `stderr` is standard error once more, for the one report that can't wait until the run has
/// ended: Rust aborts when a panic happens while another unwinds.
///
/// The panic hook belongs to the whole process, so only one guard may be at work at a time. The
/// hook from before is put back when the run has ended.
pub fn guard(
    output: &mut Output<'_>,
    stderr: impl Write + Send + 'static,
    run: impl FnOnce(&mut Output<'_>, &Failures) -> Exit,
) -> Exit {
    let failures = Failures::default();
    let (recorder, stderr) = (failures.clone(), Mutex::new(stderr));
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| recorder.record(info, &stderr)));
    // What a panic may have left half done is the output, and it is only flushed afterwards.
    let result = panic::catch_unwind(AssertUnwindSafe(|| run(output, &failures)));
    failures.caught();
    // What the run wrote comes before a report. The stream is not Ferrocup's code either, so a
    // panic of its flush is caught and recorded as one of the run is.
    let panicked = result.is_err();
    let flushed = panic::catch_unwind(AssertUnwindSafe(|| {
        // A run that panicked has failed already, so it does not matter whether its flush does.
        if output.is_not_flushed() && output.flush().is_err() && !panicked {
            failures.hand_over(
                "the run ended with output that was not flushed, and it could not be written",
            );
        }
    }));
    panic::set_hook(previous);
    failures.caught();

    let list = mem::take(&mut *failures.list());
    // A payload can be any value, and dropping one could panic again.
    if let Err(payload) = flushed {
        mem::forget(payload);
    }
    match result {
        Ok(exit) if list.is_empty() => return exit,
        Ok(_) => {}
        Err(payload) => mem::forget(payload),
    }
    // Only a diagnostic with a range can't be shown.
    if let Ok(shown) = to_text(Subject::Nothing, &[report(&list)], 0) {
        output.diagnostics(&shown);
    }
    Exit::FAILED
}
