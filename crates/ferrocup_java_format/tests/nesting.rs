//! Input that nests to the limit of the parser, and long code that is not nested. What nests is formatted
//! on a thread with exactly the stack that the parser asks for.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose texts can always be parsed"
)]

use std::sync::Arc;
use std::thread;

use ferrocup_config::FormatterSettings;
use ferrocup_java_format::{format, print_tree};
use ferrocup_java_format_check::{Difference, kept};
use ferrocup_java_parser::{NESTING_LIMIT, Parsed, STACK_SIZE, SyntaxErrorKind, parse};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

// The tests of the parser have the code.
#[path = "../../ferrocup_java_parser/tests/nesting/code.rs"]
mod code;

use code::{LONG, NESTED};

/// Runs a test of each case on a thread of its own with a stack of `size` bytes.
fn on_stacks<T: Sync>(size: usize, cases: &'static [T], test: fn(&T)) {
    let started = cases.iter().map(|case| {
        let thread = thread::Builder::new().stack_size(size);
        thread.spawn(move || test(case)).unwrap()
    });
    for thread in started.collect::<Vec<_>>() {
        thread.join().unwrap();
    }
}

fn parsed(text: String) -> Parsed {
    let text = Arc::new(SourceText::from_string(text).unwrap());
    parse(&text, JavaVersion::NEWEST).unwrap()
}

/// Formats a file without an error, and checks that the result is the same program and stays as it is.
/// Gives whether the result can be read: new braces can nest it deeper than the limit.
fn is_read_once_formatted(file: &Parsed, settings: &FormatterSettings, name: &str) -> bool {
    assert_eq!(file.errors, [], "{name}");
    let printed = print_tree(&file.tree, settings).unwrap();
    let result = parsed(printed.text().to_owned());
    let same = kept(&file.tree, &result.tree, settings);
    if let [error] = result.errors.as_slice() {
        assert_eq!(error.kind, SyntaxErrorKind::TooDeep, "{name}");
        assert_eq!(same, Err(Difference::TooDeep), "{name}");
        return false;
    }
    assert_eq!(result.errors, [], "{name}");
    assert_eq!(same, Ok(()), "{name}");
    assert_eq!(format(&result.tree, settings), Ok(Vec::new()), "{name}");
    true
}

#[test]
fn code_is_formatted_to_the_limit_of_nesting() {
    on_stacks(
        STACK_SIZE,
        NESTED,
        |[before, open, inside, close, after]| {
            let nested = |levels: usize| {
                let (open, close) = (open.repeat(levels), close.repeat(levels));
                parsed(format!("{before}{open}{inside}{close}{after}"))
            };
            // Each level is one of the tree or more, so the limit is past the most.
            let levels: Vec<_> = (1..=NESTING_LIMIT).collect();
            let deepest = levels.partition_point(|levels| nested(*levels).errors.is_empty());
            let file = nested(deepest);
            let settings = FormatterSettings::default();
            let is_read = is_read_once_formatted(&file, &settings, open);
            // These get a block for each level.
            let gets_braces = ["if (a) ", "for (;;) ", "do "].contains(open);
            assert_eq!(is_read, !gets_braces, "{open}");
            let without_braces = FormatterSettings {
                add_braces: false,
                ..settings
            };
            assert!(is_read_once_formatted(&file, &without_braces, open));
        },
    );
}

/// The stack has 131 bytes or less for each time the code is repeated, so a function that called itself for
/// each would overflow it.
#[test]
fn long_code_is_formatted_on_a_small_stack() {
    on_stacks(256 * 1024, LONG, |[before, repeated, after]| {
        // Each `new` in a chain indents what is before it, as google-java-format does, so its result has
        // the square of the size.
        let count = if repeated.contains(".new ") {
            2_000
        } else {
            10_000
        };
        let file = parsed(format!("{before}{}{after}", repeated.repeat(count)));
        let settings = FormatterSettings::default();
        assert!(is_read_once_formatted(&file, &settings, repeated));
    });
}

/// Each level of a list is further in, so that the lines of a comment could grow with the square of its
/// length.
#[test]
fn a_documentation_comment_with_deep_lists_does_not_grow() {
    let wide = format!(
        "<ul><li class=\"{}\">{}",
        "b".repeat(5_000),
        "a ".repeat(2_500)
    );
    for text in [
        "<ul><li>".repeat(1_250),
        "<ul>".repeat(2_500),
        "<dl><dd>".repeat(1_250),
        wide,
    ] {
        let text = format!("/** a {text} */\nclass A {{}}\n");
        let length = text.len();
        let file = parsed(text);
        let printed = print_tree(&file.tree, &FormatterSettings::default()).unwrap();
        assert!(
            printed.text().len() < 2 * length,
            "{}",
            printed.text().len()
        );
        assert!(is_read_once_formatted(
            &file,
            &FormatterSettings::default(),
            "lists"
        ));
    }
}
