//! Formats files whose imports and comments are put together at random, and checks that the result is
//! the same program and that formatting it again changes nothing.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose texts can always be formatted"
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

/// What stands before the imports.
const STARTS: [&str; 5] = ["", "package a;", "package a.b; ", "/** l */\n\n", "// l\n"];

/// What the imports are put together from. `§` stands for a backslash and a `u`.
const PIECES: [&str; 44] = [
    "import a.A;",
    "import a.B;",
    "import a.b.C;",
    "import a.b.*;",
    "import a.*;",
    "import java.lang.*;",
    "import java.lang.A;",
    "import static a.A.*;",
    "import static a.A.B;",
    "import static a.C.D;",
    "import static b.B.c;",
    "import b.A;",
    "import b.B;",
    "import b.D;",
    "import b.§0044;",
    "import b.E;",
    "import/*i*/b.//i\nE;",
    "import b./** i */F;",
    "import /*x*/ b.D;",
    "import b.G/* x */;",
    "import b./* x */\n/* y */G;",
    "import b. // x\nG //y\n;",
    "import b.D /*x*/ ;//y\n",
    "import module a.b;",
    ";",
    "\n",
    "\n",
    "\n",
    "\n\n",
    "\n\n",
    " ",
    "\r",
    "/* c */",
    "/* c\n d */",
    "// c\n",
    "//c\n",
    "/** @deprecated */",
    "/** {@link E} */",
    "/// @deprecated\n",
    "/*** B */",
    "// @formatter:off\n",
    "/* @formatter:on */",
    "§0020",
    "§000a",
];

/// What stands after the imports.
const ENDS: [&str; 7] = [
    "",
    "class A { }",
    "class E extends B { D d; }",
    "\nclass C { b.F a = c(D); }",
    "/** f */ interface B { F f(); }",
    "\n\n/// f\n@A class G { }",
    "// e",
];

/// The tree of a file, or `None` when it has a syntax error.
fn tree(text: String, version: JavaVersion) -> Option<SyntaxTree> {
    let text = Arc::new(SourceText::from_string(text).unwrap());
    let parsed = parse(&text, version).unwrap();
    parsed.errors.is_empty().then_some(parsed.tree)
}

fn formatted(tree: &SyntaxTree, settings: &FormatterSettings) -> String {
    let edits = format(tree, settings).unwrap();
    apply_edits(tree.text().as_str(), &edits).unwrap()
}

#[test]
fn the_comments_of_an_import_that_is_removed_are_laid_out_as_if_it_were_not_there() {
    for (text, result) in [
        (
            "package p;\n\nimport q.A/* c */;\n\nclass X {}",
            "package p;\n\n/* c */\n\nclass X {}\n",
        ),
        (
            "package p;\n\nimport q.A /* c */; class X {}",
            "package p;\n\n/* c */ class X {}\n",
        ),
        (
            "import q.A/* c */;\nimport q.B; // d\nimport q.C; // e\nclass X extends B {}",
            "/* c */\nimport q.B; // d\n\n// e\nclass X extends B {}\n",
        ),
        (
            "package p; import/* a */ q.\n/* b */U;\nclass X {}",
            "package p; /* a */\n\n/* b */\nclass X {}\n",
        ),
    ] {
        let version = JavaVersion::JAVA_26;
        for sort_imports in [true, false] {
            let settings = FormatterSettings {
                sort_imports,
                ..FormatterSettings::default()
            };
            let before = tree(text.to_owned(), version).unwrap();
            assert_eq!(formatted(&before, &settings), result, "{text}");
            let after = tree(result.to_owned(), version).unwrap();
            assert_eq!(formatted(&after, &settings), result, "{text}");
        }
    }
}

/// The comment after the last import is after another comment in the file, and not in the result.
#[test]
fn a_comment_that_follows_another_only_in_the_file_has_a_space_before_it() {
    let text = "import b./* x */\n/* y */G;import b.A;/* c *//*** B */";
    let result = "import b.A; /* c */\nimport b./* x */ /* y */ G; /*** B */\n";
    let settings = FormatterSettings {
        remove_unused_imports: false,
        ..FormatterSettings::default()
    };
    for text in [text, result] {
        let tree = tree(text.to_owned(), JavaVersion::JAVA_26).unwrap();
        assert_eq!(formatted(&tree, &settings), result, "{text}");
    }
}

/// From Java 21 a `;` before an import is an error. The reference formatter refuses it too.
#[test]
fn a_semicolon_among_the_imports_goes_and_the_imports_are_sorted_with_it() {
    let text = "package p;;\nimport q.C;; // c\nimport q.A; /* a */ ;\n\n;\nimport q.B;\n;\nimport q.D;; class X extends C<A, B> {}";
    let result = "package p;\n\nimport q.A; /* a */\nimport q.B;\nimport q.C; // c\n\nclass X extends C<A, B> {}\n";
    let settings = FormatterSettings::default();
    let before = tree(text.to_owned(), JavaVersion::JAVA_17).unwrap();
    assert_eq!(formatted(&before, &settings), result);
    let after = tree(result.to_owned(), JavaVersion::JAVA_17).unwrap();
    assert_eq!(kept(&before, &after, &settings), Ok(()));
    assert_eq!(formatted(&after, &settings), result);
}

/// Which comments go with the first import, or are its section, is asked as if the `;` were gone.
#[test]
fn a_semicolon_before_the_first_import_parts_no_comment_from_it() {
    for (text, sort_imports) in [
        (
            "package p;; ; ;\n//@formatter:on\n;;\n// l\nimport q.E ;;",
            false,
        ),
        (";\n//@formatter:on\n;//q\n;import q.A;;;", true),
        (";;\n/* f\n * g */\n;import q .C;;; import q.A;", true),
    ] {
        let settings = FormatterSettings {
            sort_imports,
            ..FormatterSettings::default()
        };
        let before = tree(text.to_owned(), JavaVersion::JAVA_8).unwrap();
        let result = formatted(&before, &settings);
        let after = tree(result.clone(), JavaVersion::JAVA_8).unwrap();
        assert_eq!(kept(&before, &after, &settings), Ok(()), "{result}");
        assert_eq!(formatted(&after, &settings), result);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 4_000, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn any_imports_keep_the_program_and_are_formatted_once(
        start in prop::sample::select(&STARTS[..]),
        pieces in prop::collection::vec(prop::sample::select(&PIECES[..]), 0..14),
        end in prop::sample::select(&ENDS[..]),
        is_old: bool,
        sort_imports in prop::bool::weighted(0.8),
        remove_unused_imports in prop::bool::weighted(0.8),
    ) {
        let text = [start, &pieces.concat(), end].concat().replace('§', "\\u");
        let version = if is_old { JavaVersion::OLDEST } else { JavaVersion::JAVA_26 };
        let settings = FormatterSettings {
            sort_imports,
            remove_unused_imports,
            ..FormatterSettings::default()
        };
        if let Some(before) = tree(text, version) {
            let result = formatted(&before, &settings);
            let after = tree(result.clone(), version);
            let after = after.ok_or_else(|| TestCaseError::fail(format!("no Java:\n{result}")))?;
            prop_assert_eq!(kept(&before, &after, &settings), Ok(()), "{}", result);
            prop_assert_eq!(formatted(&after, &settings), result);
        }
    }
}
