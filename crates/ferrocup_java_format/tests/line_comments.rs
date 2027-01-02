//! A `///` comment that documents nothing is laid out as the same comment with `//` is: every one before
//! Java 23, and from then on each that is before no declaration.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose files can always be read"
)]

use std::sync::Arc;

use ferrocup_config::FormatterSettings;
use ferrocup_java_format::{format, format_ranges};
use ferrocup_java_format_check::kept;
use ferrocup_java_parser::parse;
use ferrocup_java_syntax::{SyntaxKind, SyntaxTree, doc_comment};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange, apply_edits};

/// The tree of a file, or `None` when it has a syntax error. `§` stands for a backslash and a `u`.
fn tree(text: &str, version: JavaVersion) -> Option<SyntaxTree> {
    let text = SourceText::from_string(text.replace('§', "\\u")).unwrap();
    let parsed = parse(&Arc::new(text), version).unwrap();
    parsed.errors.is_empty().then_some(parsed.tree)
}

/// The result for a file, once it is known to be the same program and to stay as it is.
fn formatted(before: &SyntaxTree, settings: &FormatterSettings) -> String {
    let text = before.text().as_str();
    let edits = format(before, settings);
    assert!(edits.is_ok(), "{edits:?}: {text}");
    let result = apply_edits(text, &edits.unwrap()).unwrap();
    let after = tree(&result, before.version()).unwrap();
    assert_eq!(kept(before, &after, settings), Ok(()), "{text}");
    assert_eq!(format(&after, settings), Ok(Vec::new()), "{text}");
    result
}

fn formatted_at(text: &str, version: JavaVersion) -> String {
    formatted(&tree(text, version).unwrap(), &FormatterSettings::default())
}

/// Whether a `///` line of a file documents a declaration.
fn has_documentation(tree: &SyntaxTree) -> bool {
    let mut nodes = tree.root().descendants();
    nodes.any(|node| {
        let comment = doc_comment(node.id(), tree);
        comment.is_some_and(|comment| {
            let mut lines = comment.tokens(tree);
            lines.any(|line| line.kind() == SyntaxKind::DocLineComment)
        })
    })
}

/// Files with semicolons that can be removed, and imports that nothing uses or only a comment names. From Java
/// 23 a `///` counts for both.
const FILES_BEFORE_23: [&str; 4] = [
    "package a; import d.b; import c.C; import b.B; ; ; class E { C c; B b; } ; class F { }",
    "import b.bb; import a.A; import a.b; ; /** c */ class D { A a; }",
    "class A { ; int b; ; int c; ; void d() { ; int e; ; f(); if (g) h(); ; class I { } ; } ; }",
    "enum A { B, C; ; int d; ; } interface E { int f = 1; ; void g(); ; }",
];

/// Files with none of those.
const FILES: [&str; 12] = [
    "package a; import a.A; import b.B; class C { A a; B b; }",
    "class A { int[] a = {1, 2, 3, 4}; int[][] b = {\n{1, 2},\n{3, 4}\n}; }",
    "class A { void a() { b(1, 2, 3, c + d, 4); e.f(g).h().i(j -> k).l(); } }",
    "class A { int a; int b; @C int d; private static final int E = 1, F; }",
    "class A { @B(c = 1, d = {2, 3}) public static <E extends F & G> int h(I i, J... j) throws K { } }",
    "class A { static { if (a) b(); else if (c) d(); else { e(); } while (f) g(); do h(); while (i); } }",
    "class A { void a() { for (int b = 0, c = 1; b < c; b++, c--) { } for (D d : e) f(); return; } }",
    "class A { void a() { try (B b = c; d) { } catch (E | F e) { } finally { } synchronized (g) { } } }",
    "class A { int a() { switch (b) { case 1, 2: c(); break; default: } return d ? e : f && g; } }",
    "enum A { B(1), C { }, D; int e; } @interface F { int g() default 1; }",
    "module a { requires b; requires transitive c; exports d to e, f; provides g.H with i.J; }",
    "interface A<B, C> extends D<B>, E { Map<B, List<C>> f = new G<>(1, \"a\" + \"b\") { }; }",
];

