//! Formats documentation comments made of pieces that are put together at random.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose texts are in this file"
)]

use std::sync::Arc;

use ferrocup_config::FormatterSettings;
use ferrocup_java_format::format;
use ferrocup_java_format_check::kept;
use ferrocup_java_parser::parse;
use ferrocup_java_syntax::SyntaxTree;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, apply_edits};
use proptest::prelude::*;

/// What a comment is made of. A `§` is the start of a Unicode escape, which is built here so that no
/// tool translates it.
const PIECES: [&str; 138] = [
    "a",
    "bb",
    "ccc",
    "well-",
    "-",
    "*",
    "**",
    "/",
    "//",
    "@",
    "@@",
    "@*",
    "@/",
    "\\",
    "é",
    "😀",
    "@param",
    "@param b",
    "@param <T>",
    "@return",
    "@return c",
    "@throws A",
    "@throws",
    "@deprecated",
    "@deprecated d",
    "@deprecatedd",
    "@see A#b(int, C) d",
    "@see \"a  b\"",
    "@see <a href=\"b\">c</a>",
    "@see",
    "@serialField a B c",
    "@unknown  a",
    "@Override",
    "{@code a  b}",
    "{@code",
    "{@literal a <b>}",
    "{@link A#b(int, C)  d}",
    "{@link",
    "{@linkplain A b}",
    "{@value #A}",
    "{@value",
    "{@inheritDoc}",
    "{@index \"a  b\" c}",
    "{@index a",
    "{@summary a. b}",
    "{@return a  b}",
    "{@systemProperty a.b}",
    "{@unknown a  b}",
    "{@snippet :\n a  b\n}",
    "{@snippet lang=java :",
    "<a x={@snippet :\n * b\n * }>c</a>",
    "<a x={@code b\n  c}>d</a>",
    "<a x={@link A\n b}>d</a>",
    "{@snippet a=\"b  c\" :",
    "{",
    "}",
    "}",
    "}",
    "<p>",
    "<P>",
    "<p/>",
    "<p >",
    "<p class=\"a  b\">",
    "</p>",
    "<br>",
    "<br/>",
    "<br class=a>",
    "<ul>",
    "<ol start=\"1\">",
    "</ul>",
    "</ol>",
    "<li>",
    "<li value=1>",
    "</li>",
    "<dl>",
    "<dt>",
    "<dd>",
    "</dd>",
    "</dl>",
    "<h2>",
    "</h2>",
    "<blockquote>",
    "</blockquote>",
    "<pre>",
    "<pre>",
    "<PRE class=a>",
    "</pre>",
    "</pre>",
    "<code>",
    "<code>",
    "</code>",
    "</code>",
    "<table>",
    "</table>",
    "<tr>",
    "<!-- a  b -->",
    "<!--",
    "-->",
    "<a href=\"b c\" id=d>",
    "<a",
    "href='e\n f'>",
    "</a>",
    "<script>",
    "<!doctype html>",
    "<",
    ">",
    "&lt;",
    "§0061",
    "§0020",
    "§000d",
    "§000d\n",
    "\r§000a",
    "/usr/bin a",
    "\n/usr/bin a",
    "\n  /usr",
    "@throws A: b",
    "@throws A|B",
    "@see a-b",
    "alt=\"b\">",
    "\u{A0}",
    "\u{2003}",
    "{@link p.A#b(B, C.c)}",
    "{@link A.\n * B#\n * c}",
    "{@inheritDoc A}",
    "{@return {@link A}}",
    "{@link q.A}",
    "{@link q.\n * B}",
    "{@summary b {@link A}}",
    "<![CDATA[",
    "<!doctype",
    "data-x=",
    "{@link A c {@link B}}",
    "a < b",
    "\u{2003}@since",
    "\u{B}@deprecated",
    "\u{C}",
    "id=\"@c\">",
    "\u{3000}",
];

/// What can be between two pieces.
const BETWEEN: [&str; 16] = [
    "",
    "",
    " ",
    " ",
    " ",
    "  ",
    "\t",
    "\n",
    "\n",
    "\n * ",
    "\n * ",
    "\n * ",
    "\n *\n * ",
    "\n *\n * ",
    "\n\n",
    "\n *   ",
];

