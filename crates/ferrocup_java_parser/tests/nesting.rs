//! The limit on nesting, for each construct that nests, and long code that is not nested. All of it
//! is parsed on a thread with exactly the stack that the crate asks for.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose texts can always be parsed"
)]

use std::sync::Arc;
use std::thread;

use ferrocup_java_parser::{NESTING_LIMIT, Parsed, STACK_SIZE, SyntaxErrorKind, parse};
use ferrocup_java_syntax::{WalkEvent, check};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

/// Runs a test on a thread with the stack that the crate asks for.
fn on_a_large_stack(test: impl FnOnce() + Send + 'static) {
    let thread = thread::Builder::new().stack_size(STACK_SIZE);
    thread.spawn(test).unwrap().join().unwrap();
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

/// Code that nests: what is before it, what opens a level, what is inside, what closes a level, and
/// what is after it.
const NESTED: &[[&str; 5]] = &[
    ["@A", "(@A", "", ")", " package a;"],
    ["@A(b = ", "{", "", "}", ") package a;"],
    ["", "class A { ", "", "}", ""],
    ["", "enum A { B { ", "", "} }", ""],
    ["class A extends B", "<C", "", ">", " {}"],
    ["class A { int[] a = ", "{", "", "}", "; }"],
];

#[test]
fn code_is_read_to_the_limit_and_no_deeper() {
    on_a_large_stack(|| {
        for [before, open, inside, close, after] in NESTED {
            let nested = |levels: usize| {
                let (open, close) = (open.repeat(levels), close.repeat(levels));
                parsed(&format!("{before}{open}{inside}{close}{after}"))
            };
            // The last level of a tree is for an error node.
            let [once, again] = [5, 6].map(|levels| depth(&nested(levels)));
            let deepest = 5 + (NESTING_LIMIT - 1 - once) / (again - once);
            let right = nested(deepest);
            assert_eq!(right.errors, [], "{open} {deepest} times");
            assert!(depth(&right) < NESTING_LIMIT);

            let wrong = nested(deepest + 1);
            let kinds: Vec<_> = wrong.errors.iter().map(|error| error.kind).collect();
            assert_eq!(kinds, [SyntaxErrorKind::TooDeep], "{open} one more time");
            assert!(depth(&wrong) <= NESTING_LIMIT);
        }
    });
}

#[test]
fn long_code_is_not_deep() {
    on_a_large_stack(|| {
        for [before, repeated, after] in [
            ["package a", ".a", ";"],
            ["", "import a.b;", ""],
            ["", "@A ", "package a;"],
            ["@A(b", ", b", ") package a;"],
            ["@A({b", ", b", "}) package a;"],
            ["", "class A {} ", ""],
            ["class A { ", "class B {} ;", "}"],
            ["public ", "@A ", "class A {}"],
            ["class A<T", ", T", "> {}"],
            ["class A<T extends B", " & B", "> {}"],
            ["class A implements B", ", B", " {}"],
            ["class A extends B", ".B<C>", " {}"],
            ["class A extends B", " @C []", " {}"],
            ["sealed class A permits B", ", B", " {}"],
            ["enum A { B", ", B(1)", "}"],
            ["enum A { B(1", ", 1", ") }"],
            ["record A(int b", ", int b", ") {}"],
            ["class A { ", "int a; {} void b() {} ", "}"],
            ["class A { int a", ", b = 1", "; }"],
            ["class A { int a", " @B []", "; }"],
            ["class A { int[] a = {1", ", 1", "}; }"],
            ["class A { void a(int b", ", int b", ") {} }"],
            ["class A { void a(A b", ".b", ".this) {} }"],
            ["class A { void a() throws B", ", B", " {} }"],
        ] {
            let of = |count: usize| parsed(&format!("{before}{}{after}", repeated.repeat(count)));
            let long = of(100_000);
            assert_eq!(long.errors, [], "{repeated}");
            assert_eq!(depth(&long), depth(&of(2)), "{repeated}");
        }
    });
}