/// Each comment with what is around it. The last word of a `///` is as wide as that of its `//`.
const COMMENTS: [&str; 11] = [
    " /// b\n",
    "\n/// b\n",
    " /// b\n\n",
    "\n\n/// b\n\n",
    " /// b\n/// b\n",
    "\n/// b\n\n/// b\n",
    " /* c */ /// b\n",
    " /* c\n */ /// b\n",
    " /*c=*/ /// b\n",
    " /// b\n/*c\n=*/ ",
    " /*c\n=*/ /// b\n",
];

/// A comment between any two tokens gives what `//` gives there, at a width that breaks lines too.
#[test]
fn a_comment_of_three_slashes_is_laid_out_as_one_of_two() {
    let plain = |text: &str| text.replace("/// b", "// bb");
    let versions = [
        JavaVersion::JAVA_8,
        JavaVersion::JAVA_17,
        JavaVersion::JAVA_22,
    ]
    .into_iter()
    .chain([JavaVersion::JAVA_23, JavaVersion::NEWEST]);
    let mut count = 0;
    for version in versions {
        let more = FILES_BEFORE_23
            .iter()
            .filter(|_| version < JavaVersion::JAVA_23);
        for file in FILES.iter().chain(more) {
            // Java 8 has not all of it.
            let Some(whole) = tree(file, version) else {
                continue;
            };
            let tokens = whole.tokens().filter(|token| !token.is_skipped());
            let places: Vec<usize> = tokens.map(|token| token.range().to_usize().start).collect();
            for (place, comment) in places
                .iter()
                .flat_map(|place| COMMENTS.map(|comment| (*place, comment)))
            {
                let (before, after) = file.split_at(place);
                let text = [before, comment, after].concat();
                let Some(lines) = tree(&text, version) else {
                    continue;
                };
                let is_documentation = has_documentation(&lines);
                assert!(
                    !is_documentation || version >= JavaVersion::JAVA_23,
                    "{text}"
                );
                if is_documentation {
                    continue;
                }
                let line = tree(&plain(&text), version).unwrap();
                for line_width in [100, 30] {
                    let settings = FormatterSettings {
                        line_width,
                        ..FormatterSettings::default()
                    };
                    let result = formatted(&lines, &settings);
                    let right = formatted(&line, &settings);
                    assert_eq!(plain(&result), right, "{version}, {line_width}: {text}");
                    count += 1;
                }
            }
        }
    }
    assert!(count > 20_000, "{count}");
}

/// Before Java 23 a comment before a declaration is a line comment, and from then on it is documentation.
#[test]
fn a_comment_before_a_declaration_is_documentation_from_java_23() {
    for (text, before_23, from_23) in [
        (
            "class A { /// a\n int b;\n /// c\n /// d\n int e; }",
            "class A { /// a\n  int b;\n  /// c\n  /// d\n  int e;\n}\n",
            "class A {\n  /// a\n  int b;\n\n  /// c d\n  int e;\n}\n",
        ),
        (
            "class A { int b; /// a\n int c; }",
            "class A {\n  int b; /// a\n  int c;\n}\n",
            "class A {\n  int b;\n\n  /// a\n  int c;\n}\n",
        ),
        (
            "class A { void b() { if (c) d(); /// a\n class E { } } }",
            "class A {\n  void b() {\n    if (c) {\n      d(); /// a\n    }\n    class E {}\n  }\n}\n",
            "class A {\n  void b() {\n    if (c) {\n      d();\n    }\n    /// a\n    class E {}\n  }\n}\n",
        ),
        (
            "import b.B; /// a\nimport a.A;\nclass C { A a; B b; }",
            "import a.A;\nimport b.B; /// a\n\nclass C {\n  A a;\n  B b;\n}\n",
            // It would document the class after the last import.
            "import b.B; /// a\nimport a.A;\n\nclass C {\n  A a;\n  B b;\n}\n",
        ),
    ] {
        assert_eq!(formatted_at(text, JavaVersion::JAVA_22), before_23);
        assert_eq!(formatted_at(text, JavaVersion::JAVA_23), from_23);
    }
}

