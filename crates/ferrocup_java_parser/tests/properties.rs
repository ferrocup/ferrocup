//! What the parser promises of any text, and how much it looks at.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose texts can always be parsed"
)]

use std::sync::Arc;
use std::thread;

use ferrocup_java_lexer::{LexErrorKind, Token, lex};
use ferrocup_java_parser::{
    Construct, NESTING_LIMIT, Parsed, STACK_SIZE, SyntaxError, SyntaxErrorKind, parse,
};
use ferrocup_java_syntax::{WalkEvent, check, doc_comment, doc_comments};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;
use proptest::prelude::*;
use proptest::sample::select;

const PIECES: &[&str] = &[
    "package",
    "import",
    "static",
    "module",
    "class",
    "interface",
    "enum",
    "record",
    "@interface",
    "implements",
    "permits",
    "sealed",
    "non-sealed",
    "public",
    "final",
    "...",
    "&",
    "class A {",
    "interface A {",
    "void",
    "this",
    "throws",
    "default",
    "private",
    "A(",
    "a()",
    "enum A {",
    "record A(",
    "{ if (a)",
    "else",
    "for (",
    "switch (a) {",
    "case",
    "->",
    "(a) ->",
    "::",
    ":",
    "try",
    "catch (",
    "finally",
    "do",
    "while (a)",
    "yield",
    "var",
    "return",
    "synchronized",
    "abstract",
    "(a)",
    "+",
    "- 2147483648",
    "++",
    ">=",
    "?",
    "instanceof",
    "case A a when",
    "module a {",
    "open",
    "requires transitive",
    "exports a to",
    "provides a with",
    "uses",
    "case A(B b)",
    "null",
    "default",
    "when",
    "instanceof A(",
    "new",
    "this",
    "super",
    ".class",
    "[1]",
    "<>",
    "&",
    "a",
    "b",
    "_",
    "@",
    "@A",
    ",",
    "=",
    "<",
    ">",
    "?",
    "extends",
    "int",
    "null",
    ".",
    ";",
    "*",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "+",
    "1",
    "'a'",
    "\"b\"",
    "\"\"\"\nc\"\"\"",
    "\"\\s\"",
    " ",
    "\n",
    "/**/",
    "// d\n",
    "/** e */",
    "/// f\n",
    "/*",
    "#",
    "''",
    "\u{1A}",
];

fn version() -> impl Strategy<Value = JavaVersion> {
    select(JavaVersion::all().collect::<Vec<_>>())
}

/// Pieces of Java, most of them with a space between, or any characters.
fn text() -> impl Strategy<Value = SourceText> {
    let piece = (select(PIECES), prop_oneof![4 => Just(" "), 1 => Just("")]);
    prop_oneof![
        4 => prop::collection::vec(piece, 0..40)
            .prop_map(|pieces| pieces.into_iter().flat_map(|(piece, space)| [piece, space]).collect()),
        1 => prop::collection::vec(any::<char>(), 0..40).prop_map(String::from_iter),
    ]
    .prop_filter_map("a byte-order mark is refused", |text| {
        SourceText::from_string(text).ok()
    })
}

/// How often a construct is reported as newer than the file's version.
fn count(errors: &[SyntaxError], reported: Construct) -> usize {
    let is_it = |error: &&SyntaxError| matches!(error.kind, SyntaxErrorKind::NeedsVersion { construct, .. } if construct == reported);
    errors.iter().filter(is_it).count()
}

