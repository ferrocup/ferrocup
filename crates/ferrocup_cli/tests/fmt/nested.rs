//! Code that nests as deep as the parser follows it. The tests of `ferr lsp` include this file too.

use std::sync::Arc;
use std::thread;

use ferrocup_java_parser::{NESTING_LIMIT, STACK_SIZE, parse};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

/// What is before the nested code, what opens a level, what closes one, and what is after it.
pub(crate) const NESTED: [[&str; 4]; 3] = [
    ["class A { int a = ", "(", ")", "; }"],
    ["class A { { ", "class B { { ", "} }", " } }"],
    ["class A { { ", "switch (a) { case b -> { ", "} }", " } }"],
];

/// Code with this many levels, on one line that ends as the style does not end one.
pub(crate) fn nested([before, open, close, after]: [&str; 4], levels: usize) -> String {
    let inside = if open == "(" { "b" } else { "" };
    let (open, close) = (open.repeat(levels), close.repeat(levels));
    format!("{before}{open}{inside}{close}{after}\r\n")
}

/// The most levels of `code` that the parser follows.
pub(crate) fn deepest(code: [&'static str; 4]) -> usize {
    let is_followed = move |levels: &usize| {
        let text = SourceText::from_string(nested(code, *levels)).unwrap();
        let parsed = parse(&Arc::new(text), JavaVersion::NEWEST).unwrap();
        parsed.errors.is_empty()
    };
    let thread = thread::Builder::new().stack_size(STACK_SIZE);
    // Each level is one of the tree or more, so the limit is past the most.
    let levels: Vec<_> = (1..=NESTING_LIMIT).collect();
    let deepest = thread.spawn(move || levels.partition_point(is_followed));
    deepest.unwrap().join().unwrap()
}
