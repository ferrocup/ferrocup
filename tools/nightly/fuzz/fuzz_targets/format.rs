//! Formats any file without a syntax error, and checks that the result is the same program and that
//! formatting it again changes nothing.
//!
//! The first bytes pick the Java version, the options as [`options`] says, and how the rest is read,
//! as [`source`] says. The highest bit of the first puts a region in which formatting is turned off
//! into the file, as [`with_region`] says.
#![no_main]
#![expect(
    clippy::disallowed_types,
    reason = "`fuzz_target!` expands to code that opens a file, which no code of Ferrocup does here"
)]
#![expect(clippy::expect_used, reason = "a target stops at what is wrong")]
#![expect(
    clippy::indexing_slicing,
    reason = "each index is a remainder of the length"
)]

use std::sync::Arc;
use std::thread;

use ferrocup_config::{FormatterSettings, LineEnding};
use ferrocup_java_format::{format, format_ranges, print_tree};
use ferrocup_java_format_check::{Difference, kept};
use ferrocup_java_lexer::units;
use ferrocup_java_parser::{STACK_SIZE, SyntaxErrorKind, parse};
use ferrocup_java_syntax::SyntaxTree;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextEdit, TextRange, apply_edits};
use ferrocup_tool_fuzz::{java_text, java_version, java_words, markdown_text};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&[first, widths, endings, switches, more], rest)) = data.split_first_chunk() else {
        return;
    };
    if let Some(text) = source(more >> 4, endings / 12, rest) {
        let text = Arc::new(text);
        let mut settings = options(widths, endings, switches, more);
        // As in the target `parse`.
        thread::scope(|scope| {
            thread::Builder::new()
                .stack_size(4 * STACK_SIZE)
                .spawn_scoped(scope, || {
                    let version = java_version(first);
                    let marked = match rest.last_chunk() {
                        Some(bytes) if first & 0x80 != 0 => with_region(&text, version, *bytes),
                        _ => None,
                    };
                    if marked.is_some() {
                        (settings.off_marker, settings.on_marker) =
                            ("a".to_owned(), "b".to_owned());
                    }
                    let text = marked.as_ref().unwrap_or(&text);
                    let ranges = ranges(text, rest);
                    check_formatter(text, version, &settings, &ranges);
                })
                .expect("the system starts a thread");
        });
    }
});