proptest! {
    #[test]
    fn any_text_gives_a_tree_that_keeps_every_promise(text in text(), version in version()) {
        let text = Arc::new(text);
        let parsed = parse(&text, version);
        prop_assert!(parsed.is_ok(), "{:?}", parsed);
        let Parsed { tree, errors, .. } = parsed.unwrap();
        prop_assert_eq!(check(&tree), Ok(()));
        prop_assert_eq!(tree.text().as_str(), text.as_str());

        let lexed = lex(&text, version);
        let tokens = tree.tokens().map(|token| Token {
            kind: token.lexer_kind(),
            range: token.range(),
        });
        prop_assert!(tokens.eq(lexed.tokens));

        let mut depth = 0;
        for event in tree.root().walk() {
            match event {
                WalkEvent::Enter(_) => depth += 1,
                WalkEvent::Leave(_) => depth -= 1,
            }
            prop_assert!(depth <= NESTING_LIMIT);
        }

        let comments = doc_comments(&tree);
        prop_assert!(comments.is_sorted_by_key(|comment| comment.first()));
        for node in tree.nodes() {
            if let Some(comment) = doc_comment(node.id(), &tree) {
                prop_assert!(comment.last() < node.first_token().id());
                prop_assert!(comments.contains(&comment));
            }
        }

        prop_assert!(errors.is_sorted_by_key(|error| error.range.start()));
        for error in &errors {
            prop_assert!(text.as_str().get(error.range.to_usize()).is_some());
        }
        // A tree with a mark comes with an error, and no error of the lexer is lost.
        prop_assert!(!tree.has_errors() || !errors.is_empty());
        for error in lexed.errors {
            if let LexErrorKind::NeedsVersion { construct, .. } = error.kind {
                let construct = Construct::from(construct);
                prop_assert_eq!(count(&errors, construct), 1);
            } else {
                let kind = SyntaxErrorKind::Lex(error.kind);
                let expected = SyntaxError { range: error.range, kind };
                prop_assert!(errors.contains(&expected));
            }
        }
        for &construct in Construct::ALL {
            prop_assert!(count(&errors, construct) <= 1);
        }
    }
}

/// How often the parser looks at a token of a text.
fn looks(text: &str) -> u64 {
    let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
    parse(&text, JavaVersion::NEWEST).unwrap().looks
}

