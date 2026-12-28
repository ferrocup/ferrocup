//! Formats classes made of pieces that are put together at random, with rewrites on and off.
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

/// Whitespace and comments, any of which can be between two pieces. A `§` is the start of a Unicode
/// escape, which is built here so that no tool translates it.
const BETWEEN: [&str; 22] = [
    " ",
    " ",
    " ",
    "\n",
    "\n\n",
    " /* a */ ",
    "\n/* b */ ",
    " /* c */\n",
    " /* d */ /* e */ ",
    "\n/* f\n * g */\n",
    " /* h\n i */ ",
    " // j\n",
    " // k\n\n",
    "\n// l\n",
    " //q\n",
    " /** m */ ",
    "\n/** n */\n\n",
    " /*** o */ ",
    "\n/// p\n",
    " /* @formatter:off */ ",
    " /* @formatter:on */ ",
    "§0020",
];

/// The modifiers of a declaration.
const MODIFIERS: [&str; 16] = [
    "public",
    "protected",
    "private",
    "abstract",
    "default",
    "static",
    "static",
    "final",
    "final",
    "sealed",
    "non-sealed",
    "volatile",
    "synchronized",
    "strictfp",
    "@A",
    "@B(1)",
];

/// What the modifiers are before.
const DECLARATIONS: [&str; 5] = [
    "int a;",
    "void b() { }",
    "class C { }",
    "interface D { }",
    "int eeeeeeeeeeeeeeeeeeeeeeeeeeeee = ffffffffffffffffffffffffffffffffffff + 1;",
];

/// What the declarations are in.
const FRAMES: [(&str, &str); 4] = [
    ("class Z {", "}"),
    ("class Z {", "}"),
    ("", ""),
    ("class Z { void z() {", "} }"),
];

/// What a list of declarations or of statements holds, with many semicolons that add nothing.
const ITEMS: [&str; 25] = [
    ";",
    ";",
    ";",
    ";",
    ";",
    ";",
    ";",
    "int a;",
    "@A() int b;",
    "@A(/* z */) @B() int c;",
    "final @A() @a.B( ) int d = 1;",
    "class C { ; }",
    "@A() class D { }",
    "enum E { ; }",
    "enum F { G, H; ; }",
    "enum I { @A() J() { ; }, ; ; int k; }",
    "{ ; }",
    "a();",
    "if (a) ; else { ; }",
    "while (a) { ; ; b(); }",
    "l: ;",
    "switch (a) { case 1: ; case 2: ; ; b(); case 3: ; ; }",
    "switch (a) { case 1 -> { ; } default -> { } }",
    "void m(@A() int n) { ; }",
    "a = new C() { ; };",
];

/// What such a list is in.
const LISTS: [(&str, &str); 7] = [
    ("", ""),
    ("class Z {", "}"),
    ("enum Z {", "}"),
    ("enum Z { Y;", "}"),
    ("@interface Z {", "}"),
    ("class Z { void z() {", "} }"),
    ("class Z { void z() { switch (a) { case 1:", "} } }"),
];

/// What is in the parentheses of a lambda.
const PARAMETERS: [&str; 8] = ["c", "c", "_", "var", "record", "", "c, d", "final var c"];

/// What a lambda gives, up to where the next one goes.
const GIVEN: [&str; 3] = ["", "(A) ", "c ? 1 : "];

/// Parts of statements, of which some are whole and most start one that another can end.
const STATEMENTS: [&str; 29] = [
    "if (!(a instanceof B c))",
    "while (!(a instanceof B(C d)))",
    "e: do",
    "if (a)",
    "if (a)",
    "if (a)",
    "if (a) { b(); }",
    "else",
    "else",
    "else",
    "else if (b)",
    "while (a)",
    "for (;;)",
    "for (int c : d)",
    "do",
    "do",
    "while (b);",
    "while (b);",
    "a();",
    "a();",
    "a();",
    ";",
    ";",
    "{ }",
    "{ b(); }",
    "e:",
    "int f;",
    "switch (a) { case 1: if (b) c(); default: if (b) ; }",
    "g = new H() { void i() { if (a) b(); else c(); } };",
];