/// What the pieces of a file are put into, so that most files are valid.
const FRAMES: [(&str, &str); 78] = [
    ("", ""),
    ("/*", "*/"),
    ("/**", "*/ class A { }"),
    ("class A { ", " }"),
    ("class A { String a = \"\"\"\n", "\"\"\"; }"),
    ("package a;", ""),
    ("//", "\nclass A { }"),
    ("/*a*/", "package a;"),
    ("import a.b;", "class A { }"),
    ("import static B.a; import a.B; ", "class A extends B { }"),
    ("import b.*; import a.*; import a.A; import a.", ";"),
    ("class A ", "{ }"),
    ("enum A { ", " }"),
    ("class A { ", " }"),
    ("class A { final ", " public int a; }"),
    ("static ", " public class A { }"),
    ("class A { @B(", ") int a; ; }"),
    ("class A { void a() { switch (b) { case 1: ; ", "; } } ; }"),
    ("class A { int a", "; }"),
    ("class A { void a", "{} }"),
    ("@A(", ") class A { }"),
    ("class A { @A ", " int a = 1; int b; }"),
    ("class A { void a(@A ", " a) {} }"),
    ("class A<A extends ", "> { }"),
    ("class A { A<", "> a; }"),
    ("enum A { A(1, ", ") }"),
    ("class A { void a() { ", " } }"),
    ("class A { { a(); ", " a(); } }"),
    ("class A { static { @A ", " a; } }"),
    ("class A { { if (a) ", " else a(); } }"),
    ("class A { { while (a) { ", " } } }"),
    ("class A { { while (a) ", " if (b) ; } }"),
    ("class A { { for (;;) if (a) b(); ", " int c; } }"),
    ("class A { { do ", " while (a); } }"),
    ("class A { { for (", ") a(); } }"),
    ("class A { { a: return ", "; } }"),
    ("class A { int a = b ", "; }"),
    ("class A { { a = -(b", ") + a; } }"),
    ("class A { { switch (a) { case 1", " } } }"),
    (
        "class A { { switch (a) { case a -> ",
        " default -> { } } } }",
    ),
    ("class A { { try (", ") { } } }"),
    ("class A { { try { } catch (", " a) { } } }"),
    ("class A { long a = ", "1l; }"),
    ("module a { ", " }"),
    ("module a { requires a; exports ", " to a; uses A; }"),
    ("module a { uses A; ", " requires a; exports b; }"),
    ("module a { provides a.B with ", "; requires a.b; }"),
    ("class A { { a.b().c(", ").d().e(); } }"),
    ("class A { { a.B.c", ".d(); } }"),
    ("class A { { a = this", ".stream().b(c).d; } }"),
    ("class A { { (a)", ".b().stream(c); } }"),
    ("class A { { a.<B, ", ">b(c).d(); } }"),
    ("class A { { a.new B(", ") { }.c()[d].e(); } }"),
    ("class A { { a(b -> { ", " }).c(); } }"),
    ("class A { { a.b(c -> ", ").d(); } }"),
    ("class A { { a((b", ") -> c); } }"),
    ("class A { { a(1, (b, c", ") -> { }); } }"),
    ("class A { { a = b", "::<C>d; } }"),
    ("class A { int[] a = {1, ", ", }; }"),
    ("class A { int[] a = {\n1, 2,\n3, ", "}; }"),
    (
        "class A { int[][] a = {\n{1, 2}, {3, ",
        "},\n{5, 6}, {7, 8}}; }",
    ),
    ("class A { { a(\"b\", c,\n\"d\", ", "); } }"),
    ("class A { @A({1, ", "}) int a; }"),
    ("class A { { a = new int[b][", "]; } }"),
    ("class A { { if (a instanceof A(B b, ", ")) { } } }"),
    ("class A { { switch (a) { case A(var b) ", " -> { } } } }"),
    ("/** ", " */ class A { }"),
    ("/**\n * ", "\n */ class A { }"),
    (
        "class A { /** a\n * @param b ",
        "\n * @return c */ void a() { } }",
    ),
    (
        "class A { { a(\"b cc ddd eeee\" + ",
        " + \"f ggg\\n hhhh\\tii\", j); } }",
    ),
    (
        "class A { { a = \"b cc\\\\ddd\\1\" + \"",
        "\" + \"7 e\\n\"; } }",
    ),
    ("class A { { a(b -> \"c ddd eeee\\nf ggg\", ", "); } }"),
    (
        "class A { { return \"\"\"\n   a\n\t ",
        "\n  b\"\"\".c(); } }",
    ),
    (
        "class A { { a(b + \"\"\"\n  ",
        "\n   c \\\n  \"\"\", d); } }",
    ),
    ("/** <ul><li>a ", " <pre>\n b\n</pre> */ class A { }"),
    ("/// ", "\nclass A { }"),
    (
        "import a.A; import a.B;\n/// a\n/// @return ",
        "\n/// @param b c\nclass A { }",
    ),
    (
        "class A { int a; /// a\n/// b\n/// ",
        "\nString b = \"\"\"\n  c\n  d\"\"\"; /// e\n }",
    ),
];

/// The file that two numbers and the rest of the input say: the bytes of a file, words of Java, or
/// pieces of its text in a frame. It is `None` when no Java file can hold the bytes.
fn source(how: u8, more: u8, rest: &[u8]) -> Option<SourceText> {
    let text = match how {
        0 => return SourceText::from_bytes(rest.to_vec()).ok(),
        1 => java_words(rest),
        _ => {
            let frame = usize::from(how - 2) + 14 * usize::from(more);
            let (start, end) = FRAMES[frame % FRAMES.len()];
            // A line of Markdown starts with `///`.
            let text = if start.contains("///") {
                markdown_text(rest).replace('\n', "\n/// ")
            } else {
                java_text(rest)
            };
            [start, &text, end].concat()
        }
    };
    SourceText::from_string(text).ok()
}

