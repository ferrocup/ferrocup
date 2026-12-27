//! Runs a benchmark, times it and counts its memory.
//!
//! A benchmark prepares its input and checks one iteration before the clock starts. Then it warms
//! up, and gives samples. A sample is as many iterations as last for the time a [`Plan`] names. One
//! more iteration, after the last sample, is counted and not timed. Where an iteration is a process, each
//! is a sample of its own, and no memory is counted.

use std::time::Duration;

use crate::allocator::memory_of;
use crate::record::{Fingerprint, Record};
use crate::statistics::{Tenths, Times};

/// What a benchmark does in one iteration, with everything that it keeps from one to the next.
pub trait Work {
    /// One iteration: the call that is measured, and the dropping of what it gives back. What goes in
    /// and what comes out pass through [`std::hint::black_box`].
    ///
    /// It leaves what it keeps as it found it. How many iterations came before the one whose memory
    /// is counted depends on the clock, so something that grew would be counted in one run and not in
    /// the next.
    fn iterate(&mut self);

    /// Whether an iteration starts a process, which has ended when it is checked. The harness then calls
    /// [`Self::make_ready`] before each one and [`Self::check`] after it, both outside the clock.
    fn is_a_process(&self) -> bool {
        false
    }

    /// Makes ready what the next process changes.
    ///
    /// # Errors
    ///
    /// Says what could not be made ready. The benchmark then stops.
    fn make_ready(&mut self) -> Result<(), String> {
        Ok(())
    }

    /// Checks how the process ended.
    ///
    /// # Errors
    ///
    /// Says what it did not do. The benchmark then stops.
    fn check(&mut self) -> Result<(), String> {
        Ok(())
    }

    /// Ends what the benchmark kept alive, after the last iteration.
    ///
    /// # Errors
    ///
    /// Says what did not end as it should. The result is then not recorded.
    fn close(self: Box<Self>) -> Result<(), String> {
        Ok(())
    }
}

/// A benchmark that is ready for the clock.
pub struct Prepared {
    /// The fingerprint of its input.
    pub input: Fingerprint,
    /// What is counted, such as the tokens of the input. No machine changes one of these, but
    /// for the threads that a process is given. The harness adds the counts of memory, but for a process.
    pub counts: Vec<(&'static str, u64)>,
    /// What is timed, and whose memory is counted.
    pub work: Box<dyn Work>,
}

/// Builds the input of a benchmark and checks what one iteration gives.
pub type Prepare = Box<dyn Fn() -> Result<Prepared, String>>;

/// A benchmark: its name, and how it is made ready.
pub struct Benchmark {
    /// Its stage and its input, as in `stage/input`, with no space in it.
    pub name: String,
    /// Everything that is done before the clock.
    pub prepare: Prepare,
}

/// How long a benchmark runs.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// How long it runs before its first sample.
    pub warm_up: Duration,
    /// How many samples it gives.
    pub samples: usize,
    /// How long a sample lasts, or one iteration when that is longer.
    pub sample: Duration,
}

impl Plan {
    /// What every benchmark runs with. These are first values, which the first numbers of the lexer
    /// and the parser confirm or change.
    pub const DEFAULT: Self = Self {
        warm_up: Duration::from_millis(500),
        samples: 30,
        sample: Duration::from_millis(10),
    };
}

/// Refuses a build that would measure the wrong thing.
///
/// # Errors
///
/// When the build has debug assertions: the lexer reads each file twice in it.
pub fn check_build(has_debug_assertions: bool) -> Result<(), String> {
    if has_debug_assertions {
        return Err("a build with debug assertions measures nothing: build with --release".into());
    }
    Ok(())
}

/// Prepares a benchmark, times it, counts the memory of one iteration and closes it. `now` is
/// the time since any fixed moment.
///
/// # Errors
///
/// What went wrong before the clock or at the end, with the name of the benchmark.
pub fn measure(
    benchmark: &Benchmark,
    plan: Plan,
    now: impl Fn() -> Duration,
) -> Result<Record, String> {
    let name = &benchmark.name;
    let in_benchmark = |error: String| format!("{name}: {error}");
    let mut prepared = (benchmark.prepare)().map_err(in_benchmark)?;
    let times = if prepared.work.is_a_process() {
        time_processes(plan, now, &mut *prepared.work).map_err(in_benchmark)?
    } else {
        time(plan, now, || prepared.work.iterate())
    };
    let times = times.ok_or_else(|| in_benchmark("the plan asks for no sample".into()))?;
    // The allocator sees nothing of another process.
    if !prepared.work.is_a_process() {
        let memory = memory_of(|| prepared.work.iterate());
        prepared.counts.extend([
            ("allocations", memory.allocations),
            ("allocated-bytes", memory.allocated_bytes),
            ("peak-bytes", memory.peak_bytes),
        ]);
    }
    prepared.work.close().map_err(in_benchmark)?;
    let counts = prepared.counts.into_iter();
    Ok(Record {
        name: name.clone(),
        input: prepared.input,
        times,
        counts: counts.map(|(name, count)| (name.into(), count)).collect(),
    })
}

