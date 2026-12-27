//! Measures the stack that code at the limit uses, which `just parser-limits` runs. The default tests
//! skip it.
//!
//! An overflow ends the process, so each try is a process of its own: this test program, started again
//! with a variable that says what to try.

use std::process::{Command, Stdio};
use std::{env, thread};

use ferrocup_java_parser::{NESTING_LIMIT, STACK_SIZE};
use ferrocup_java_syntax::SyntaxNode;

use crate::{NESTED, deepest, nested, parsed};

/// What a process tries: the number of the construct, what it does, and the bytes of stack it has.
const TRY: &str = "FERROCUP_STACK_TRY";

/// The sizes that are tried are a multiple of this, which is a page of memory on some systems.
const STEP: usize = 16 * 1024;

/// The smallest size that is tried. A system may give a thread this much though it is asked for less.
const LEAST: usize = 128 * 1024;

/// What is done on the stack that is measured.
#[derive(Clone, Copy, PartialEq)]
enum Work {
    Parse,
    /// Walking a tree by recursion, as a reader of it may.
    Walk,
}

impl Work {
    fn name(self) -> &'static str {
        match self {
            Work::Parse => "parse",
            Work::Walk => "walk",
        }
    }
}

fn levels(node: SyntaxNode<'_>) -> usize {
    1 + node.children().map(levels).max().unwrap_or(0)
}

/// Runs something on a thread with this much stack, or with as much as a thread has when nobody asks.
fn on_a_stack<T: Send>(size: Option<usize>, run: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| {
        let mut thread = thread::Builder::new();
        if let Some(size) = size {
            thread = thread.stack_size(size);
        }
        thread.spawn_scoped(scope, run).unwrap().join().unwrap()
    })
}

/// Does what the variable says, in the process that was started for it.
fn try_it(what: &str) {
    let [case, work, size] = what.split(' ').collect::<Vec<_>>()[..] else {
        panic!("{what}");
    };
    let size = (size != "default").then(|| size.parse().unwrap());
    let large = Some(4 * STACK_SIZE);
    let case = &NESTED[case.parse::<usize>().unwrap()];
    let text = on_a_stack(large, || nested(case, deepest(case)));
    if work == Work::Parse.name() {
        assert_eq!(on_a_stack(size, || parsed(&text)).errors, []);
    } else {
        let tree = on_a_stack(large, || parsed(&text)).tree;
        let levels = on_a_stack(size, || levels(tree.root()));
        assert!(levels < NESTING_LIMIT);
    }
}

/// Whether the work on a construct ends on a thread with this much stack.
fn fits(case: usize, work: Work, size: Option<usize>) -> bool {
    let size = size.map_or("default".to_owned(), |size| size.to_string());
    let tried = Command::new(env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "stack::the_stack_is_twice_what_code_at_the_limit_uses",
        ])
        .env(TRY, format!("{case} {} {size}", work.name()))
        // It would change the size that a thread has when nobody asks.
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&tried.stderr);
    let overflowed = said.contains("has overflowed its stack");
    // A process that ends for another reason says nothing about the stack.
    assert!(
        tried.status.success() != overflowed,
        "{:?}: {said}",
        NESTED[case]
    );
    // A process that ran no test has not tried anything.
    let ran = String::from_utf8_lossy(&tried.stdout).contains("1 passed");
    assert!(overflowed || ran, "the test was not found");
    !overflowed
}

/// The smallest stack of those tried on which the work on a construct ends.
fn smallest(case: usize, work: Work) -> usize {
    let (mut too_small, mut enough) = (LEAST / STEP - 1, 4 * STACK_SIZE / STEP);
    assert!(fits(case, work, Some(enough * STEP)));
    while enough - too_small > 1 {
        let middle = usize::midpoint(too_small, enough);
        if fits(case, work, Some(middle * STEP)) {
            enough = middle;
        } else {
            too_small = middle;
        }
    }
    enough * STEP
}

#[test]
#[ignore = "starts more than a thousand processes"]
fn the_stack_is_twice_what_code_at_the_limit_uses() {
    if let Ok(what) = env::var(TRY) {
        try_it(&what);
        return;
    }
    let measure = |work| {
        let mut used: Vec<_> = thread::scope(|scope| {
            let started = (0..NESTED.len()).map(|case| scope.spawn(move || smallest(case, work)));
            let started = started.collect::<Vec<_>>().into_iter().enumerate();
            started
                .map(|(case, size)| (size.join().unwrap(), case))
                .collect()
        });
        used.sort_unstable_by(|one, other| other.cmp(one));
        used
    };
    println!(
        "{} on {}, {NESTING_LIMIT} levels",
        env::consts::OS,
        env::consts::ARCH
    );
    let mut most = 0;
    for work in [Work::Parse, Work::Walk] {
        let used = measure(work);
        for &(size, case) in used.iter().take(5) {
            let [before, open, inside, close, after] = NESTED[case];
            println!(
                "{}: {} KiB for {before}{open}{inside}{close}{after}",
                work.name(),
                size / 1024
            );
        }
        let (size, worst) = used[0];
        most = most.max(size);
        if work == Work::Parse {
            let fits = fits(worst, work, None);
            println!(
                "parse: the first of these {} a thread of the default size",
                if fits { "fits on" } else { "overflows" }
            );
        }
    }
    assert!(2 * most <= STACK_SIZE, "{most} bytes of {STACK_SIZE}");
}
