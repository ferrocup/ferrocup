//! Formats modules made of pieces that are put together at random.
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

/// What stands before the first directive. A `§` is the start of a Unicode escape, which is built
/// here so that no tool translates it.
const STARTS: [&str; 7] = [
    "module a {",
    "module a { // a\n",
    "module a { /*** a */ /** b */",
    "module a { /* a */\n\n",
    "/** a */ @A @B /* b */ open module /* c */ a.b /* d\n */ {\n",
    "import a.b;\n@A\n// a\nmodule a // b\n{ ",
    "@A(1)\n\n/** b */\nmodule aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbb.ccccccccccccccccc.d {",
];

/// Directives, comments and whitespace.
const PIECES: [&str; 42] = [
    "requires b;",
    "requires c.d;",
    "requires static transitive e;",
    "requires /* a */ transitive /* b */ f /* c */ ;",
    "requires // a\n g;",
    "exports b;",
    "exports c.d to e;",
    "exports c.e to e, f.g ,h;",
    "exports /** a */ f to /* b */ g // c\n , /* d */ h;",
    "opens b;",
    "opens c.d to e;",
    "opens d to\n// a\ne, // b\n f // c\n;",
    "uses b.C;",
    "uses\nD;",
    "uses aaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbb.Cccccccccccccccccc.Dddd.e.f;",
    "provides b.C with d.E;",
    "provides b.D with d.E, F;",
    "provides b.F with aaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.c, d;",
    "provides /* a\n * b */ G /* c\n */ with /* d\n */ E;",
    "requires a /* a */.b\n/* b */. /* c */\nc /* d\n */ .d;",
    "exports aaaaaa.bbb /* a */.cc // b\n.d /** c */.e to aaaaa /* a */\n.b;",
    "uses aaaaaa /* a */.bbb.Cc /* b */ // c\n.D /* c */.d./* d */e;",
    " ",
    "\n",
    "\n\n",
    "\r\n\t",
    "// a\n",
    "// b\n\n",
    "\n// c\n",
    "\n\n// d\n",
    "/* a */",
    "/* b\n * c */",
    "\n/* d */\n",
    "\n/* e\n * f */",
    "/** a */",
    "/*** a */",
    "\n/***\n * b */",
    "/// a\n",
    "// @formatter:off\n",
    "/* @formatter:on */",
    "§0020",
    "§000a",
];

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

proptest! {
    #![proptest_config(ProptestConfig { cases: 4_000, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn any_module_keeps_the_program_and_is_formatted_once(
        start in prop::sample::select(&STARTS[..]),
        pieces in prop::collection::vec(prop::sample::select(&PIECES[..]), 0..14),
        end in prop::sample::select(&["}", "\n}", "}\n\n// a", "/* a */ } /* b */"][..]),
        indent_width in prop::sample::select(&[2, 4][..]),
        sort_module_directives in prop::bool::weighted(0.8),
        line_width in prop::sample::select(&[100, 60, 20, 1][..]),
    ) {
        let text = [start, &pieces.concat(), end].concat().replace('§', "\\u");
        let settings = FormatterSettings {
            indent_width,
            line_width,
            sort_module_directives,
            ..FormatterSettings::default()
        };
        if let Some(before) = tree(text) {
            let result = formatted(&before, &settings);
            let after = tree(result.clone());
            let after = after.ok_or_else(|| TestCaseError::fail(format!("no Java:\n{result}")))?;
            prop_assert_eq!(kept(&before, &after, &settings), Ok(()), "{}", result);
            prop_assert_eq!(formatted(&after, &settings), result);
        }
    }
}