/// The comments of imports go where those of `//` go, but for one that would come to document something.
#[test]
fn a_comment_among_the_imports_goes_with_its_import() {
    let class = "class C {\n  A a;\n  B b;\n}\n";
    for (text, result) in [
        (
            "/// a\nimport b.B;\n/// b\nimport a.A; /// c\n\n",
            "/// b\nimport a.A; /// c\n/// a\nimport b.B;\n\n",
        ),
        (
            "/// a\n\nimport b.B;\nimport a.A; /// b\n/* c */\nimport a.D;\n",
            // The comment above an import that is left out goes with the one before it in the file.
            "/// a\n\nimport a.A; /// b\n/* c */\nimport b.B;\n\n",
        ),
    ] {
        let result = format!("{result}{class}");
        assert_eq!(
            formatted_at(&format!("{text}{class}"), JavaVersion::JAVA_22),
            result
        );
    }
    // A `;` that stays because of the comment.
    let text = format!("import b.B;\nimport a.A; /// a\n;\n\n{class}");
    assert_eq!(formatted_at(&text, JavaVersion::JAVA_23), text);
    // Those that are in order already stay at Java 23 too.
    let text = "import a.A; /// a\n/// b\nimport b.B;\n\nclass C {\n  A a;\n  B b;\n}\n";
    assert_eq!(formatted_at(text, JavaVersion::JAVA_23), text);
}

/// White space that ends a line stays only where Markdown reads it, which is in documentation.
#[test]
fn white_space_that_ends_a_comment_stays_only_in_documentation() {
    let text = "/// a  \n/// b \\ \nclass A {\n  int b; /// 1. \n}\n\n/// c  \n";
    let documentation = "/// a  \n/// b \\ \nclass A {\n  int b; /// 1.\n}\n\n/// c\n";
    let none = "/// a\n/// b \\\nclass A {\n  int b; /// 1.\n}\n\n/// c\n";
    for (version, result) in [
        (JavaVersion::JAVA_8, none),
        (JavaVersion::JAVA_22, none),
        (JavaVersion::JAVA_23, documentation),
        (JavaVersion::NEWEST, documentation),
    ] {
        assert_eq!(formatted_at(text, version), result);
    }
    let [before, after] = [text, none].map(|text| tree(text, JavaVersion::JAVA_23).unwrap());
    assert!(kept(&before, &after, &FormatterSettings::default()).is_err());
}

/// The two spaces that end the first comment would be a line break in documentation, and keep the space that
/// ends the second. Neither says anything here, and the layout parts the two, or a range has only one.
#[test]
fn white_space_does_not_depend_on_the_comment_above() {
    for (text, result) in [
        (
            "class A {\n  void b() {} /// a  \n  /// c() \n  { }\n}\n",
            "class A {\n  void b() {} /// a\n\n  /// c()\n  {\n  }\n}\n",
        ),
        (
            "class A { void b() { if (c) d(); /// a  \n/// see c() \nd(); } }\n",
            "class A {\n  void b() {\n    if (c) {\n      d(); /// a\n    }\n    /// see c()\n    d();\n  }\n}\n",
        ),
        (
            "import b.B; /// a  \n/// c() \nimport a.A;\nimport c.D;\nclass E {\n  A a;\n  B b;\n  D d;\n}\n",
            "/// c()\nimport a.A;\nimport b.B; /// a\nimport c.D;\n\nclass E {\n  A a;\n  B b;\n  D d;\n}\n",
        ),
        (
            "class A { int b;///a  \n /// > \n\n /// a\n int c; }\n",
            "class A {\n  int b; ///a\n\n  /// >\n\n  /// a\n  int c;\n}\n",
        ),
        (
            "package a; /// a  \n/// c() \n/** d */ class A {}\n",
            "package a; /// a\n\n/// c()\n/** d */\nclass A {}\n",
        ),
    ] {
        assert_eq!(formatted_at(text, JavaVersion::JAVA_23), result, "{text}");
        let before = tree(text, JavaVersion::JAVA_23).unwrap();
        let settings = FormatterSettings::default();
        for (start, _) in text.match_indices('\n') {
            let ends = [start, text.len()].map(|at| Offset::from_usize(at).unwrap());
            let range = TextRange::new(ends[0], ends[1]).unwrap();
            let edits = format_ranges(&before, &settings, &[range]).unwrap();
            let part = apply_edits(text, &edits).unwrap();
            let after = tree(&part, JavaVersion::JAVA_23).unwrap();
            assert_eq!(kept(&before, &after, &settings), Ok(()), "{part}");
            assert_eq!(formatted(&after, &settings), result);
        }
    }
}