/// The file with a comment that turns formatting off before a token, and one that turns it on before a
/// later one. The bytes pick the tokens, how each comment is written, and whether the second is there.
/// It is `None` when the file has an error.
fn with_region(
    text: &Arc<SourceText>,
    version: JavaVersion,
    [off, length, how]: [u8; 3],
) -> Option<Arc<SourceText>> {
    let tree = tree(text, version)?;
    let comment = |how: u8, marker: &str| match how % 6 {
        0 => format!("/*{marker}*/"),
        1 => format!("\n/* {marker} */"),
        2 => format!("//{marker}\n"),
        3 => format!("\n// {marker}\n"),
        4 => format!("\n\n/*{marker}*/\n"),
        _ => format!("/*{marker}*/\n\n"),
    };
    let start = usize::from(off) % tree.tokens().count();
    let end = start + usize::from(length);
    let mut marked = String::new();
    for (index, token) in tree.tokens().enumerate() {
        if index == start {
            marked.push_str(&comment(how, "a"));
        }
        if index == end && how < 0xF0 {
            marked.push_str(&comment(how / 6, "b"));
        }
        marked.push_str(token.text());
    }
    Some(Arc::new(SourceText::from_string(marked).ok()?))
}

/// The options that four bytes pick. Some are values that a configuration file may not hold, which
/// the formatter has to work for as well.
fn options(widths: u8, endings: u8, switches: u8, more: u8) -> FormatterSettings {
    let is_on = |byte: u8, bit: u8| byte & (1 << bit) == 0;
    let mut settings = FormatterSettings {
        indent_width: [2, 4, 0, 1, 3, 8, 16, u8::MAX][usize::from(widths % 8)],
        line_width: [100, 80, 0, 1, 10, 20, 40, 60, 120, u16::MAX][usize::from(widths / 8 % 10)],
        line_ending: [LineEnding::Lf, LineEnding::CrLf, LineEnding::Cr][usize::from(endings % 3)],
        sort_imports: is_on(switches, 0),
        remove_unused_imports: is_on(switches, 1),
        reorder_modifiers: is_on(switches, 2),
        reflow_strings: is_on(switches, 3),
        format_doc_comments: is_on(switches, 4),
        remove_redundant_semicolons: is_on(switches, 5),
        remove_empty_annotation_parentheses: is_on(switches, 6),
        remove_lambda_parameter_parentheses: is_on(switches, 7),
        sort_module_directives: is_on(more, 0),
        add_braces: is_on(more, 1),
        uppercase_long_suffix: is_on(more, 2),
        sort_doc_tags: is_on(more, 3),
        ..FormatterSettings::default()
    };
    // Markers that a text of a few words can hold, and two that are the same.
    match endings / 3 % 4 {
        0 => {}
        1 => (settings.off_marker, settings.on_marker) = ("a".to_owned(), "b".to_owned()),
        2 => (settings.off_marker, settings.on_marker) = ("a".to_owned(), "a".to_owned()),
        _ => (settings.off_marker, settings.on_marker) = (String::new(), String::new()),
    }
    settings
}

/// One or two ranges of a file, which the last bytes of the input choose. They can start and end inside a
/// character, which is a place like any other to the formatter.
fn ranges(text: &SourceText, rest: &[u8]) -> Vec<TextRange> {
    let length = text.as_str().len();
    let ranges = rest.rchunks_exact(3).take(1 + rest.len() % 2);
    let ranges = ranges.filter_map(|bytes| {
        let [high, low, size] = bytes else {
            return None;
        };
        let start = usize::from(u16::from_be_bytes([*high, *low])) % (length + 1);
        range(start, (start + usize::from(*size)).min(length))
    });
    ranges.collect()
}

fn range(start: usize, end: usize) -> Option<TextRange> {
    TextRange::new(Offset::from_usize(start)?, Offset::from_usize(end)?)
}