/// What is only in a comment whose lines start with `///`.
const MARKDOWN_PIECES: [&str; 89] = [
    "# a",
    "## b ##",
    "#",
    "===",
    "---",
    "--",
    "=",
    "***",
    "* b",
    "- c",
    "+ d",
    "1. e",
    "2) f",
    "10. g",
    "-",
    "1.",
    "1986.",
    "    - c",
    "  - d",
    "    code  x",
    "     code",
    "```",
    "```java",
    "````",
    "~~~",
    "`a  b`",
    "``a ` b``",
    "`",
    "> a",
    "> - b",
    "> ```",
    ">",
    ">> c",
    "> > d",
    "> # e",
    "|",
    "| a | b |",
    "|---|---|",
    "a | b",
    "--|--",
    "*a b*",
    "**a  b**",
    "_a",
    "b_",
    "[a](b)",
    "[a b](c \"d  e\")",
    "[a](<b c>)",
    "[A]",
    "[A#b(int, C)]",
    "[a  b][C]",
    "[a][b]",
    "![a](b)",
    "[a]: b",
    "[a]: b 'c  d'",
    "'c'",
    "<http://a>",
    "<a@b.c>",
    "http://a",
    "a  ",
    "a\\",
    "\\* a",
    "\\# a",
    "<br>",
    "<br/>",
    "<b>c</b>",
    "<pre>",
    "</pre>",
    "<div>",
    "<div",
    "class=\"a  b\">",
    "<table><tr>",
    "<!-- a  b -->",
    "<!--",
    "-->",
    "<p>",
    "<hr>",
    "<img src='a'",
    "{@snippet :\n///   a  b\n/// }",
    "{@snippet file=\"a\"}",
    "{@code a\n///   b}",
    "{@inheritDoc}",
    "{@summary a <div>b</div>}",
    "{@summary a\n///\n/// b}",
    "{@return a\n/// - b}",
    "[a <p>b][C]",
    "{@link A b\n///   c}",
    "&amp;",
    "&#x20;",
    "@spec a b",
];

/// What can be between two of those.
const MARKDOWN_BETWEEN: [&str; 14] = [
    "",
    " ",
    " ",
    " ",
    "  ",
    "\n/// ",
    "\n/// ",
    "\n/// ",
    "\n///",
    "\n///   ",
    "\n///     ",
    "\n///\n/// ",
    "\n///\n/// ",
    "\n  /// > ",
];

/// What a comment is before whose lines start with `///`, in more places than the others.
const MARKDOWN_FRAMES: [(&str, &str); 16] = [
    ("", " class A {}"),
    ("", " class A {}"),
    ("", "package p; import q.R;\nclass A { R r; }"),
    ("package p;", "import q.R;\nclass A { R r; }"),
    ("package p; import q.R;", "class A { }"),
    ("class A { class B { class C { ", " int d; } } }"),
    ("class A { class B { class C { ", " int d, e; } } }"),
    ("class A { int b = ", " 1; }"),
    ("class A { void b() { if (c)", " d(); } }"),
    ("class A { void b() { if (c) { d(); }", " class D {} } }"),
    ("class A { int b;", " ; /// a\n int c; }"),
    ("class A { /// a\n ;", " int c; }"),
    ("class A { int b;", "\n /// a\n int c; }"),
    ("import q.B;\n/// a\nimport q.A;", " class X { A a; B b; }"),
    ("/// a\nimport q.B;", "import q.A;\nclass X { A a; }"),
    ("enum A { B,", " @D C; }"),
];

/// What a comment is before.
const FRAMES: [(&str, &str); 6] = [
    ("", " class A {}"),
    ("package p;\n", "\nimport q.R;\nclass A { R r; }"),
    ("class A { class B { class C { ", " int d; } } }"),
    ("class A { int b = ", " 1; }"),
    ("class A { void b(", " int c) { } }"),
    (
        "import q.A;\nimport q.B;\nimport q.String;\nimport static q.C.b;\nimport q.c;\n",
        " class X {}",
    ),
];

const VERSIONS: [JavaVersion; 6] = [
    JavaVersion::JAVA_8,
    JavaVersion::JAVA_11,
    JavaVersion::JAVA_17,
    JavaVersion::JAVA_21,
    JavaVersion::JAVA_25,
    JavaVersion::JAVA_27,
];

/// The tree of a file, or `None` when it has a syntax error, as a comment that ends too soon can give.
fn tree(text: &str, version: JavaVersion) -> Option<SyntaxTree> {
    let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
    let parsed = parse(&text, version).unwrap();
    parsed.errors.is_empty().then_some(parsed.tree)
}

fn formatted(tree: &SyntaxTree, settings: &FormatterSettings) -> String {
    let edits = format(tree, settings).unwrap();
    apply_edits(tree.text().as_str(), &edits).unwrap()
}