/// What a string literal is made of.
const CONTENT: [&str; 26] = [
    "a",
    "bb",
    "cccc",
    "dddddddddd",
    "eeeeeeeeeeeeeeeeeeee",
    " ",
    " ",
    " ",
    "  ",
    " f",
    "\u{A0}",
    "\t",
    "\\t",
    "\\n",
    "\\n",
    "\\r\\n",
    "\\\\",
    "\\0",
    "\\12",
    "7",
    "u0041",
    "§0020",
    "§005c§005c",
    "§005cn",
    "§d83d",
    "§de00",
];

/// What is between two operands: an operator, with something around it.
const OPERATORS: [&str; 14] = [
    " + ",
    " + ",
    " + ",
    " + ",
    " + ",
    "+",
    "\n+ ",
    " +\n",
    " - ",
    " == ",
    " * ",
    " /* g */ + ",
    " + /* h */ ",
    " // i\n + ",
];

/// What a chain with strings is in. A `~` stands for it.
const AROUND: [&str; 27] = [
    "~",
    "~",
    "(~)",
    "(~).a()",
    "~.b()",
    "a(~)",
    "a(b, ~)",
    "a(~, b)",
    "a(~, 1, 2, 3)",
    "a.b(~).c(~)",
    "(A) ~",
    "a ? ~ : ~",
    "a -> ~",
    "a(b -> ~)",
    "new String[] {~, ~}",
    "new String[][] {\n{~, a},\n{~, b}\n}",
    "a[~]",
    "a = ~",
    "switch (a) { case ~: yield ~; default -> ~; }",
    "switch (a) { case ~ -> ~; default -> { return ~; } }",
    "~ == ~",
    "/* c */ ~",
    "~ /* d */",
    "a.format(~, b, c)",
    "a(/* @formatter:off */ ~ /* @formatter:on */)",
    "a(~ /* @formatter:off */)",
    "a(~ /* @formatter:off */ +\nb + /* @formatter:on */ ~, c)",
];

/// Operands with strings among them, joined by operators.
fn chain() -> impl Strategy<Value = String> {
    let string = prop::collection::vec(prop::sample::select(&CONTENT[..]), 0..7)
        .prop_map(|content| format!("\"{}\"", content.concat()));
    let operand = prop_oneof![
        5 => string,
        1 => prop::sample::select(&["a", "1", "bbbbbbbbbbbbb", "c(d)", "'e'"][..])
            .prop_map(str::to_owned),
    ];
    let rest = prop::collection::vec(
        (prop::sample::select(&OPERATORS[..]), operand.clone()),
        0..5,
    );
    (operand, rest).prop_map(|(first, rest)| {
        let rest = rest
            .into_iter()
            .map(|(operator, operand)| [operator, &operand].concat());
        first + &rest.collect::<String>()
    })
}

/// A chain in something that is in something.
fn nested_chains() -> impl Strategy<Value = String> {
    let around = prop::collection::vec(prop::sample::select(&AROUND[..]), 0..4);
    (around, prop::collection::vec(chain(), 1..4)).prop_map(|(around, chains)| {
        let mut chains = chains.iter().cycle();
        let whole = around.iter().fold("~".to_owned(), |whole, around| {
            whole.replacen('~', around, 1)
        });
        whole
            .split('~')
            .map(str::to_owned)
            .reduce(|text, after| text + chains.next().map_or("", String::as_str) + &after)
            .unwrap_or_default()
    })
}

/// What a line of a text block starts with.
const STARTS: [&str; 12] = [
    "    ", "    ", "    ", "      ", "", "  ", "\t", "    \t", "\t    ", "\u{A0}", "\u{2003}",
    "§0020",
];