/// Where a range is after some edits. An end inside one is at that end of what the edit writes.
fn moved(old: TextRange, edits: &[TextEdit]) -> Option<TextRange> {
    let old = old.to_usize();
    let (mut start, mut end) = (old.start, old.end);
    let (mut longer, mut shorter) = (0, 0);
    for edit in edits {
        let place = edit.range().to_usize();
        let new = place.start + longer - shorter;
        longer += edit.replacement().len();
        shorter += place.len();
        if place.end <= old.start {
            start = old.start + longer - shorter;
        } else if place.start <= old.start {
            start = new;
        }
        if place.end <= old.end {
            end = old.end + longer - shorter;
        } else if place.start < old.end {
            end = new + edit.replacement().len();
        }
    }
    range(start, end)
}

/// What is layout in a file, the character that can end one included.
const LAYOUT: [char; 6] = [' ', '\t', '\u{C}', '\r', '\n', '\u{1A}'];

/// Checks the ranges of a file against `all`, the edits of the whole file that make `whole` of it.
fn check_ranges(
    before: &SyntaxTree,
    version: JavaVersion,
    settings: &FormatterSettings,
    ranges: &[TextRange],
    (all, whole): (&[TextEdit], &str),
) {
    let text = before.text().as_str();
    let edits = format_ranges(before, settings, ranges).expect("the ranges are formatted");
    for edit in &edits {
        // A part of a line terminator can be a Unicode escape.
        let mut old = units(before.text(), edit.range()).expect("the edit is in the file");
        let is_layout = old.all(|unit| LAYOUT.iter().any(|&layout| unit.is(layout)))
            && edit.replacement().trim_matches(LAYOUT).is_empty();
        assert!(is_layout || all.contains(edit), "it is one of the file's");
    }
    let result = apply_edits(text, &edits).expect("the edits are in order");
    let result = Arc::new(SourceText::from_string(result).expect("the result is a file"));
    let after = parse(&result, version).expect("the parser describes a right tree");
    if (settings.add_braces || settings.reflow_strings)
        && let [error] = after.errors.as_slice()
        && error.kind == SyntaxErrorKind::TooDeep
    {
        return;
    }
    assert!(after.errors.is_empty(), "the result has no syntax error");
    let after = after.tree;
    assert_eq!(kept(before, &after, settings), Ok(()));

    let again = ranges.iter().filter(|range| !range.is_empty());
    let again: Vec<_> = again.filter_map(|&range| moved(range, &edits)).collect();
    assert_eq!(format_ranges(&after, settings, &again), Ok(Vec::new()));
    let edits = format(&after, settings).expect("the result is formatted");
    let result = apply_edits(result.as_str(), &edits).expect("the edits are in order");
    assert_eq!(result, whole);
}

fn check_formatter(
    text: &Arc<SourceText>,
    version: JavaVersion,
    settings: &FormatterSettings,
    ranges: &[TextRange],
) {
    let Some(before) = tree(text, version) else {
        return;
    };
    let edits = format(&before, settings).expect("the file is formatted");
    let result = apply_edits(text.as_str(), &edits).expect("the edits are in order");
    let printed = print_tree(&before, settings).expect("the file is formatted");
    assert_eq!(result, printed.text());
    check_ranges(&before, version, settings, ranges, (&edits, &result));

    let result = Arc::new(SourceText::from_string(result).expect("the result is a file"));
    let after = parse(&result, version).expect("the parser describes a right tree");
    // New braces, and strings that are cut, can nest the result deeper than the parser reads.
    if (settings.add_braces || settings.reflow_strings)
        && let [error] = after.errors.as_slice()
        && error.kind == SyntaxErrorKind::TooDeep
    {
        assert_eq!(
            kept(&before, &after.tree, settings),
            Err(Difference::TooDeep)
        );
        return;
    }
    assert!(after.errors.is_empty(), "the result has no syntax error");
    let after = after.tree;
    assert_eq!(kept(&before, &after, settings), Ok(()));
    assert_eq!(format(&after, settings), Ok(Vec::new()));
}

/// The tree of a file, or `None` when it has an error.
fn tree(text: &Arc<SourceText>, version: JavaVersion) -> Option<SyntaxTree> {
    let parsed = parse(text, version).expect("the parser describes a right tree");
    parsed.errors.is_empty().then_some(parsed.tree)
}