/// Code that is repeated, and what is before and after it.
type Repeated = [(&'static str, &'static str, &'static str)];

const DECLARATIONS: &Repeated = &[
    ("", "import a.b;", ""),
    ("", "import a;", ""),
    ("", ";", ""),
    ("", ";", "import a.b;"),
    ("import a", ".a", ";"),
    ("import a", ".", ";"),
    ("import a", " a", ";"),
    ("", "import", ""),
    ("", "package a;", ""),
    ("", "a", ""),
    ("", "(", ""),
    ("", ")", ""),
    ("", "([", ""),
    ("", "()", ""),
    ("", "(;", ""),
    ("((((", ")]", ""),
    ("", "import a.*(", ""),
    ("", "@A", "package a;"),
    ("", "@A", ""),
    ("", "@A(b)", "package a;"),
    ("", "@A(", "package a;"),
    ("@A(", "b,", "c) package a;"),
    ("@A(", "b = c,", "c) package a;"),
    ("@A({", "{", "}) package a;"),
    ("@A({", "b c", "}) package a;"),
    ("@A(", ",", ") package a;"),
    ("", "class A {", ""),
    ("", "class A", ""),
    ("", "class A }", ""),
    ("", "class A {}", ""),
    ("", "@A", "class A {}"),
    ("", "@A sealed", "class A {}"),
    ("", "sealed", ""),
    ("", "sealed @A", ""),
    ("", "non-sealed @A", "class A {}"),
    ("", "record", ""),
    ("", "record A(", ""),
    ("class A extends B", "<C", ""),
    ("class A extends", "B<", "> {}"),
    ("class A extends B", "@C", "[] {}"),
    ("class A extends B", "@C []", "{}"),
    ("class A<", "T extends", "> {}"),
    ("class A<", "<", "> {}"),
    ("class A {", "@B", "}"),
    ("class A {", "+", "}"),
    ("class A {", "+ class", "}"),
    ("enum A {", "@B", "}"),
    ("enum A {", "B {", ""),
    ("enum A {", "B(", ""),
    ("enum A {", "B C", "}"),
    ("enum A {", ",", "}"),
    ("record A(", "@B", ") {}"),
    ("record A(int", "@B", "... b) {}"),
    ("record A(", "int", ") {}"),
    ("class A {", "int a;", "}"),
    ("class A {", "int a", "}"),
    ("class A {", "int a() {", ""),
    ("class A {", "record a(", ""),
    ("class A {", "record a() {}", "}"),
    ("class A {", "{", ""),
    ("class A {", "a(", ""),
    ("class A { int a", ", b", "; }"),
    ("class A { int a", "@B", "; }"),
    ("class A { int a = {", "{", ""),
    ("class A { void a(", "A b", ") {} }"),
    ("class A { void a(A", "b.", "this) {} }"),
    ("class A { void a(", "A b.c,", "A d) {} }"),
    ("class A { void a(A", "this.", "b) {} }"),
    ("class A { void a() throws", "B.", "C {} }"),
    ("class A { void a() throws", "B,", "C {} }"),
    ("class A {", "yield @B", "[] a; }"),
];

const STATEMENTS: &Repeated = &[
    ("class A { {", "a.", "a b; } }"),
    ("class A { {", "a.", "; } }"),
    ("class A { {", "a<", "; } }"),
    ("class A { {", "a<", "b> c; } }"),
    ("class A { {", "a<b>.", "c d; } }"),
    ("class A { {", "a<b> c;", "} }"),
    ("class A { {", "a", "} }"),
    ("class A { { a", "[]", "b; } }"),
    ("class A { { a", "@B", "[] b; } }"),
    ("class A { { a<", "@B(c<d)", "e> f; } }"),
    ("class A { {", "@B", "class C {} } }"),
    ("class A { {", "final", "int a; } }"),
    ("class A { {", "sealed", "} }"),
    ("class A { {", "record", "} }"),
    ("class A { {", "a:", "; } }"),
    ("class A { {", "if (a)", "; } }"),
    ("class A { { if (a) ;", "else if (a) ;", "} }"),
    ("class A { {", "else", "} }"),
    ("class A { {", "for (", "} }"),
    ("class A { {", "try (", "} }"),
    ("class A { {", "switch (a) { case a:", "} }"),
    ("class A { { switch (a) { case a", ", a", ": } } }"),
    ("class A { { switch (a) {", "case a: b c;", "} } }"),
    ("class A { { switch (a) {", "case a -> {}", "} } }"),
    ("class A { { switch (a) {", "a", "} } }"),
    ("class A { { try {}", "catch (A | B c) {}", "} }"),
    ("class A { { try (a", "; a", ") {} } }"),
    ("class A { {", "yield", "} }"),
    ("class A { {", "do", "} }"),
    ("class A { {", "public int a;", "} }"),
    ("class A { {", "public int a;", ""),
    ("class A { {", "@B", ""),
    ("class A { {", "@B(c)", "d; }"),
    ("class A { {", "synchronized", ""),
    ("class A { {", "synchronized default", ""),
    ("class A { {", "a.", "b; }"),
    ("class A { {", "a b(c);", ""),
    ("class A { {", "a b(c) {", ""),
    ("class A { {", "void a() {", ""),
    ("class A { {", "switch (a) { case b: {", ""),
    ("class A { {", "a(b -> {", ") } }"),
    ("class A { {", "a(b;", "} }"),
    ("class A { {", "a[b;", "} }"),
    ("class A { {", ")", "} }"),
];

const EXPRESSIONS: &Repeated = &[
    ("class A { int a = ", "(", "a; }"),
    ("class A { int a = ", "(a", "; }"),
    ("class A { int a = ", "(a &", "; }"),
    ("class A { int a = ", "(a & b", "; }"),
    ("class A { int a = (a", "& b", ") c; }"),
    ("class A { int a = ", "(a.b)", "c; }"),
    ("class A { int a = ", "(a<b>)", "c; }"),
    ("class A { int a = ", "(a<", "; }"),
    ("class A { int a = a", ".b", "; }"),
    ("class A { int a = a", ".b()", "; }"),
    ("class A { int a = a", ".<B>b", "; }"),
    ("class A { int a = a", ".", "; }"),
    ("class A { int a = ", "a.b[", "; }"),
    ("class A { int a = ", "a.b(", "; }"),
    ("class A { int a = a", "[1]", "; }"),
    ("class A { int a = a", "[]", ".class; }"),
    ("class A { int a = a", "[]", "; }"),
    ("class A { int a = int", "[]", ".class; }"),
    ("class A { int a = ", "int[] ", "; }"),
    ("class A { int a = a", ".@B b", "; }"),
    ("class A { int a = a", "@B []", ".class; }"),
    ("class A { int a = a", " + b", "; }"),
    ("class A { int a = a", " < b", "; }"),
    ("class A { int a = a", " > b", "; }"),
    ("class A { int a = a", " >> b", "; }"),
    ("class A { int a = a", ">", "; }"),
    ("class A { int a = a", " instanceof B", "; }"),
    ("class A { int a = a", " || b && c | d ^ e & f", "; }"),
    ("class A { int a = ", "a = ", "b; }"),
    ("class A { int a = ", "a ? ", "b; }"),
    ("class A { int a = ", "a ? b : ", "c; }"),
    ("class A { int a = ", "- ", "b; }"),
    ("class A { int a = ", "new ", "; }"),
    ("class A { int a = ", "new A(", "; }"),
    ("class A { int a = ", "new A<", "; }"),
    ("class A { int a = ", "new <A>", "; }"),
    ("class A { int a = ", "new A() {", "; }"),
    ("class A { int a = new int", "[1]", "; }"),
    ("class A { int a = new int", "[]", "; }"),
    ("class A { int a = new int", "@B", "; }"),
    ("class A { int a = new int[] ", "{", "; }"),
    ("class A { int a = ", "super.", "; }"),
    ("class A { int a = ", "a.this.", "; }"),
    ("class A { int a = ", "b -> ", "; }"),
    ("class A { int a = ", "(b) -> ", "; }"),
    ("class A { int a = ", "(b, c) -> ", "d; }"),
    ("class A { int a = ", "(b -> ", "; }"),
    ("class A { int a = ", "(b(c) -> ", "; }"),
    ("class A { int a = (", "b, ", "c) -> d; }"),
    ("class A { int a = (", "int b, ", "c) -> d; }"),
    ("class A { int a = (", "b.", "c) -> d; }"),
    ("class A { int a = (", "@B ", "c) -> d; }"),
    ("class A { int a = b", "::c", "; }"),
    ("class A { int a = b", "::", "; }"),
    ("class A { int a = ", "b<c>::", "; }"),
    ("class A { int a = ", "b<c>.", "d::e; }"),
    ("class A { int a = ", "b<c>.", "d; }"),
    ("class A { int a = ", "b<", "c; }"),
    ("class A { int a = int", "[]", "::new; }"),
    ("class A { int a = ", "int[]::", "; }"),
    ("class A { int a = ", "@B ", "c::d; }"),
    ("class A { int a = ", "@B ", "c; }"),
    ("class A { int a = @B c", ".c", "; }"),
    ("class A { int a = ", "@B c() + ", "d; }"),
    ("class A { int a = ", "switch (", "; }"),
    ("class A { int a = ", "switch (b) { default -> ", "; }"),
    ("class A { int a = switch (b) {", "case c -> d; ", "}; }"),
    (
        "class A { { switch (a) { case ",
        "(b) + ",
        "c -> d(); } } }",
    ),
    ("class A { { switch (a) { case ", "(", "b -> d(); } } }"),
    ("class A { { switch (a) { case ", "(b, c) ", "-> d(); } } }"),
    ("class A { { switch (a) { case ", "() -> ", "-> d(); } } }"),
    ("class A { { ", "yield (a) -> ", "b; } }"),
    ("class A { int a = b instanceof ", "C(", "; }"),
    ("class A { int a = b instanceof C(", "D d, ", "_); }"),
    ("class A { int a = b instanceof C(", "D ", "_); }"),
    ("class A { int a = b instanceof ", "@C ", "D d; }"),
    ("class A { int a = b instanceof ", "@C D<", "d; }"),
    ("class A { int a = b", " instanceof C c", "; }"),
    ("class A { { switch (a) { case ", "B(", ": } } }"),
    ("class A { { switch (a) { case ", "B < c, ", "d: } } }"),
    ("class A { { switch (a) { case ", "B(c), ", "d: } } }"),
    ("class A { { switch (a) { ", "case B(", "} } }"),
    ("class A { { switch (a) { ", "case B(C(D d)): ", "} } }"),
    (
        "class A { { switch (a) { ",
        "case B<C> d when e -> f(); ",
        "} } }",
    ),
    ("class A { { switch (a) { case ", "B<", "c: } } }"),
    ("class A { { switch (a) { case ", "B < c & ", "d > e: } } }"),
    ("class A { { switch (a) { case ", "B<c & d> e, ", "f: } } }"),
    ("class A { { switch (a) { case B b", ", C c", ": } } }"),
    ("class A { { switch (a) { case null", ", default", ": } } }"),
    ("class A { { switch (a) { case ", "@B ", "C c: } } }"),
    ("class A { { switch (a) { case B b", " when c", ": } } }"),
    ("module a { ", "requires b; ", "}"),
    ("", "int a() { } ", ""),
    ("", "int a; ", ""),
    ("", "A<", "b;"),
    ("", "@A ", "int b;"),
    ("", "a() ", ""),
    ("", "a.@b ", "c;"),
    ("", "a.@b ", ""),
    ("", "a @b [] ", ""),
    ("class A { ", "a.@b ", "c; }"),
    ("class A { { ", "a.@b ", "c; } }"),
    ("module a { requires ", "transitive ", "b; }"),
    ("module a { exports b to c", ", d", "; }"),
    ("module a { provides b with c", ", d", "; }"),
    ("module a", ".b", " { }"),
    ("class A { } ", "module a { } ", ""),
    ("", "open module ", "a { }"),
    ("", "module a.", "b { }"),
    ("class A { { ", "yield (", "} }"),
    ("class A { { yield (a", ", a", ") ; } }"),
    ("class A { { ", "yield (a, b); ", "} }"),
    ("class A { { a", "++", "; } }"),
    ("class A { { ", "a.b(); ", "} }"),
    ("class A { A() { ", "this(); ", "} }"),
];

#[test]
fn twice_the_code_takes_twice_the_looks() {
    let families = DECLARATIONS.iter().chain(STATEMENTS).chain(EXPRESSIONS);
    let started = families.map(|(before, repeated, after)| {
        let test = move || {
            let of = |count: usize| {
                let repeated = format!(" {repeated}").repeat(count);
                looks(&format!("{before}{repeated}{after}"))
            };
            let (once, twice) = (of(2_000), of(4_000));
            assert!(2 * twice < 5 * once, "{repeated:?}: {once} and {twice}");
        };
        // Some of them nest up to the limit.
        let thread = thread::Builder::new().stack_size(STACK_SIZE);
        thread.spawn(test).unwrap()
    });
    for thread in started.collect::<Vec<_>>() {
        thread.join().unwrap();
    }
}

/// Each block that a lost `}` left open asks whether a member is next, and all of them get one answer.
#[test]
fn open_blocks_look_at_the_member_after_them_once() {
    let text = format!(
        "class A {{ {}{}public int a;",
        "{ ".repeat(900),
        "@B ".repeat(2_000)
    );
    let thread = thread::Builder::new().stack_size(STACK_SIZE);
    let thread = thread.spawn(move || looks(&text));
    let looks = thread.unwrap().join().unwrap();
    assert!(looks < 200_000, "{looks}");
}