/// What else is in a line of a text block.
const IN_BLOCK: [&str; 14] = [
    "a",
    "b c",
    "\"",
    " ",
    "\t",
    "\\\"\"\"",
    "\\s",
    "\\t",
    "\\\\",
    "\\",
    "§0020",
    "§005c§005c",
    "§d83d",
    "\u{A0}",
];

/// What a text block is in. A `~` stands for it.
const AROUND_BLOCK: [&str; 29] = [
    "~",
    "(~)",
    "~.b()",
    "~.b().c(~)",
    "a(~)",
    "a(b, ~)",
    "a(~, b)",
    "a.b(~).c(d)",
    "(A) ~",
    "a ? ~ : ~",
    "a + ~",
    "~ + a",
    "a == ~",
    "a -> ~",
    "a(b -> ~)",
    "a(b -> { return ~; })",
    "a(() -> { return ~ + b; })",
    "new String[] {~, \"a\"}",
    "new String[][] {\n{a, ~},\n{b, c}\n}",
    "a[~]",
    "switch (a) { case ~: yield ~; default -> ~; }",
    "switch (a) { case ~ -> ~; default -> { yield ~.b(); } }",
    "/* c */ ~ // d\n",
    "// c\n ~ /* d */",
    "a(/* @formatter:off */ ~ /* @formatter:on */)",
    "a(/* @formatter:off */ b /* @formatter:on */, ~)",
    "a(/* @formatter:off */ b\n   + c /* @formatter:on */ + ~)",
    "a(/* @formatter:off */ b\n+ (/* @formatter:on */ ~))",
    "a(/* @formatter:off */ b,\n      c + /* @formatter:on */ ~, d)",
];

/// A text block with any lines.
fn text_block() -> impl Strategy<Value = String> {
    let content = prop::collection::vec(prop::sample::select(&IN_BLOCK[..]), 0..4);
    let line = (prop::sample::select(&STARTS[..]), content)
        .prop_map(|(start, content)| start.to_owned() + &content.concat());
    let end = prop::sample::select(&["\n", "\n", "\r\n", "\r", "§000a"][..]);
    let line = (end, line).prop_map(|(end, line)| end.to_owned() + &line);
    (
        prop::sample::select(&["", "", " ", "\t", "§0020"][..]),
        prop::collection::vec(line, 1..5),
    )
        .prop_map(|(after, lines)| ["\"\"\"", after, &lines.concat(), "\"\"\""].concat())
}

/// The tree of a file, or `None` when it has a syntax error.
fn tree(text: String) -> Option<SyntaxTree> {
    let text = Arc::new(SourceText::from_string(text).unwrap());
    let parsed = parse(&text, JavaVersion::JAVA_26).unwrap();
    parsed.errors.is_empty().then_some(parsed.tree)
}

fn formatted(tree: &SyntaxTree, settings: &FormatterSettings) -> String {
    let edits = format(tree, settings).unwrap();
    apply_edits(tree.text().as_str(), &edits).unwrap()
}

/// Formats a file, if it has no error, and checks that the result is the same program and stays as it
/// is.
fn check(text: &str, settings: &FormatterSettings) -> Result<(), TestCaseError> {
    let Some(before) = tree(text.replace('§', "\\u")) else {
        return Ok(());
    };
    let result = formatted(&before, settings);
    let after = tree(result.clone());
    let after = after.ok_or_else(|| TestCaseError::fail(format!("no Java:\n{result}")))?;
    prop_assert_eq!(kept(&before, &after, settings), Ok(()), "{}", result);
    prop_assert_eq!(formatted(&after, settings), result);
    Ok(())
}

/// Some of the pieces with something between each two.
fn mixed(pieces: &'static [&'static str], most: usize) -> impl Strategy<Value = String> {
    let piece = (
        prop::sample::select(pieces),
        prop::sample::select(&BETWEEN[..]),
    );
    prop::collection::vec(piece, 0..=most).prop_map(|pieces| {
        let words = pieces
            .into_iter()
            .map(|(piece, after)| [piece, after].concat());
        words.collect()
    })
}