/// In a file with an escape, each `///` is laid out as documentation. The lines around the escape stay as
/// written, because another line end there would change which of them are one comment.
#[test]
fn each_comment_counts_as_documentation_in_a_file_with_an_escape() {
    for (text, result) in [
        (
            "class A { ///\n§0020\n///\nint b; }\n",
            "class A {\n  ///\n§0020\n///\n  int b;\n}\n",
        ),
        (
            "class A { void b() { if (c) §0020\n/// d  \ne(); } }\n",
            "class A {\n  void b() {\n    if (c)§0020 {\n      /// d  \n      e();\n    }\n  }\n}\n",
        ),
        (
            "class A { int b;§0020\n/// c\n;\n/// d\n}\n",
            "class A {\n  int b;§0020\n  /// c\n  /// d\n}\n",
        ),
    ] {
        let formatted = formatted_at(text, JavaVersion::JAVA_23);
        assert_eq!(formatted.replace("\\u", "§"), result);
    }
}

/// The JDK takes two `///` lines for one comment when exactly one line end is between them, written out or as
/// an escape. So the layout may neither add one beside the escape nor leave one out.
#[test]
fn an_escape_between_two_lines_leaves_them_as_they_are() {
    for version in [JavaVersion::JAVA_23, JavaVersion::NEWEST] {
        for lines in [
            "/// t§000a /// U",
            "/// t§000d/// U\n/// v",
            "/// t§000a\n/// U",
            "/// t\n§0020\n/// U",
            "/// t\n §0020/// U",
            "/// t\n\n/// U§000a /// v",
            "//// t§000a /// U",
            // The two spaces above keep the space that ends the line below them.
            "/// c5 1.  §000a /// c6 > ",
        ] {
            for text in [
                format!("{lines}\npackage a;\n"),
                format!("{lines}\nclass A {{}}\n"),
                format!("{lines}\nmodule a {{}}\n"),
                format!("class A {{\n  {lines}\n  int a;\n}}\n"),
                format!("class A {{\n  {lines}\n  void a() {{}}\n}}\n"),
            ] {
                let formatted = formatted_at(&text, version);
                assert_eq!(formatted.replace("\\u", "§"), text);
            }
        }
    }
    // The empty line stays where the last of the lines starts one, as without the banner before them.
    let banner = "class A { //// a§000a /// b\n  /// c\n\n}\n";
    let formatted = formatted_at(banner, JavaVersion::JAVA_23);
    assert_eq!(formatted.replace("\\u", "§"), banner);
    // What is around the lines is laid out as ever.
    let text = "class A { int a; /// t§000a /// U  \n\n\n int b ; }";
    let result = "class A {\n  int a;\n\n  /// t§000a /// U  \n\n  int b;\n}\n";
    let formatted = formatted_at(text, JavaVersion::JAVA_23);
    assert_eq!(formatted.replace("\\u", "§"), result);
}

