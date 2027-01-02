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
            // Sorting gives an empty line after the comment of an import that is left out.
            "/* c */\nimport q.B; // d\n\n// e\n\nclass X extends B {}\n",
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
            let result = if sort_imports {
                result.to_owned()
            } else {
                result.replace("// e\n\n", "// e\n")
            };
            assert_eq!(formatted(&before, &settings), result, "{text}");
            let after = tree(result.clone(), version).unwrap();
            assert_eq!(formatted(&after, &settings), result, "{text}");
        }
    }
}

/// An import that is left out before the first that stays adds nothing to what is before the imports.
#[test]
fn a_documentation_comment_before_an_import_that_is_left_out_is_laid_out_once() {
    let text = "/** l */\n\nimport java.lang.*;\nimport a.*;\n\nclass G {}\n";
    let settings = FormatterSettings::default();
    let before = tree(text.to_owned(), JavaVersion::JAVA_26).unwrap();
    let result = formatted(&before, &settings);
    assert_eq!(result, "/** l */\nimport a.*;\n\nclass G {}\n");
    let after = tree(result.clone(), JavaVersion::JAVA_26).unwrap();
    assert_eq!(formatted(&after, &settings), result);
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

/// Formats a file twice at some versions, and checks each time that the result is the same program.
fn assert_formatted(text: &str, result: &str, settings: &FormatterSettings, versions: &[u8]) {
    for &version in versions {
        let version = JavaVersion::new(version).unwrap();
        for text in [text, result] {
            let before = tree(text.to_owned(), version).unwrap();
            assert_eq!(formatted(&before, settings), result, "{text}");
            let after = tree(result.to_owned(), version).unwrap();
            assert_eq!(kept(&before, &after, settings), Ok(()), "{text}");
        }
    }
}

/// From JDK 21, the first declaration of a file with neither a package nor an import has the comment before
/// the first token of the file. With the last import gone, that can be a `;` which was after it. Seen with
/// `DocTrees` and `javadoc` of JDK 8 to 27.
#[test]
fn the_imports_stay_where_a_semicolon_would_come_to_open_the_file_with_documentation() {
    let default = FormatterSettings::default();
    let keeps_semicolons = FormatterSettings {
        remove_redundant_semicolons: false,
        ..FormatterSettings::default()
    };
    let all = [8, 17, 20, 21, 23, 26];
    for (text, result) in [
        (
            "import b.B; /** d */ ; class A { }",
            "import b.B;\n/** d */\n;\n\nclass A {}\n",
        ),
        (
            "import b.C; import b.B; /** d */ ; /** e */ class A { }",
            "import b.C;\nimport b.B;\n/** d */\n;\n\n/** e */\nclass A {}\n",
        ),
        // They go where a package or another import is there, and where nothing is documented.
        (
            "package p; import b.B; /** d */ ; class A { }",
            "package p;\n/** d */\n;\n\nclass A {}\n",
        ),
        (
            "import b.B; import b.*; /** d */ ; class A { }",
            "import b.*;\n/** d */\n;\n\nclass A {}\n",
        ),
        (
            "import b.B; ; /** d */ class A { }",
            "/** d */\nclass A {}\n",
        ),
        ("import b.B; /* d */ ; class A { }", "/* d */ class A {}\n"),
        ("import b.B; /** d */ ;", "/** d */\n"),
    ] {
        assert_formatted(text, result, &default, &all);
    }
    for (text, result) in [
        // The class would lose its comment.
        (
            "import b.B; ; /** d */ class A { }",
            "import b.B;\n;\n\n/** d */\nclass A {}\n",
        ),
        ("import b.B; ; class A { }", ";\n\nclass A {}\n"),
        // One after the class is not the first token.
        (
            "import b.B; /** d */ class A { } ;",
            "/** d */\nclass A {}\n;\n",
        ),
        (
            "import b.B; ; /** d */ ; class A { }",
            ";\n/** d */\n;\n\nclass A {}\n",
        ),
    ] {
        assert_formatted(text, result, &keeps_semicolons, &all);
    }
    let text = "import b.B;\n/// d\n;\n\nclass A {}\n";
    assert_formatted(text, text, &default, &[23, 26]);
    // Before, it is a `//` comment, and keeps neither the import nor the `;`.
    let text = "import b.B;\n/// d\n; class A { }";
    assert_formatted(text, "/// d\nclass A {}\n", &default, &[8, 22]);
}

/// The same JDKs give the class nothing while a `;` without a comment before it opens the file.
#[test]
fn the_first_semicolon_of_a_file_stays_where_documentation_would_come_to_open_it() {
    let settings = FormatterSettings::default();
    let all = [8, 17, 20, 21, 23, 26];
    for (text, result) in [
        (";; /** d */ class A { }", ";\n\n/** d */\nclass A {}\n"),
        ("; /** d */ ; class A { }", ";\n/** d */\n;\n\nclass A {}\n"),
        // Nothing changes for the class in these.
        ("; class A { }", "class A {}\n"),
        ("; /* d */ class A { }", "/* d */ class A {}\n"),
        ("/** d */ ; ; class A { }", "/** d */\n;\n\nclass A {}\n"),
        (
            "package p; ; /** d */ class A { }",
            "package p;\n\n/** d */\nclass A {}\n",
        ),
        (
            "import b.*; ; /** d */ class A { }",
            "import b.*;\n\n/** d */\nclass A {}\n",
        ),
        ("; /** d */", "/** d */\n"),
        (
            "class A { } ; /** d */ class B { }",
            "class A {}\n\n/** d */\nclass B {}\n",
        ),
    ] {
        assert_formatted(text, result, &settings, &all);
    }
    // An import after it is what the JDK looks above. From Java 21 this is a syntax error.
    let text = "; /** d */ import b.*; class A { }";
    let result = "/** d */\nimport b.*;\n\nclass A {}\n";
    assert_formatted(text, result, &settings, &[8, 17, 20]);
    let text = "; /// d\nclass A { }";
    assert_formatted(text, ";\n\n/// d\nclass A {}\n", &settings, &[23, 26]);
    assert_formatted(text, "/// d\nclass A {}\n", &settings, &[8, 22]);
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

/// Whether a region is between the package declaration and the first import is asked as if the `;` were
/// gone too. From Java 21 a `;` before an import is an error.
#[test]
fn a_semicolon_that_goes_does_not_stand_for_the_package_declaration_before_a_region() {
    let region = "// @formatter:off\n/* @formatter:on */\n";
    let class = "class X extends A<B> {}\n";
    for (text, result) in [
        // No package declaration is before the region, so the imports are not in its reach.
        (format!(";{region}\nimport q.A;"), region.to_owned()),
        (
            format!(";{region}\nimport q.B;\nimport q.A;\n{class}"),
            format!("{region}\nimport q.A;\nimport q.B;\n\n{class}"),
        ),
        // One is, and the `;` after the region goes.
        (
            "package p; // @formatter:off\n; // @formatter:on\n;import q.A;".to_owned(),
            "package p; // @formatter:off\n; // @formatter:on\n\nimport q.A;\n".to_owned(),
        ),
    ] {
        let settings = FormatterSettings::default();
        for version in [JavaVersion::JAVA_8, JavaVersion::JAVA_17] {
            let before = tree(text.clone(), version).unwrap();
            assert_eq!(formatted(&before, &settings), result, "{text}");
            let after = tree(result.clone(), version).unwrap();
            assert_eq!(kept(&before, &after, &settings), Ok(()), "{text}");
            assert_eq!(formatted(&after, &settings), result, "{text}");
        }
    }
    // One that stays is code before the region, as the package declaration is.
    let settings = FormatterSettings {
        remove_redundant_semicolons: false,
        ..FormatterSettings::default()
    };
    let text = format!(";\n\n{region}\nimport q.B;\nimport q.A;\n\n{class}");
    let tree = tree(text.clone(), JavaVersion::JAVA_17).unwrap();
    assert_eq!(formatted(&tree, &settings), text);
}

/// White space that is an escape goes with no import. Right before the first import, it would come to
/// stand beside what is after the imports, such as a documentation comment that is laid out.
#[test]
fn imports_with_an_escape_of_white_space_beside_them_stay_as_written() {
    let docs = "/// d\n/// e\nclass X {}\n";
    for (text, result) in [
        (
            format!("§0020import a.A;{docs}"),
            "§0020import a.A;\n\n/// d e\nclass X {}\n",
        ),
        (
            format!("package p;§000aimport b.B; import a.A;{docs}"),
            "package p;§000a\n\nimport b.B;\nimport a.A;\n\n/// d e\nclass X {}\n",
        ),
        (
            "§0020// c\nimport b.B;\nimport a.A;\nclass X { A a; B b; }".to_owned(),
            "§0020// c\nimport b.B;\nimport a.A;\n\nclass X {\n  A a;\n  B b;\n}\n",
        ),
        // Something of the file is between the two here.
        (
            format!("§0020// c\n\nimport b.B; import a.A;{docs}"),
            "§0020// c\n\n/// d e\nclass X {}\n",
        ),
        (
            "§0020package p;\nimport b.B;\nimport a.A;\nclass X { A a; B b; }".to_owned(),
            "§0020package p;\n\nimport a.A;\nimport b.B;\n\nclass X {\n  A a;\n  B b;\n}\n",
        ),
    ] {
        let [text, result] = [text.as_str(), result].map(|text| text.replace('§', "\\u"));
        let settings = FormatterSettings::default();
        let before = tree(text.clone(), JavaVersion::JAVA_26).unwrap();
        assert_eq!(formatted(&before, &settings), result, "{text}");
        let after = tree(result.clone(), JavaVersion::JAVA_26).unwrap();
        assert_eq!(kept(&before, &after, &settings), Ok(()), "{text}");
        assert_eq!(formatted(&after, &settings), result, "{text}");
    }
}

/// Documentation comments, each with those of the imports `A`, `B` and `C` that it uses.
const USES: &[(JavaVersion, &str, &str)] = &[
    (JavaVersion::JAVA_8, "/** A {@code B} <b>C</b> */", ""),
    (
        JavaVersion::JAVA_8,
        "/** {@link A} {@linkplain p.B C} */",
        "A",
    ),
    (JavaVersion::JAVA_8, "/** {@link A#B(C)} */", "AC"),
    (JavaVersion::JAVA_8, "/** {@link #A(B, C.A)} */", "BC"),
    (JavaVersion::JAVA_8, "/** {@link §0041} */", "A"),
    (JavaVersion::JAVA_8, "/** @see A\n * @throws B C */", "AB"),
    (JavaVersion::JAVA_8, "/** @param A b\n * @author C */", ""),
    (
        JavaVersion::JAVA_8,
        "/** {@code {@link A}} <!-- {@link B} --> {@literal @see C} */",
        "",
    ),
    // One that is no tag of the JDK, and one that takes no type at the version, which is an error.
    (JavaVersion::JAVA_8, "/** A {@b B}\n * @c C */", "BC"),
    (JavaVersion::JAVA_8, "/** A {@inheritDoc B} */", "AB"),
    (JavaVersion::NEWEST, "/** A {@inheritDoc B} */", "B"),
    (
        JavaVersion::NEWEST,
        "/** A {@snippet :\n * B b; // @link substring=b target=C\n * } */",
        "BC",
    ),
    // One that only a newer JDK reads for its references.
    (
        JavaVersion::JAVA_11,
        "/** {@summary See {@link A}.} */",
        "A",
    ),
    (
        JavaVersion::JAVA_16,
        "/** {@summary See {@link A}.} */",
        "A",
    ),
    (
        JavaVersion::JAVA_16,
        "/** {@index c see {@link A}} {@return b {@link B}} */",
        "AB",
    ),
    (
        JavaVersion::JAVA_16,
        "/** {@return b {@link A c {@link B}}} */",
        "AB",
    ),
    (
        JavaVersion::JAVA_17,
        "/** {@summary C {@link A}} {@index c B {@link A}} */",
        "A",
    ),
    (
        JavaVersion::JAVA_11,
        "/** {@code C {@link A}} {@literal {@link B}} */",
        "",
    ),
    (JavaVersion::JAVA_8, "/** {@link A §007b@link B}} */", "AB"),
    (
        JavaVersion::JAVA_8,
        "/** <![CDATA[ {@code ]]> {@link B} } */",
        "B",
    ),
    (
        JavaVersion::JAVA_8,
        "/** <![CDATA[ <!-- ]]> {@link B} --> */",
        "B",
    ),
    (
        JavaVersion::JAVA_8,
        "/** <!doctype <!--> {@link B} --> */",
        "B",
    ),
    (
        JavaVersion::JAVA_8,
        "/** @spec {@code {@inheritDoc A}A} {@link z} */",
        "A",
    ),
    (
        JavaVersion::JAVA_20,
        "/** a\n * @author @spec {@link A} b */",
        "A",
    ),
    (
        JavaVersion::JAVA_8,
        "/** <a data-x=\"<!--\">b</a> {@link B} --> */",
        "B",
    ),
    (
        JavaVersion::JAVA_8,
        "/** <a data-x=\"\n * y\"> @see B */",
        "B",
    ),
    (
        JavaVersion::JAVA_8,
        "/** a < b - {@link C} List<A> - B */",
        "C",
    ),
    (
        JavaVersion::JAVA_8,
        "/** <a x=\">\" data-y=\"\n * y\"> @see B */",
        "B",
    ),
    (JavaVersion::JAVA_25, "/***\u{2003}@throws C: b\n c */", "C"),
    (
        JavaVersion::JAVA_8,
        "/** <a data-y x=\"\n * y\"> @see B */",
        "B",
    ),
    (
        JavaVersion::JAVA_8,
        "/** <a data-y\n * =\"\n * y\"> @see B */",
        "B",
    ),
    (JavaVersion::JAVA_8, "/** x\n * @deprecated\tuse B */", ""),
    // The layout adds a `<p>` before the second paragraph, which is no reason to count other words.
    (JavaVersion::JAVA_8, "/** <@see C b\n *\n * B-x= */", "BC"),
    // JDK 8 finds a type by its full name only with the import, and by no other name.
    (
        JavaVersion::JAVA_8,
        "/** {@link q.A} {@link q.B.D#m(q.C)} */",
        "ABC",
    ),
    (
        JavaVersion::JAVA_8,
        "/** {@link r.A} {@link q.r.B} {@code q.C} */",
        "",
    ),
    (
        JavaVersion::JAVA_8,
        "/** <!-- {@link A} {@link q.B} --> */",
        "",
    ),
    (
        JavaVersion::JAVA_9,
        "/** {@link q.A} {@link q.B.D#m(q.C)} */",
        "",
    ),
    (JavaVersion::JAVA_8, "/** {@return {@link A}} */", "A"),
    (
        JavaVersion::JAVA_8,
        "/** {@index b {@link A}} {@summary {@link B}} */",
        "AB",
    ),
    (JavaVersion::JAVA_8, "/** {@link A c {@link B}} */", "AB"),
    (JavaVersion::NEWEST, "/** {@link A C {@link B}} */", "AB"),
    (JavaVersion::NEWEST, "/** {@return B {@link A}} */", "A"),
    // One that is wrong, and one with a sign that is text.
    (JavaVersion::JAVA_8, "/** A {@link B */", "AB"),
    (JavaVersion::JAVA_8, "/** A < B & {@link C} */", "C"),
    (JavaVersion::NEWEST, "/// A `B`", "AB"),
];

/// At Java 8, a static import stays also when no reference has its full name, as javac may read the type
/// for it.
#[test]
fn each_static_import_stays_at_java_8() {
    let text = "import static q.A.a;\nimport static q.A.b;\nimport static q.A.c;\n\n\
        /** {@link q.A#a}\n * @see q.A.b */\nclass X {}\n";
    let settings = FormatterSettings {
        format_doc_comments: false,
        ..FormatterSettings::default()
    };
    for (version, stays) in [(JavaVersion::JAVA_8, true), (JavaVersion::JAVA_9, false)] {
        let before = tree(text.to_owned(), version).unwrap();
        let result = formatted(&before, &settings);
        for name in ["a", "b", "c"] {
            let import = format!("import static q.A.{name};\n");
            assert_eq!(result.contains(&import), stays, "{result}");
            let without = tree(text.replace(&import, ""), version).unwrap();
            assert!(
                !stays || kept(&before, &without, &settings).is_err(),
                "{name}"
            );
        }
    }
}

/// The check, which reads the comment by itself, has to find the same uses: it refuses a result without
/// an import that is used.
#[test]
fn a_documentation_comment_uses_the_imports_that_its_references_name() {
    for (version, comment, used) in USES.iter().copied() {
        let comment = comment.replace('§', "\\u");
        let imports = |names: &str| {
            let imports = names.chars().map(|name| format!("import q.{name};\n"));
            imports.collect::<String>()
        };
        let file = |names: &str| {
            let gap = if names.is_empty() { "" } else { "\n" };
            format!("{}{gap}{comment}\nclass X {{}}\n", imports(names))
        };
        let settings = FormatterSettings {
            format_doc_comments: false,
            ..FormatterSettings::default()
        };
        let before = tree(file("ABC"), version).unwrap();
        let result = formatted(&before, &settings);
        assert!(result.starts_with(&imports(used)), "{result}");
        assert_eq!(result.matches("import").count(), used.len(), "{result}");
        for name in ["A", "B", "C"] {
            let names = "ABC".replace(name, "");
            let after = tree(file(&names), version).unwrap();
            let is_taken = kept(&before, &after, &settings).is_ok();
            assert_eq!(is_taken, !used.contains(name), "{comment} without {name}");
        }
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