const WIDTHS: [u16; 4] = [100, 60, 20, 1];

proptest! {
    #![proptest_config(ProptestConfig { cases: 3_000, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn any_modifiers_keep_the_program_and_are_formatted_once(
        (start, end) in prop::sample::select(&FRAMES[..]),
        before in prop::sample::select(&BETWEEN[..]),
        members in prop::collection::vec(
            (mixed(&MODIFIERS, 5), prop::sample::select(&DECLARATIONS[..])),
            1..3,
        ),
        reorder_modifiers in prop::bool::weighted(0.8),
        line_width in prop::sample::select(&WIDTHS[..]),
    ) {
        let members: String = members
            .into_iter()
            .map(|(modifiers, declaration)| [&modifiers, declaration, "\n"].concat())
            .collect();
        let settings = FormatterSettings { reorder_modifiers, line_width, ..FormatterSettings::default() };
        check(&[start, before, &members, end].concat(), &settings)?;
    }

    #[test]
    fn any_tokens_that_add_nothing_go_and_the_result_is_formatted_once(
        (start, end) in prop::sample::select(&LISTS[..]),
        before in prop::sample::select(&BETWEEN[..]),
        items in mixed(&ITEMS, 7),
        remove_redundant_semicolons in prop::bool::weighted(0.8),
        remove_empty_annotation_parentheses in prop::bool::weighted(0.8),
        line_width in prop::sample::select(&WIDTHS[..]),
    ) {
        let settings = FormatterSettings {
            remove_redundant_semicolons,
            remove_empty_annotation_parentheses,
            line_width,
            ..FormatterSettings::default()
        };
        check(&[start, before, &items, end].concat(), &settings)?;
    }

    #[test]
    fn any_lambda_without_its_parentheses_is_formatted_once(
        lambdas in prop::collection::vec(
            (
                prop::collection::vec(prop::sample::select(&BETWEEN[..]), 5),
                prop::sample::select(&PARAMETERS[..]),
                prop::sample::select(&GIVEN[..]),
            ),
            1..5,
        ),
        remove_lambda_parameter_parentheses in prop::bool::weighted(0.8),
        line_width in prop::sample::select(&WIDTHS[..]),
    ) {
        // Each lambda is the first argument of a call that the one before it gives.
        let mut text = "class Z { Object z = ".to_owned();
        let count = lambdas.len();
        for (between, parameters, given) in lambdas {
            let [first, second, third, fourth, fifth] = between.try_into().unwrap();
            let parts = ["a(", first, "(", second, parameters, third, ")", fourth, "->", fifth, given];
            text.extend(parts);
        }
        text.push('b');
        text.push_str(&", 1)".repeat(count));
        text.push_str("; }");
        let settings = FormatterSettings {
            remove_lambda_parameter_parentheses,
            line_width,
            ..FormatterSettings::default()
        };
        check(&text, &settings)?;
    }

    #[test]
    fn any_statements_are_put_in_braces_once(
        before in prop::sample::select(&BETWEEN[..]),
        statements in mixed(&STATEMENTS, 9),
        add_braces in prop::bool::weighted(0.9),
        remove_redundant_semicolons in prop::bool::weighted(0.8),
        line_width in prop::sample::select(&WIDTHS[..]),
    ) {
        let settings = FormatterSettings {
            add_braces,
            remove_redundant_semicolons,
            line_width,
            ..FormatterSettings::default()
        };
        check(&["class Z { void z() {", before, &statements, "} }"].concat(), &settings)?;
    }

    #[test]
    fn any_text_blocks_are_moved_once(
        around in prop::collection::vec(prop::sample::select(&AROUND_BLOCK[..]), 1..3),
        blocks in prop::collection::vec(text_block(), 1..4),
        (start, end) in prop::sample::select(&[
            ("class Z { Object z = ", "; }"),
            ("class Z { { z = ", "; } }"),
            ("class Z { Object z() { return ", "; } }"),
            ("class Z { @Y(", ") int z; }"),
        ][..]),
        line_width in prop::sample::select(&WIDTHS[..]),
        indent_width in prop::sample::select(&[2, 2, 4, 1, 0][..]),
    ) {
        let mut blocks = blocks.iter().cycle();
        let whole = around.iter().fold("~".to_owned(), |whole, around| whole.replacen('~', around, 1));
        let value = whole
            .split('~')
            .map(str::to_owned)
            .reduce(|text, after| text + blocks.next().map_or("", String::as_str) + &after)
            .unwrap_or_default();
        let settings = FormatterSettings { line_width, indent_width, ..FormatterSettings::default() };
        check(&[start, &value, end].concat(), &settings)?;
    }

    #[test]
    fn any_strings_are_cut_once(
        value in nested_chains(),
        (start, end) in prop::sample::select(&[
            ("class Z { Object z = ", "; }"),
            ("class Z { Object z() { return ", "; } }"),
            ("class Z { void z() { a(", "); } }"),
            ("@A(", ") class Z { }"),
        ][..]),
        reflow_strings in prop::bool::weighted(0.95),
        line_width in prop::sample::select(&[100, 60, 40, 30, 20, 1][..]),
    ) {
        let settings = FormatterSettings { reflow_strings, line_width, ..FormatterSettings::default() };
        check(&[start, &value, end].concat(), &settings)?;
    }
}