/// From Java 23 a `///` holds the `;` after it, and would no longer do so in the braces of the statement
/// before it.
#[test]
fn a_comment_that_holds_a_semicolon_stays_beside_it() {
    let method =
        |statements: &str| format!("class A {{\n  void a() {{\n    {statements}\n  }}\n}}\n");
    for (text, before_23, from_23) in [
        (
            "if (b) c(); /// d\n ; int e;",
            "if (b) {\n      c(); /// d\n    }\n    int e;",
            "if (b) {\n      c();\n    } /// d\n    ;\n    int e;",
        ),
        (
            "while (b) c(); /// d\n /* e */ ; class F {}",
            "while (b) {\n      c(); /// d\n    }\n    /* e */ class F {}",
            "while (b) {\n      c();\n    } /// d\n    /* e */ ;\n    class F {}",
        ),
        (
            "if (b) c(); /// d\n int e;",
            "if (b) {\n      c(); /// d\n    }\n    int e;",
            "if (b) {\n      c(); /// d\n    }\n    int e;",
        ),
    ] {
        let text = method(text);
        assert_eq!(formatted_at(&text, JavaVersion::JAVA_22), method(before_23));
        assert_eq!(formatted_at(&text, JavaVersion::JAVA_23), method(from_23));
    }
}

/// Before Java 23 a `///` keeps neither a `;` after it nor an import that only it names. From then on it can
/// be documentation, and keeps both.
#[test]
fn a_comment_keeps_a_semicolon_and_an_import_from_java_23() {
    for (text, before_23) in [
        (
            "class A {\n  int b;\n  /// c\n  ;\n\n  int d;\n}\n",
            "class A {\n  int b;\n  /// c\n\n  int d;\n}\n",
        ),
        (
            "import a.A;\n\n/// [A]\nclass B {}\n",
            "/// [A]\nclass B {}\n",
        ),
        ("import a.A;\n\nclass B {} /// A\n", "class B {} /// A\n"),
    ] {
        for version in [JavaVersion::JAVA_8, JavaVersion::JAVA_22] {
            assert_eq!(formatted_at(text, version), before_23);
        }
        assert_eq!(formatted_at(text, JavaVersion::JAVA_23), text);
        // The check refuses at Java 23 what it takes before.
        let [before, after] = [text, before_23].map(|text| tree(text, JavaVersion::JAVA_23));
        let is_kept = kept(
            &before.unwrap(),
            &after.unwrap(),
            &FormatterSettings::default(),
        );
        assert!(is_kept.is_err(), "{text}");
    }
}

/// From Java 23 it moves with its import where the declaration after the imports has documentation, or none
/// is there.
#[test]
fn a_comment_after_the_last_import_may_come_before_documentation() {
    for rest in ["", "\n/// d\nclass C {}\n", "\n/** d */\nclass C {}\n"] {
        let text = format!("import b.*; /// b\nimport a.*;\n{rest}");
        let result = format!("import a.*;\nimport b.*; /// b\n{rest}");
        assert_eq!(formatted_at(&text, JavaVersion::JAVA_23), result);
    }
    let text = "import b.*; /// b\nimport a.*;\n\nclass C {}\n";
    assert_eq!(formatted_at(text, JavaVersion::JAVA_23), text);
}

#[test]
fn a_long_comment_is_cut_without_losing_any_of_it() {
    let words = "word ".repeat(18);
    for comment in [
        // Slashes that are escapes make it a `///` line, which is not cut.
        format!("//§002f {words}{words}"),
        format!("// {words}abc \u{a0}def ghi jkl mno"),
        format!("// {words}abc\u{a0} def ghi jkl mno"),
        format!("// {words}abc\t def ghi jkl mno"),
        format!("// {words}abc  def ghi jkl mno"),
    ] {
        let result = formatted_at(
            &format!("class A {{\n  {comment}\n  int a;\n}}\n"),
            JavaVersion::NEWEST,
        );
        let kept = |text: &str| {
            let text = text.replace('§', "\\u").replace("//", "");
            text.split([' ', '\t', '\n']).collect::<String>()
        };
        assert!(kept(&result).contains(&kept(&comment)), "{result}");
    }
}
