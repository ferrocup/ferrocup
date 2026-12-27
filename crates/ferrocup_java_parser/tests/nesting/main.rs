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
    clippy::print_stdout,
    reason = "a test reads the corpus, and says what it measured"
)]

mod corpus;
mod stack;

use std::sync::Arc;
use std::thread;

use ferrocup_java_parser::{NESTING_LIMIT, Parsed, STACK_SIZE, SyntaxErrorKind, parse};
use ferrocup_java_syntax::{WalkEvent, check};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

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

/// Code that nests: what is before it, what opens a level, what is inside, what closes a level, and
/// what is after it.
const NESTED: &[[&str; 5]] = &[
    ["@A", "(@A", "", ")", " package a;"],
    ["@A(b = ", "{", "", "}", ") package a;"],
    ["", "class A { ", "", "}", ""],
    ["", "enum A { B { ", "", "} }", ""],
    ["class A extends B", "<C", "", ">", " {}"],
    ["class A { int[] a = ", "{", "", "}", "; }"],
    ["class A { ", "{", "", "}", " }"],
    ["class A { { ", "if (a) ", ";", "", " } }"],
    ["class A { { ", "if (a) ; else { ", ";", "}", " } }"],
    ["class A { { ", "a: ", ";", "", " } }"],
    ["class A { { ", "for (;;) ", ";", "", " } }"],
    ["class A { { ", "do ", ";", " while (a);", " } }"],
    ["class A { { ", "try { ", "", "} catch (A a) {}", " } }"],
    ["class A { { ", "switch (a) { case b: ", "", "}", " } }"],
    [
        "class A { { ",
        "switch (a) { case b -> { ",
        "",
        "} }",
        " } }",
    ],
    ["class A { { ", "class B { { ", "", "} }", " } }"],
    ["class A { { ", "@B class B { { ", "", "} }", " } }"],
    ["class A { int a = ", "(", "b", ")", "; }"],
    ["class A { int a = ", "- ", "b", "", "; }"],
    ["class A { int a = ", "(A) ", "b", "", "; }"],
    ["class A { int a = ", "(A & B) ", "b", "", "; }"],
    ["class A { int a = ", "b(", "", ")", "; }"],
    ["class A { int a = ", "b.c(", "", ")", "; }"],
    ["class A { int a = ", "super.c(", "", ")", "; }"],
    ["class A { int a = ", "b[", "1", "]", "; }"],
    ["class A { int a = ", "b = ", "c", "", "; }"],
    ["class A { int a = ", "b ? c : ", "d", "", "; }"],
    ["class A { int a = ", "b ? ", "c", " : d", "; }"],
    ["class A { int a = ", "b + (", "c", ")", "; }"],
    ["class A { int a = ", "", "b", " instanceof B", "; }"],
    ["class A { int a = ", "new A(", "", ")", "; }"],
    ["class A { int a = ", "b.new A(", "", ")", "; }"],
    ["class A { int a = ", "new A[", "1", "]", "; }"],
    [
        "class A { int a = ",
        "new A() { int a = ",
        "1",
        "; }",
        "; }",
    ],
    ["class A { int a = new int[] ", "{", "", "}", "; }"],
    ["class A { int a = ", "b -> ", "c", "", "; }"],
    ["class A { int a = ", "(b) -> ", "c", "", "; }"],
    ["class A { int a = ", "b -> { a = ", "c", "; }", "; }"],
    ["class A { int a = ", "b(c -> ", "d", ")", "; }"],
    // The type of a method reference, which nests itself or is the innermost operand.
    ["class A { int a = ", "B<", "C", ">", "::d; }"],
    ["class A { int a = @B ", "C<", "D", ">", "::e; }"],
    ["class A { int a = ", "@B((", "c", ")) int[]::new", "; }"],
    ["class A { int a = ", "- ", "B<C>::d", "", "; }"],
    ["class A { int a = ", "- ", "int[]::new", "", "; }"],
    ["class A { int a = ", "- ", "@B C::d", "", "; }"],
    ["class A { int a = ", "(", "B<C>::d", ")", "; }"],
    ["class A { int a = ", "b -> ", "C<D>::e", "", "; }"],
    ["class A { int a = b instanceof ", "C(", "D d", ")", "; }"],
    [
        "class A { { switch (a) { case ",
        "B(",
        "C c",
        ")",
        ": } } }",
    ],
    ["class A { int a = ", "switch (", "b", ") { }", "; }"],
    [
        "class A { int a = ",
        "switch (b) { default -> ",
        "c",
        "; }",
        "; }",
    ],
    [
        "class A { { switch (a) { case ",
        "b(c -> ",
        "d",
        ")",
        ": } } }",
    ],
];

/// Code that is long and not nested: what is before it, what is repeated, and what is after it.
const LONG: &[[&str; 3]] = &[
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
    ["class A { { ", "a b; ; {} class C {}", " } }"],
    ["class A { { if (a) ;", " else if (a) ;", " } }"],
    ["class A { { switch (a) { ", "case a: b c; ", " } } }"],
    ["class A { { switch (a) { case a", ", a", " -> {} } } }"],
    ["class A { { try {} ", "catch (A | B c) {} ", " } }"],
    ["class A { { try (a", "; A b = c", ") {} } }"],
    ["class A { { int a", ", b = 1", "; } }"],
    ["class A { { a", ".b", " c; } }"],
    ["class A { int a = b", " + c", "; }"],
    ["class A { int a = b", " >> c", "; }"],
    ["class A { int a = b", ".c(d)", "; }"],
    ["class A { int a = b", "[1]", "; }"],
    ["class A { int a = b", ".c[1].new D()", "; }"],
    ["class A { int a = b", "++", "; }"],
    ["class A { int a = b(1", ", c", "); }"],
    ["class A { int a = new int[1]", "[1]", "; }"],
    ["class A { int a = int[]", "[]", ".class; }"],
    ["class A { int a = b", "::c", "; }"],
    ["class A { int a = b instanceof C(D d", ", E e", "); }"],
    ["class A { { switch (a) { case B b", ", C c", ": } } }"],
    ["class A { int a = b", "::<C>d.e", "; }"],
    ["class A { int a = (b", ", b", ") -> c; }"],
    ["class A { int a = (int b", ", int b", ") -> c; }"],
    ["class A { int a = B<C>", ".D<E>", "::new; }"],
    ["class A { int a = switch (b) { ", "case 1 -> c; ", "}; }"],
    ["class A { A() { this(); ", "a(); ", " } }"],
];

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