/// Strings that are cut again and then take another room, or are fewer than before.
#[test]
fn strings_that_are_fewer_than_before_stay() {
    for (value, line_width) in [
        ("c(d) + a + \" \" + \" cccc\\n\"", 20),
        ("\"\" + \"aaaaaaaaaaaa\"", 23),
        ("a(b -> \"\" + \"cccc dddd\" + \"\")", 24),
        // One string is of another kind than the sum in the row before, so the rows go at once.
        (
            "b(\n\"k\", \"a\" + x,\n\"l\", \"ab\" + \" cccccccccccccccc\")",
            40,
        ),
    ] {
        let settings = FormatterSettings {
            line_width,
            ..FormatterSettings::default()
        };
        let text = format!("class A {{ A a = {value}; }}");
        check(&text, &settings).unwrap();
    }
}

/// Before Java 24, `yield` starts no statement when a `_` is right after it. Another name does not need
/// the parentheses there, nor does a lambda that is after another token.
#[test]
fn the_parentheses_around_an_unnamed_parameter_stay_after_yield_before_java_24() {
    let bodies = [
        ("yield (_) -> a;", "yield _ -> a;"),
        ("yield (§005f) -> a;", "yield §005f -> a;"),
        ("yield /* b */ (_) -> a;", "yield /* b */ _ -> a;"),
        ("yield (c) -> a;", "yield c -> a;"),
        ("yield (record) -> a;", "yield record -> a;"),
        ("yield (F) (_) -> a;", "yield (F) _ -> a;"),
        ("yield c ? (_) -> a : b;", "yield c ? _ -> a : b;"),
        ("d = (_) -> a;", "d = _ -> a;"),
    ]
    .map(|(with, without)| (with.replace('§', "\\u"), without.replace('§', "\\u")));
    for number in 22..=27 {
        let version = JavaVersion::new(number).unwrap();
        for (index, (with, without)) in bodies.iter().enumerate() {
            let text = format!("class A {{ F a = switch (b) {{ default -> {{ {with} }} }}; }}");
            let text = Arc::new(SourceText::from_string(text).unwrap());
            let before = parse(&text, version).unwrap();
            assert_eq!(before.errors, [], "{with}");
            let result = formatted(&before.tree, &FormatterSettings::default());
            let stays = number < 24 && index < 3;
            let expected = if stays { with } else { without };
            assert!(result.contains(expected), "{number}: {result}");
            let result = Arc::new(SourceText::from_string(result).unwrap());
            assert_eq!(parse(&result, version).unwrap().errors, [], "{with}");
        }
    }
}
