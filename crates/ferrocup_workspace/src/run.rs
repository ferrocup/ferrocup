//! Work on many items at once.

use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;

/// What the work on one item came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome<R> {
    /// The result of the work.
    Done(R),
    /// The work panicked, which is a mistake in Ferrocup. The other items are worked on all the same.
    Panicked,
}

/// How many outcomes may wait for `each` before the threads wait for it too.
const WAITING: usize = 64;

/// The system starts no thread, so no work was done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnError;

/// How many threads the system says can run at once, or one when it doesn't say.
pub fn available_threads() -> NonZeroUsize {
    thread::available_parallelism().unwrap_or(NonZeroUsize::MIN)
}

/// Runs `work` on each of `items`, on up to `threads` threads at once, and hands each outcome to
/// `each` as soon as it is there.
///
/// The threads take the items one by one, so `items` may still be looking for the next ones while the
/// first are worked on, as a [walk](crate::Workspace::walk) does. The outcomes come in no order that
/// means anything. `each` is called on the thread that calls this, one outcome at a time.
///
/// `work` runs only on threads started here, each with a stack of `stack_size` bytes. When the system
/// starts fewer than asked for, those do all the work.
///
/// When `each` gives [`ControlFlow::Break`], no other item is worked on. Those that were begun are
/// finished, and `each` still gets their outcomes.
///
/// A panic in `work` is caught for its item. One in `items` is caught too: it counts as the outcome of
/// one item, and no other item is taken, because what panicked can't be trusted to go on. For each,
/// `caught` is called on the thread that panicked, before that thread does anything else.
///
/// # Errors
///
/// Gives a [`SpawnError`] when the system starts not even one thread.
///
/// # Panics
///
/// When `each` panics, no other item is taken, the threads end, and the panic goes on to the caller.
pub fn run<T, R: Send>(
    items: impl Iterator<Item = T> + Send,
    threads: NonZeroUsize,
    stack_size: usize,
    work: impl Fn(T) -> R + Sync,
    caught: impl Fn() + Sync,
    mut each: impl FnMut(Outcome<R>) -> ControlFlow<()>,
) -> Result<(), SpawnError> {
    let queue = Queue {
        items: Mutex::new(items),
        ended: AtomicBool::new(false),
    };
    thread::scope(|scope| {
        // A thread that is ahead of `each` waits, so that results don't pile up. When this closure
        // ends, also by a panic, the receiver is gone, and no thread waits for it any longer.
        let (sender, receiver) = mpsc::sync_channel(WAITING);
        let (queue, work, caught) = (&queue, &work, &caught);
        start(threads, |number| {
            // Where there are fewer items than threads, the rest need not be started.
            if number > 0 && queue.has_ended() {
                return false;
            }
            let sender = sender.clone();
            let worker = move || {
                while let Some(outcome) = queue.work_on_next(work, caught) {
                    if sender.send(outcome).is_err() {
                        queue.end();
                    }
                }
            };
            thread::Builder::new()
                .name(format!("ferr-worker-{}", number + 1))
                .stack_size(stack_size)
                .spawn_scoped(scope, worker)
                .is_ok()
        })?;
        // The threads have the other senders, so the outcomes end when the last thread does.
        drop(sender);
        for outcome in receiver {
            if each(outcome).is_break() {
                queue.end();
            }
        }
        Ok(())
    })
}

/// Starts up to `threads` threads. `start_one` is given the number of each, from 0, and says whether
/// it was started. The first that isn't is the last that is tried.
fn start(
    threads: NonZeroUsize,
    mut start_one: impl FnMut(usize) -> bool,
) -> Result<(), SpawnError> {
    if !start_one(0) {
        return Err(SpawnError);
    }
    for number in 1..threads.get() {
        if !start_one(number) {
            break;
        }
    }
    Ok(())
}

/// The items that no thread has taken yet.
struct Queue<I> {
    items: Mutex<I>,
    /// Whether no other item is taken: there is none, or the run is to stop.
    ended: AtomicBool,
}

impl<I: Iterator> Queue<I> {
    fn end(&self) {
        self.ended.store(true, Ordering::SeqCst);
    }

    fn has_ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    /// Takes the next item and does the work on it, or gives `None` when no other item is taken.
    fn work_on_next<R>(
        &self,
        work: impl Fn(I::Item) -> R,
        caught: impl Fn(),
    ) -> Option<Outcome<R>> {
        let next = {
            // A panic is caught before it could poison the lock.
            let mut items = self.items.lock().unwrap_or_else(PoisonError::into_inner);
            if self.has_ended() {
                return None;
            }
            let next = catch(|| items.next(), &caught);
            // The run may have been stopped while the item was looked for. This must be asked before
            // the lock is let go: after that, another thread may find that no item is left, and this
            // item would be lost.
            let stopped = self.has_ended();
            if matches!(next, Outcome::Done(None) | Outcome::Panicked) {
                self.end();
            }
            if stopped && matches!(next, Outcome::Done(_)) {
                return None;
            }
            next
        };
        match next {
            Outcome::Panicked => Some(Outcome::Panicked),
            Outcome::Done(item) => {
                let item = item?;
                Some(catch(|| work(item), caught))
            }
        }
    }
}

/// The result of `run`, with a panic in it caught.
fn catch<R>(run: impl FnOnce() -> R, caught: impl Fn()) -> Outcome<R> {
    // What a panic may leave half done is the item, which is gone, and what the work shares with
    // other threads, which holds up to a panic by itself.
    match panic::catch_unwind(AssertUnwindSafe(run)) {
        Ok(result) => Outcome::Done(result),
        Err(payload) => {
            caught();
            // A payload can be any value, and dropping one could panic again.
            std::mem::forget(payload);
            Outcome::Panicked
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_goes_on_with_the_threads_that_were_started() {
        let started = |allowed: usize| {
            let mut started = Vec::new();
            let result = start(NonZeroUsize::new(4).unwrap(), |number| {
                let starts = number < allowed;
                started.extend(starts.then_some(number));
                starts
            });
            (result, started)
        };
        assert_eq!(started(9), (Ok(()), vec![0, 1, 2, 3]));
        assert_eq!(started(2), (Ok(()), vec![0, 1]));
        assert_eq!(started(0), (Err(SpawnError), vec![]));
    }
}