/// Times an iteration, or gives `None` for a plan with no sample.
fn time(plan: Plan, now: impl Fn() -> Duration, mut iterate: impl FnMut()) -> Option<Times> {
    let start = now();
    let mut iterations = 0_u64;
    let warm_up = loop {
        iterate();
        iterations += 1;
        let elapsed = now().saturating_sub(start);
        if elapsed >= plan.warm_up {
            break elapsed;
        }
    };
    // As many as last for a sample, rounded up.
    let wanted = (plan.sample.as_nanos() * u128::from(iterations))
        .div_ceil(warm_up.as_nanos().max(1))
        .max(1);
    let wanted = u64::try_from(wanted).unwrap_or(u64::MAX);
    let samples = (0..plan.samples).map(|_| {
        let start = now();
        for _ in 0..wanted {
            iterate();
        }
        Tenths::each(now().saturating_sub(start), wanted)
    });
    Times::of(samples.collect())
}

/// Times processes, one for each sample, or gives `None` for a plan with no sample. Only the processes
/// themselves count for the time of the warm-up.
fn time_processes(
    plan: Plan,
    now: impl Fn() -> Duration,
    work: &mut dyn Work,
) -> Result<Option<Times>, String> {
    let mut run = || {
        work.make_ready()?;
        let start = now();
        work.iterate();
        let time = now().saturating_sub(start);
        work.check()?;
        Ok::<_, String>(time)
    };
    let mut warm_up = Duration::ZERO;
    loop {
        warm_up += run()?;
        if warm_up >= plan.warm_up {
            break;
        }
    }
    let samples = (0..plan.samples).map(|_| Ok(Tenths::each(run()?, 1)));
    Ok(Times::of(samples.collect::<Result<_, String>>()?))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::*;

    const PLAN: Plan = Plan {
        warm_up: Duration::from_nanos(100),
        samples: 3,
        sample: Duration::from_nanos(45),
    };

    /// A clock that only the work moves, by the next of these times, and by the last from then on.
    struct Clock {
        now: Cell<Duration>,
        iterations: Cell<usize>,
        times: &'static [u64],
    }

    impl Clock {
        fn new(times: &'static [u64]) -> Rc<Self> {
            Rc::new(Self {
                now: Cell::default(),
                iterations: Cell::default(),
                times,
            })
        }

        fn iterate(&self) {
            let index = self.iterations.get();
            let time = self.times.get(index).or(self.times.last()).unwrap();
            self.now.set(self.now.get() + Duration::from_nanos(*time));
            self.iterations.set(index + 1);
        }
    }

    #[test]
    fn a_sample_is_as_many_iterations_as_last_for_its_time() {
        // Ten iterations warm up. A sample is then five, as four last for less than 45 nanoseconds.
        let clock = Clock::new(&[10]);
        let times = time(PLAN, || clock.now.get(), || clock.iterate()).unwrap();
        assert_eq!(clock.iterations.get(), 10 + 3 * 5);
        assert_eq!((times.samples, times.median), (3, Tenths(100)));
    }

    #[test]
    fn a_long_iteration_is_a_sample_of_its_own() {
        let clock = Clock::new(&[1_000, 2_000, 9_000, 4_000]);
        let times = time(PLAN, || clock.now.get(), || clock.iterate()).unwrap();
        assert_eq!(clock.iterations.get(), 4);
        // The time of the warm-up is in no sample.
        assert_eq!(times.lowest, Tenths(20_000));
        assert_eq!(times.median, Tenths(40_000));
        assert_eq!(times.third_quartile, Tenths(90_000));
    }

    /// Work that writes down what is done with it.
    struct Told {
        clock: Rc<Clock>,
        log: Rc<RefCell<Vec<&'static str>>>,
        end: Result<(), String>,
    }

    impl Work for Told {
        fn iterate(&mut self) {
            self.clock.iterate();
            self.log.borrow_mut().push("iterate");
        }

        fn close(self: Box<Self>) -> Result<(), String> {
            self.log.borrow_mut().push("close");
            self.end
        }
    }

    fn measured(end: Result<(), String>) -> (Result<Record, String>, Vec<&'static str>) {
        let clock = Clock::new(&[1_000]);
        let log = Rc::new(RefCell::new(Vec::new()));
        let benchmark = Benchmark {
            name: "stage/input".into(),
            prepare: Box::new({
                let (clock, log) = (Rc::clone(&clock), Rc::clone(&log));
                move || {
                    log.borrow_mut().push("prepare");
                    Ok(Prepared {
                        input: Fingerprint::of(["ab"]),
                        counts: vec![("tokens", 3)],
                        work: Box::new(Told {
                            clock: Rc::clone(&clock),
                            log: Rc::clone(&log),
                            end: end.clone(),
                        }),
                    })
                }
            }),
        };
        let record = measure(&benchmark, PLAN, || clock.now.get());
        drop(benchmark);
        (record, log.take())
    }

    #[test]
    fn a_benchmark_is_closed_after_its_last_sample() {
        let (record, log) = measured(Ok(()));
        let iterations = ["iterate"; 5];
        assert_eq!(log.first(), Some(&"prepare"));
        assert_eq!(log[1..6], iterations);
        assert_eq!(log[6..], ["close"]);
        let record = record.unwrap();
        assert_eq!(record.name, "stage/input");
        assert_eq!(record.input, Fingerprint::of(["ab"]));
        let counts = record.counts.iter().map(|(name, _)| name.as_str());
        assert_eq!(
            counts.collect::<Vec<_>>(),
            ["tokens", "allocations", "allocated-bytes", "peak-bytes"]
        );
    }

    #[test]
    fn a_benchmark_that_does_not_end_as_it_should_has_no_record() {
        let (record, _) = measured(Err("the server is still there".into()));
        assert_eq!(
            record.unwrap_err(),
            "stage/input: the server is still there"
        );
    }

    /// A process that is told by a clock alone. What is done around it takes time too.
    struct Process {
        clock: Rc<Clock>,
        log: Rc<RefCell<Vec<&'static str>>>,
        /// How many end as they should.
        good: usize,
    }

    impl Process {
        fn log(&self, what: &'static str) {
            self.log.borrow_mut().push(what);
        }

        fn pass_time(&self) {
            let now = self.clock.now.get();
            self.clock.now.set(now + Duration::from_secs(1));
        }
    }

    impl Work for Process {
        fn iterate(&mut self) {
            self.clock.iterate();
            self.log("run");
        }

        fn is_a_process(&self) -> bool {
            true
        }

        fn make_ready(&mut self) -> Result<(), String> {
            self.pass_time();
            self.log("ready");
            Ok(())
        }

        fn check(&mut self) -> Result<(), String> {
            self.pass_time();
            self.log("check");
            let is_good = self.clock.iterations.get() <= self.good;
            is_good.then_some(()).ok_or_else(|| "it failed".into())
        }
    }

    fn measured_process(good: usize) -> (Result<Record, String>, Vec<&'static str>) {
        let clock = Clock::new(&[60, 50, 7, 9, 8]);
        let log = Rc::new(RefCell::new(Vec::new()));
        let benchmark = Benchmark {
            name: "process/input".into(),
            prepare: Box::new({
                let (clock, log) = (Rc::clone(&clock), Rc::clone(&log));
                move || {
                    Ok(Prepared {
                        input: Fingerprint::of(["ab"]),
                        counts: vec![("threads", 1)],
                        work: Box::new(Process {
                            clock: Rc::clone(&clock),
                            log: Rc::clone(&log),
                            good,
                        }),
                    })
                }
            }),
        };
        let record = measure(&benchmark, PLAN, || clock.now.get());
        drop(benchmark);
        (record, log.take())
    }

    #[test]
    fn a_process_is_a_sample_and_what_is_around_it_is_not_timed() {
        let (record, log) = measured_process(5);
        let record = record.unwrap();
        // Two processes warm up, and three are samples though each is shorter than one should be.
        assert_eq!(log, ["ready", "run", "check"].repeat(5));
        assert_eq!((record.times.samples, record.times.median), (3, Tenths(80)));
        assert_eq!(record.times.lowest, Tenths(70));
        assert_eq!(record.counts, [("threads".to_owned(), 1)]);
    }

    #[test]
    fn a_process_that_fails_ends_the_benchmark() {
        for good in [0, 3] {
            let (record, log) = measured_process(good);
            assert_eq!(record.unwrap_err(), "process/input: it failed");
            assert_eq!(log.len(), 3 * (good + 1));
        }
    }

    #[test]
    fn a_build_with_debug_assertions_is_refused() {
        check_build(true).unwrap_err();
        check_build(false).unwrap();
    }
}
