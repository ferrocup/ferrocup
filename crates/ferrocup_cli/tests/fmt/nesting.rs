//! Input that nests as deep as the parser follows it, and one level deeper.
//!
//! The rule of `docs/architecture.md` is that every thread which parses or formats is started with one
//! stack size. A thread with a smaller stack overflows on these inputs, and that ends `ferr`.

use std::sync::Arc;
use std::thread;

use ferrocup_java_parser::{NESTING_LIMIT, STACK_SIZE, parse};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

use crate::project::Project;
use crate::stdin;

/// What is before the nested code, what opens a level, what closes one, and what is after it.
const NESTED: [[&str; 4]; 3] = [
    ["class A { int a = ", "(", ")", "; }"],
    ["class A { { ", "class B { { ", "} }", " } }"],
    ["class A { { ", "switch (a) { case b -> { ", "} }", " } }"],
];

fn nested([before, open, close, after]: [&str; 4], levels: usize) -> String {
    let inside = if open == "(" { "b" } else { "" };
    let (open, close) = (open.repeat(levels), close.repeat(levels));
    format!("{before}{open}{inside}{close}{after}\r\n")
}

/// The most levels of `code` that the parser follows.
fn deepest(code: [&'static str; 4]) -> usize {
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

#[test]
fn code_is_formatted_at_the_limit_of_nesting_and_reported_past_it() {
    for code in NESTED {
        let levels = deepest(code);
        assert!(levels > 100);
        let (right, wrong) = (nested(code, levels), nested(code, levels + 1));
        // How such code is laid out is for the tests of the formatter. Nothing of it may be lost, and
        // the line endings show that it was formatted.
        let is_formatted = |result: &str| {
            let words = |text: &str| text.replace(char::is_whitespace, "");
            assert_eq!(words(result), words(&right));
            assert!(result.ends_with('\n') && !result.contains('\r'));
        };
        let check = |project: &Project, arguments: &[&str]| {
            let ran = project.run(arguments);
            assert_eq!(ran.exit, 3, "{}", ran.stderr);
            assert_eq!(ran.stderr.matches("error: ").count(), 1, "{}", ran.stderr);
            assert!(ran.stderr.starts_with("Wrong.java:1:"), "{}", ran.stderr);
            assert!(ran.stderr.contains("nested too deeply"), "{}", ran.stderr);
            is_formatted(&project.text("Right.java"));
            assert_eq!(project.text("Wrong.java"), wrong);
        };
        let files = [("Right.java", right.as_str()), ("Wrong.java", &wrong)];
        check(&Project::new(&files), &[]);
        check(&Project::new(&files), &["Right.java", "Wrong.java"]);

        let project = Project::new(&[]);
        let arguments = ["--stdin-filepath", "A.java"];
        let output = stdin::run(&project, &arguments, right.as_bytes());
        assert_eq!(output.status.code(), Some(0));
        is_formatted(&String::from_utf8(output.stdout).unwrap());
        let output = stdin::run(&project, &arguments, wrong.as_bytes());
        assert_eq!((output.status.code(), output.stdout), (Some(3), Vec::new()));
    }
}

/// New braces can nest a file deeper than the parser follows it. The maintainer decided that it is
/// written all the same, and the next run then reports it and leaves it as it is.
#[test]
fn braces_are_added_also_where_they_pass_the_limit_of_nesting() {
    let code = ["class A { { ", "if (a) ", "", "b(); } }"];
    let text = nested(code, deepest(code));
    let project = Project::new(&[("A.java", text.as_str())]);
    let ran = project.run(&[]);
    assert_eq!(ran.exit, 0, "{}", ran.stderr);
    let result = project.text("A.java");
    let words = |text: &str| text.replace(char::is_whitespace, "");
    let braces = |text: &str| words(text).replace(['{', '}'], "");
    assert_eq!(braces(&result), braces(&text));
    assert_eq!(
        words(&result).matches("if(a){").count(),
        words(&text).matches("if(a)").count()
    );

    let ran = project.run(&[]);
    assert_eq!(ran.exit, 3, "{}", ran.stderr);
    assert!(ran.stderr.contains("nested too deeply"), "{}", ran.stderr);
    assert_eq!(project.text("A.java"), result);
}
