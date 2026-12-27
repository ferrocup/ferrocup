//! The threads that do the work which would hold up the loop.
//!
//! A thread is started when there is a piece of work and no thread is free for it, until there are as
//! many as the server may have. So a session that never formats starts none, and a large number
//! costs nothing until it is used.

use std::num::NonZeroUsize;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::{self, JoinHandle};

use ferrocup_java_syntax::STACK_SIZE;

use crate::work::{Outcome, Task};

/// Says that the result of a piece of work is no longer wanted. A clone is the same flag.
#[derive(Clone, Debug, Default)]
pub(crate) struct Dropped(Arc<AtomicBool>);

impl Dropped {
    pub(crate) fn set(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub(crate) fn is_set(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// A piece of work for a thread. Its number is its own, so its result is never taken for another's.
struct Job {
    number: u64,
    uri: String,
    dropped: Dropped,
    task: Task,
}

/// What came of a piece of work.
#[derive(Debug)]
pub(crate) struct Finished {
    /// The number it was handed in with.
    pub(crate) number: u64,
    /// The address of the document that it is about.
    pub(crate) uri: String,
    /// How it ended.
    pub(crate) ended: Ended,
}

/// How a piece of work ended.
#[derive(Debug)]
pub(crate) enum Ended {
    /// It was dropped before a thread began it.
    NotStarted,
    /// This is its result. Work that panicked gives one that says so.
    Done(Outcome),
}

/// Where a panic of a worker happened, and what it said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanicReport {
    /// The file, line and column.
    pub place: String,
    /// The message, unless the panic had none.
    pub message: Option<String>,
}

impl PanicReport {
    fn words(&self) -> String {
        let place = &self.place;
        match &self.message {
            Some(message) => format!("panicked at {place}: {message}"),
            None => format!("panicked at {place}"),
        }
    }
}

/// The system starts not even one thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NoThread;

/// What every thread has.
struct Shared {
    /// The work that no thread has taken yet.
    jobs: Mutex<mpsc::Receiver<Job>>,
    /// Does a piece of work.
    work: Box<dyn Fn(Task) -> Outcome + Send + Sync>,
    /// Gives the report of a panic that the thread it is called on has just caught.
    take_panic: Box<dyn Fn() -> Option<PanicReport> + Send + Sync>,
    /// Hands on what came of it.
    finished: Box<dyn Fn(Finished) + Send + Sync>,
}

/// The threads, and the work they have.
pub(crate) struct Workers {
    /// The most threads that are started.
    most: NonZeroUsize,
    threads: Vec<JoinHandle<()>>,
    jobs: mpsc::Sender<Job>,
    /// How many pieces of work are not finished, which the threads are busy with or that wait.
    unfinished: usize,
    shared: Arc<Shared>,
}

impl Workers {
    /// Up to `most` threads that do each piece of work with `work`, and hand what came of it to
    /// `finished`. A thread that catches a panic of the work asks `take_panic` for its report. None is
    /// started yet.
    pub(crate) fn new(
        most: NonZeroUsize,
        work: impl Fn(Task) -> Outcome + Send + Sync + 'static,
        take_panic: impl Fn() -> Option<PanicReport> + Send + Sync + 'static,
        finished: impl Fn(Finished) + Send + Sync + 'static,
    ) -> Self {
        let (jobs, waiting) = mpsc::channel();
        Self {
            most,
            threads: Vec::new(),
            jobs,
            unfinished: 0,
            shared: Arc::new(Shared {
                jobs: Mutex::new(waiting),
                work: Box::new(work),
                take_panic: Box::new(take_panic),
                finished: Box::new(finished),
            }),
        }
    }

    /// Sets the most threads that are started. None may have been started yet.
    pub(crate) fn set_most(&mut self, most: NonZeroUsize) {
        self.most = most;
    }

    /// Hands in a piece of work about the document at `uri`. It is not begun once `dropped` is set.
    /// Either way `finished` is told of it once, and the caller then calls
    /// [`one_finished`](Self::one_finished).
    pub(crate) fn hand_in(
        &mut self,
        number: u64,
        uri: &str,
        dropped: Dropped,
        task: Task,
    ) -> Result<(), NoThread> {
        if self.unfinished >= self.threads.len() && self.threads.len() < self.most.get() {
            self.start_one();
        }
        if self.threads.is_empty() {
            return Err(NoThread);
        }
        let job = Job {
            number,
            uri: uri.to_owned(),
            dropped,
            task,
        };
        // The threads share the other end, which is there as long as this is.
        self.jobs.send(job).map_err(|_| NoThread)?;
        self.unfinished += 1;
        Ok(())
    }

    /// Counts a piece of work as finished.
    pub(crate) fn one_finished(&mut self) {
        self.unfinished = self.unfinished.saturating_sub(1);
    }

    /// Starts a thread. Where the system starts no more, those that are there do all the work.
    fn start_one(&mut self) {
        let shared = Arc::clone(&self.shared);
        let thread = thread::Builder::new()
            .name(format!("ferrocup-lsp-worker-{}", self.threads.len() + 1))
            .stack_size(STACK_SIZE)
            .spawn(move || shared.work_until_the_end());
        self.threads.extend(thread);
    }

    /// Ends the threads, and waits for what they have begun. What was handed in and not dropped is
    /// done first.
    pub(crate) fn end(self) {
        drop(self.jobs);
        for thread in self.threads {
            // It catches the panics of the work, and has no other.
            let _ = thread.join();
        }
    }
}

impl Shared {
    fn work_until_the_end(&self) {
        while let Some(job) = self.next() {
            let ended = if job.dropped.is_set() {
                Ended::NotStarted
            } else {
                // What a panic may leave half done is the task, which is gone.
                let result = panic::catch_unwind(AssertUnwindSafe(|| (self.work)(job.task)));
                Ended::Done(result.unwrap_or_else(|payload| {
                    let report = (self.take_panic)();
                    // A payload can be any value, and dropping one could panic again.
                    std::mem::forget(payload);
                    Outcome::Failed(report.map_or_else(
                        || "panicked at an unknown place".to_owned(),
                        |report| report.words(),
                    ))
                }))
            };
            (self.finished)(Finished {
                number: job.number,
                uri: job.uri,
                ended,
            });
        }
    }

    /// Waits for the next piece of work. There is none once the server ends.
    fn next(&self) -> Option<Job> {
        // One thread waits for the work, and the others for the lock. No panic can leave the queue
        // half changed.
        let jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        jobs.recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;
    use std::sync::Arc;

    use ferrocup_engine::Part;
    use ferrocup_text::ColumnUnit;
    use ferrocup_workspace::FilePath;

    use super::{Dropped, Workers};
    use crate::documents::Text;
    use crate::work::{Outcome, Task};

    #[test]
    fn a_thread_is_started_only_when_none_is_free_and_never_more_than_the_most() {
        let two = NonZeroUsize::new(2).unwrap();
        let mut workers = Workers::new(two, |_| Outcome::Problems(Vec::new()), || None, drop);
        let folder = ferrocup_workspace::current_folder().unwrap();
        let hand_in = |workers: &mut Workers| {
            let task = Task::Format {
                path: FilePath::new("A.java".as_ref(), Some(&folder)).unwrap(),
                text: Arc::new(Text::new(String::new()).unwrap()),
                part: Part::WholeFile,
                unit: ColumnUnit::Utf8,
            };
            workers
                .hand_in(1, "file:///A.java", Dropped::default(), task)
                .unwrap();
            workers.threads.len()
        };
        assert_eq!(workers.threads.len(), 0);
        assert_eq!(hand_in(&mut workers), 1);
        workers.one_finished();
        assert_eq!(hand_in(&mut workers), 1);
        assert_eq!(hand_in(&mut workers), 2);
        assert_eq!(hand_in(&mut workers), 2);
        workers.end();
    }
}
