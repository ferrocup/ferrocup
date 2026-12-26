//! Work on many items at once. Nothing here touches the disk.
#![expect(
    clippy::unwrap_used,
    reason = "helpers of tests, which fail where this does"
)]

use std::collections::BTreeSet;
use std::hint::black_box;
use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Barrier, Mutex, mpsc};
use std::thread::{self, ThreadId};
use std::time::Duration;

use ferrocup_workspace::{Outcome, SpawnError, available_threads, run};

const STACK: usize = 256 * 1024;

/// The numbers of threads that most tests run with.
const THREADS: [usize; 4] = [1, 2, 3, 16];

fn threads(count: usize) -> NonZeroUsize {
    NonZeroUsize::new(count).unwrap()
}

/// Runs `work` on all of `items`, and gives the outcomes as they came.
fn outcomes<T, R: Send>(
    items: impl Iterator<Item = T> + Send,
    count: usize,
    work: impl Fn(T) -> R + Sync,
) -> Vec<Outcome<R>> {
    let mut outcomes = Vec::new();
    let result = run(
        items,
        threads(count),
        STACK,
        work,
        || {},
        |outcome| {
            outcomes.push(outcome);
            ControlFlow::Continue(())
        },
    );
    assert_eq!(result, Ok(()));
    outcomes
}

/// The results, in order, and how many panics there were.
fn sorted<R: Ord>(outcomes: Vec<Outcome<R>>) -> (Vec<R>, usize) {
    let mut panics = 0;
    let mut results: Vec<R> = outcomes
        .into_iter()
        .filter_map(|outcome| match outcome {
            Outcome::Done(result) => Some(result),
            Outcome::Panicked => {
                panics += 1;
                None
            }
        })
        .collect();
    results.sort();
    (results, panics)
}

/// Runs `test` on another thread, so that a run that waits for ever fails and does not hang.
fn in_time<R: Send + 'static>(test: impl FnOnce() -> R + Send + 'static) -> R {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(test()));
    receiver.recv_timeout(Duration::from_secs(60)).unwrap()
}

#[test]
fn every_item_gives_one_outcome_at_any_number_of_threads() {
    let expected: Vec<u32> = (0..2_000).map(|item| item * 2).collect();
    for count in THREADS {
        let all = outcomes(0..2_000_u32, count, |item| item * 2);
        assert_eq!(sorted(all), (expected.clone(), 0), "{count} threads");
    }
    for items in 0..5 {
        // An item that is taken just before another thread finds that none is left is not lost.
        for _ in 0..200 {
            let all = outcomes(0..items, 4, |item| item);
            assert_eq!(all.len(), items);
        }
    }
}

#[test]
fn the_threads_work_at_the_same_time() {
    in_time(|| {
        // Each waits until all four are there.
        let together = Barrier::new(4);
        let all = outcomes(0..4, 4, |item| {
            together.wait();
            item
        });
        assert_eq!(all.len(), 4);
    });
}

#[test]
fn an_outcome_is_handed_over_before_the_next_item_is_known() {
    in_time(|| {
        let (sender, receiver) = mpsc::channel();
        // The second item comes only when the outcome of the first was handed over.
        let mut first = true;
        let items = std::iter::from_fn(move || {
            if std::mem::take(&mut first) {
                return Some(0);
            }
            receiver.recv().ok()
        });
        let mut sender = Some(sender);
        let mut seen = Vec::new();
        let result = run(
            items,
            threads(2),
            STACK,
            |item: i32| item,
            || {},
            |outcome| {
                seen.push(outcome);
                if let Some(sender) = sender.take() {
                    sender.send(1).unwrap();
                }
                ControlFlow::Continue(())
            },
        );
        assert_eq!(result, Ok(()));
        assert_eq!(seen, [Outcome::Done(0), Outcome::Done(1)]);
    });
}

#[test]
fn a_panic_is_an_outcome_and_the_other_items_are_finished() {
    for count in THREADS {
        let told: Mutex<Vec<ThreadId>> = Mutex::default();
        let panicked: Mutex<Vec<ThreadId>> = Mutex::default();
        let mut all = Vec::new();
        let result = run(
            0..100,
            threads(count),
            STACK,
            |item| {
                if item % 10 == 3 {
                    panicked.lock().unwrap().push(thread::current().id());
                    panic!("item {item}");
                }
                item
            },
            || told.lock().unwrap().push(thread::current().id()),
            |outcome| {
                all.push(outcome);
                ControlFlow::Continue(())
            },
        );
        assert_eq!(result, Ok(()));
        let expected = (0..100).filter(|item| item % 10 != 3).collect();
        assert_eq!(sorted(all), (expected, 10));
        // Each is told of once, on the thread that it was on.
        let ids = |threads: Mutex<Vec<ThreadId>>| {
            let mut ids: Vec<String> = threads
                .into_inner()
                .unwrap()
                .iter()
                .map(|id| format!("{id:?}"))
                .collect();
            ids.sort();
            ids
        };
        assert_eq!(ids(told), ids(panicked));
    }
}