/// Half of a line terminator can be a Unicode escape. It is written out as any other line end is, also right
/// after the name of a tag.
#[test]
fn a_line_that_ends_in_half_an_escape_is_laid_out_as_any_other() {
    let settings = FormatterSettings::default();
    for comment in [
        "/**{@code|a}*/",
        "/**{@code|/}*/",
        "/** a {@code  |  b  c} d */",
        "/**\n * a {@code| * <p>} b\n */",
        "/** ({@code|a}) */",
        "/** ({@literal|a  b}) */",
        "/** {@code|} */",
        "/** {@code||a} */",
        "/** a|b */",
        "/**\n * a\n *\n * @see A| * {@code|x}\n */",
        "/**\n * a\n *\n * @see A| * {@literal x}\n */",
    ] {
        for version in VERSIONS {
            let file = |line_end: &str| {
                let text = format!("{comment}\nclass A {{}}\n").replace('|', line_end);
                tree(&text.replace('§', "\\u"), version).unwrap()
            };
            let result = formatted(&file("\n"), &settings);
            let after = tree(&result, version).unwrap();
            for line_end in ["\n", "\r\n", "§000d\n", "\r§000a"] {
                let before = file(line_end);
                assert_eq!(formatted(&before, &settings), result, "{comment}");
                assert_eq!(kept(&before, &after, &settings), Ok(()), "{comment}");
            }
            assert_eq!(formatted(&after, &settings), result, "{comment}");
            // One that is an escape as a whole stays, and the comment is only moved.
            for line_end in ["§000d", "§000d§000a"] {
                let before = file(line_end);
                assert_eq!(formatted(&before, &settings), before.text().as_str());
            }
        }
    }
    let first = tree("/**{@code\\u000d\na}*/ class A {}", JavaVersion::JAVA_8).unwrap();
    assert_eq!(
        formatted(&first, &settings),
        "/** {@code a} */\nclass A {}\n"
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 10_000, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn any_comment_says_the_same_and_is_laid_out_once(
        (start, end) in prop::sample::select(&FRAMES[..]),
        opening in prop::sample::select(&["/**", "/** ", "/**\n * ", "/**\n   ", "/***"][..]),
        pieces in prop::collection::vec(
            (prop::sample::select(&PIECES[..]), prop::sample::select(&BETWEEN[..])),
            0..12,
        ),
        closing in prop::sample::select(&["*/", " */", "\n */", "**/"][..]),
        version in prop::sample::select(&VERSIONS[..]),
        line_width in prop::sample::select(&[100, 60, 30, 1][..]),
        sort_doc_tags in any::<bool>(),
    ) {
        let pieces: String = pieces.into_iter().map(|(piece, after)| [piece, after].concat()).collect();
        let text = [start, opening, &pieces, closing, end].concat().replace('§', "\\u");
        let settings = FormatterSettings { line_width, sort_doc_tags, ..FormatterSettings::default() };
        if let Some(before) = tree(&text, version) {
            let result = formatted(&before, &settings);
            let after = tree(&result, version);
            let after = after.ok_or_else(|| TestCaseError::fail(format!("no Java:\n{result}")))?;
            prop_assert_eq!(kept(&before, &after, &settings), Ok(()), "{}", result);
            prop_assert_eq!(formatted(&after, &settings), result);
        }
    }
    #[test]
    fn any_markdown_comment_says_the_same_and_is_laid_out_once(
        (start, end) in prop::sample::select(&MARKDOWN_FRAMES[..]),
        before in prop::sample::select(&["\n", "\n", "", " "][..]),
        opening in prop::sample::select(&["///", "/// ", "/// ", "///  ", "////"][..]),
        pieces in prop::collection::vec(
            (
                prop_oneof![
                    1 => prop::sample::select(&PIECES[..]),
                    3 => prop::sample::select(&MARKDOWN_PIECES[..]),
                ],
                prop::sample::select(&MARKDOWN_BETWEEN[..]),
            ),
            0..12,
        ),
        closing in prop::sample::select(&["\n", "\n///\n", "\n  ", "\n\n", "\r\n"][..]),
        version in prop::sample::select(&[JavaVersion::JAVA_23, JavaVersion::JAVA_25, JavaVersion::JAVA_27][..]),
        line_width in prop::sample::select(&[100, 60, 30, 1][..]),
        sort_doc_tags in any::<bool>(),
    ) {
        let pieces: String = pieces.into_iter().map(|(piece, after)| [piece, after].concat()).collect();
        // The lines of a piece that is for a comment between `/**` and `*/` start as others do here.
        let pieces = pieces.replace("\n *", "\n///");
        let text = [start, before, opening, &pieces, closing, end].concat().replace('§', "\\u");
        let settings = FormatterSettings { line_width, sort_doc_tags, ..FormatterSettings::default() };
        if let Some(before) = tree(&text, version) {
            let result = formatted(&before, &settings);
            let after = tree(&result, version);
            let after = after.ok_or_else(|| TestCaseError::fail(format!("no Java:\n{result}")))?;
            prop_assert_eq!(kept(&before, &after, &settings), Ok(()), "{}", result);
            prop_assert_eq!(formatted(&after, &settings), result);
        }
    }
}
