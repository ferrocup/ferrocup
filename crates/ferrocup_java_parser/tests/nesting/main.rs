//! The limit on nesting, for each construct that nests, and long code that is not nested. What nests
//! is parsed on a thread with exactly the stack that the crate asks for.
#![expect(
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test stops at the first thing that is wrong"
)]
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::print_stdout,
    reason = "a test reads the corpus, starts itself again, and says what it measured"
)]

mod code;
mod corpus;
mod stack;

use std::sync::Arc;
use std::thread;

use ferrocup_java_parser::{NESTING_LIMIT, Parsed, STACK_SIZE, SyntaxErrorKind, parse};
use ferrocup_java_syntax::{WalkEvent, check};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

use code::{LONG, NESTED};

/// Runs a test of each case on a thread of its own, with the stack that the crate asks for.
fn on_large_stacks<T: Sync>(cases: &'static [T], test: fn(&T)) {
    on_stacks(STACK_SIZE, cases, test);
}

fn on_stacks<T: Sync>(size: usize, cases: &'static [T], test: fn(&T)) {
    let started = cases.iter().map(|case| {
        let thread = thread::Builder::new().stack_size(size);
        thread.spawn(move || test(case)).unwrap()
    });
    for thread in started.collect::<Vec<_>>() {
        thread.join().unwrap();
    }
}

fn parsed(text: &str) -> Parsed {
    let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
    let parsed = parse(&text, JavaVersion::NEWEST).unwrap();
    assert_eq!(check(&parsed.tree), Ok(()));
    parsed
}

/// How many levels a tree has.
fn depth(parsed: &Parsed) -> usize {
    let mut depth = 0;
    let mut deepest = 0;
    for event in parsed.tree.root().walk() {
        match event {
            WalkEvent::Enter(_) => depth += 1,
            WalkEvent::Leave(_) => depth -= 1,
        }
        deepest = deepest.max(depth);
    }
    deepest
}

fn nested([before, open, inside, close, after]: &[&str; 5], levels: usize) -> String {
    let (open, close) = (open.repeat(levels), close.repeat(levels));
    format!("{before}{open}{inside}{close}{after}")
}

/// How many levels of the code fit under the limit. The last level of a tree is for an error node.
fn deepest(case: &[&str; 5]) -> usize {
    let [once, again] = [5, 6].map(|levels| depth(&parsed(&nested(case, levels))));
    5 + (NESTING_LIMIT - 1 - once) / (again - once)
}

#[test]
fn code_is_read_to_the_limit_and_no_deeper() {
    on_large_stacks(NESTED, |case| {
        let [_, open, ..] = case;
        let deepest = deepest(case);
        let right = parsed(&nested(case, deepest));
        assert_eq!(right.errors, [], "{open} {deepest} times");
        assert!(depth(&right) < NESTING_LIMIT);

        let wrong = parsed(&nested(case, deepest + 1));
        let kinds: Vec<_> = wrong.errors.iter().map(|error| error.kind).collect();
        assert_eq!(kinds, [SyntaxErrorKind::TooDeep], "{open} one more time");
        assert!(depth(&wrong) <= NESTING_LIMIT);
    });
}

/// The stack has 26 bytes for each time the code is repeated, so a function that called itself for each
/// would overflow it.
#[test]
fn long_code_is_not_deep() {
    on_stacks(256 * 1024, LONG, |[before, repeated, after]| {
        let of = |count: usize| parsed(&format!("{before}{}{after}", repeated.repeat(count)));
        let long = of(10_000);
        assert_eq!(long.errors, [], "{repeated}");
        assert_eq!(depth(&long), depth(&of(2)), "{repeated}");
    });
}