#[test]
fn a_panic_whose_value_panics_when_it_is_dropped_is_one_outcome() {
    struct PanicsWhenDropped;
    impl Drop for PanicsWhenDropped {
        fn drop(&mut self) {
            panic!("dropped");
        }
    }
    let all = outcomes(0..3, 2, |item| {
        if item == 1 {
            std::panic::panic_any(PanicsWhenDropped);
        }
        item
    });
    assert_eq!(sorted(all), (vec![0, 2], 1));
}

#[test]
fn a_panic_in_the_items_is_one_outcome_and_ends_the_run() {
    in_time(|| {
        for count in THREADS {
            let items = (0..20).inspect(|item| assert_ne!(*item, 5, "no more items"));
            let all = outcomes(items, count, |item| item);
            assert_eq!(sorted(all), ((0..5).collect(), 1), "{count} threads");
        }
    });
}

#[test]
fn a_panic_in_the_handling_of_an_outcome_reaches_the_caller() {
    in_time(|| {
        let result = std::panic::catch_unwind(|| {
            // The items have no end, so a thread that went on after the panic would never stop.
            run(
                0_u64..,
                threads(4),
                STACK,
                |item: u64| item,
                || {},
                |_| panic!("the handling"),
            )
        });
        assert!(result.is_err());
    });
}

#[test]
fn a_stop_takes_no_other_item_and_hands_over_what_was_begun() {
    in_time(|| {
        for count in THREADS {
            let begun = AtomicUsize::new(0);
            let mut handed_over = 0;
            // The items have no end, so only the stop ends the run.
            let result = run(
                0_u64..,
                threads(count),
                STACK,
                |_| begun.fetch_add(1, Ordering::SeqCst),
                || {},
                |_| {
                    handed_over += 1;
                    if handed_over == 10 {
                        ControlFlow::Break(())
                    } else {
                        ControlFlow::Continue(())
                    }
                },
            );
            assert_eq!(result, Ok(()));
            assert!(handed_over >= 10);
            assert_eq!(handed_over, begun.load(Ordering::SeqCst));
        }
    });
}

#[test]
fn an_item_that_was_looked_for_when_the_stop_came_is_not_worked_on() {
    in_time(|| {
        let (sender, receiver) = mpsc::channel::<()>();
        let mut item = 0;
        let items = std::iter::from_fn(move || {
            item += 1;
            if item == 2 {
                // Until the stop was asked for.
                let _ = receiver.recv();
                thread::sleep(Duration::from_millis(50));
            }
            Some(item)
        });
        let mut sender = Some(sender);
        let mut seen = Vec::new();
        let result = run(
            items,
            threads(1),
            STACK,
            |item| item,
            || {},
            |outcome| {
                seen.push(outcome);
                sender.take();
                ControlFlow::Break(())
            },
        );
        assert_eq!(result, Ok(()));
        assert_eq!(seen, [Outcome::Done(1)]);
    });
}

/// Calls itself `levels` times, each with more than a kilobyte of stack.
fn deep(levels: usize) -> usize {
    let frame = black_box([1_u8; 1024]);
    let below = if levels == 0 { 0 } else { deep(levels - 1) };
    below + usize::from(black_box(frame)[0])
}

#[test]
fn the_work_has_the_stack_that_was_asked_for() {
    // More than the 8 MB that a thread has at most when nobody says how much.
    let levels = 10 * 1024;
    let mut all = Vec::new();
    let result = run(
        [levels].into_iter(),
        threads(1),
        128 * 1024 * 1024,
        deep,
        || {},
        |outcome| {
            all.push(outcome);
            ControlFlow::Continue(())
        },
    );
    assert_eq!(result, Ok(()));
    assert_eq!(all, [Outcome::Done(levels + 1)]);
}

#[test]
fn the_work_runs_on_named_threads_and_never_on_the_one_that_calls() {
    let caller = thread::current().id();
    for count in [1, 4] {
        let names = Mutex::new(BTreeSet::new());
        let all = outcomes(0..500, count, |_| {
            let thread = thread::current();
            names
                .lock()
                .unwrap()
                .insert(thread.name().unwrap().to_owned());
            thread.id() != caller
        });
        assert!(all.iter().all(|outcome| *outcome == Outcome::Done(true)));
        let names = names.into_inner().unwrap();
        assert!(names.len() <= count);
        assert!(names.iter().all(|name| name.starts_with("ferr-worker-")));
    }
}

#[test]
fn a_run_that_can_start_no_thread_is_an_error() {
    // More than any system has room for, and a whole number of pages.
    let stack = 1 << (usize::BITS - 3);
    let result = run(
        0..3,
        threads(2),
        stack,
        |item: i32| item,
        || {},
        |_| panic!("no work was done"),
    );
    assert_eq!(result, Err(SpawnError));
}

#[test]
fn the_system_can_run_a_thread() {
    assert!(available_threads().get() >= 1);
}
