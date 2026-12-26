//! The tree and the errors of Java written by hand. What is said of javac was seen by running the
//! javac of each version from 8 to 27.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose texts can always be parsed"
)]
#![expect(
    clippy::needless_raw_string_hashes,
    reason = "expect-test writes a snapshot like this"
)]

mod comments;
mod expressions;
mod lambdas;
mod members;
mod modules;
mod patterns;
mod recovery;
mod statements;
mod type_declarations;

use std::fmt::Write as _;
use std::sync::Arc;

use expect_test::{Expect, expect};
use ferrocup_java_parser::{Construct, Parsed, SyntaxErrorKind, parse};
use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, check};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

fn parsed(text: &str, version: JavaVersion) -> Parsed {
    let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
    let parsed = parse(&text, version).unwrap();
    assert_eq!(check(&parsed.tree), Ok(()));
    parsed
}

/// Texts with the shapes of their trees, and their errors, at the newest version.
fn shapes(texts: &[&str]) -> String {
    let mut all = String::new();
    for text in texts {
        writeln!(all, "{text}").unwrap();
        let tree = parsed(text, JavaVersion::NEWEST).tree;
        writeln!(all, "  {}", shape(SyntaxElement::Node(tree.root()))).unwrap();
        for error in errors(text, JavaVersion::NEWEST).lines() {
            writeln!(all, "  {error}").unwrap();
        }
    }
    all
}

/// The errors, one on each line.
fn errors(text: &str, version: JavaVersion) -> String {
    let mut lines = String::new();
    for error in parsed(text, version).errors {
        writeln!(lines, "{}: {}", error.range, error.kind).unwrap();
    }
    lines
}

/// Compares the tree of a text and its errors, at the newest version.
fn reads(text: &str, expected: &Expect) {
    let tree = parsed(text, JavaVersion::NEWEST).tree;
    expected.assert_eq(&format!("{tree:?}{}", errors(text, JavaVersion::NEWEST)));
}

/// Compares the errors of some texts, at the newest version.
fn reports(texts: &[&str], expected: &Expect) {
    let mut all = String::new();
    for text in texts {
        writeln!(all, "{text}\n{}", errors(text, JavaVersion::NEWEST)).unwrap();
    }
    expected.assert_eq(&all);
}

/// The shape of what is in a tree: each node as its kind and what it holds, and each token as its
/// text, after its kind when that is of a word that is a keyword only in some places.
fn shape(element: SyntaxElement<'_>) -> String {
    match element {
        SyntaxElement::Token(token) if token.kind().is_contextual_keyword() => {
            format!("{:?}:{}", token.kind(), token.text())
        }
        SyntaxElement::Token(token) => token.text().to_owned(),
        SyntaxElement::Node(node) => {
            let inside: Vec<_> = node
                .children_with_tokens()
                .filter(|child| !child.kind().is_skipped() && child.kind() != SyntaxKind::Eof)
                .map(shape)
                .collect();
            format!("{:?}({})", node.kind(), inside.join(" "))
        }
    }
}

/// Compares the shapes of what some texts hold and their errors, at the newest version.
fn has_shapes(texts: &[&str], expected: &Expect) {
    let mut all = String::new();
    for text in texts {
        writeln!(all, "{text}").unwrap();
        for node in parsed(text, JavaVersion::NEWEST).tree.root().children() {
            writeln!(all, "  {}", shape(SyntaxElement::Node(node))).unwrap();
        }
        for error in errors(text, JavaVersion::NEWEST).lines() {
            writeln!(all, "  {error}").unwrap();
        }
    }
    expected.assert_eq(&all);
}

/// Checks that a text has no error up to a version, and one from the version after it.
fn is_refused_from(text: &str, first: JavaVersion) {
    for version in JavaVersion::all() {
        let errors = parsed(text, version).errors;
        assert_eq!(
            errors.len(),
            usize::from(version >= first),
            "{text:?} at {version}: {errors:?}"
        );
    }
}

#[test]
fn declarations() {
    reads(
        "/** A. */\npackage a . b;\n\nimport c.D; // d\nimport static e.F.*;\nimport module g;\n",
        &expect![[r#"
            CompilationUnit@0..81
              DocComment@0..9 "/** A. */"
              LineTerminator@9..10 "\n"
              PackageDecl@10..24
                PackageKw@10..17 "package"
                Whitespace@17..18 " "
                Name@18..23
                  Identifier@18..19 "a"
                  Whitespace@19..20 " "
                  Dot@20..21 "."
                  Whitespace@21..22 " "
                  Identifier@22..23 "b"
                Semi@23..24 ";"
              LineTerminator@24..25 "\n"
              LineTerminator@25..26 "\n"
              ImportDecl@26..37
                ImportKw@26..32 "import"
                Whitespace@32..33 " "
                Name@33..36
                  Identifier@33..34 "c"
                  Dot@34..35 "."
                  Identifier@35..36 "D"
                Semi@36..37 ";"
              Whitespace@37..38 " "
              LineComment@38..42 "// d"
              LineTerminator@42..43 "\n"
              ImportDecl@43..63
                ImportKw@43..49 "import"
                Whitespace@49..50 " "
                StaticKw@50..56 "static"
                Whitespace@56..57 " "
                Name@57..60
                  Identifier@57..58 "e"
                  Dot@58..59 "."
                  Identifier@59..60 "F"
                Dot@60..61 "."
                Star@61..62 "*"
                Semi@62..63 ";"
              LineTerminator@63..64 "\n"
              ImportDecl@64..80
                ImportKw@64..70 "import"
                Whitespace@70..71 " "
                ModuleKw@71..77 "module"
                Whitespace@77..78 " "
                Name@78..79
                  Identifier@78..79 "g"
                Semi@79..80 ";"
              LineTerminator@80..81 "\n"
              Eof@81..81 ""
        "#]],
    );
}

#[test]
fn an_empty_file() {
    reads(
        "",
        &expect![[r#"
        CompilationUnit@0..0
          Eof@0..0 ""
    "#]],
    );
    reads(
        "// a\n",
        &expect![[r#"
        CompilationUnit@0..5
          LineComment@0..4 "// a"
          LineTerminator@4..5 "\n"
          Eof@5..5 ""
    "#]],
    );
}

#[test]
fn module_is_a_name_unless_a_name_comes_after_it() {
    reads(
        "import module.*;import module.a;import static module.a;import module module;",
        &expect![[r#"
            CompilationUnit@0..76
              ImportDecl@0..16
                ImportKw@0..6 "import"
                Whitespace@6..7 " "
                Name@7..13
                  Identifier@7..13 "module"
                Dot@13..14 "."
                Star@14..15 "*"
                Semi@15..16 ";"
              ImportDecl@16..32
                ImportKw@16..22 "import"
                Whitespace@22..23 " "
                Name@23..31
                  Identifier@23..29 "module"
                  Dot@29..30 "."
                  Identifier@30..31 "a"
                Semi@31..32 ";"
              ImportDecl@32..55
                ImportKw@32..38 "import"
                Whitespace@38..39 " "
                StaticKw@39..45 "static"
                Whitespace@45..46 " "
                Name@46..54
                  Identifier@46..52 "module"
                  Dot@52..53 "."
                  Identifier@53..54 "a"
                Semi@54..55 ";"
              ImportDecl@55..76
                ImportKw@55..61 "import"
                Whitespace@61..62 " "
                ModuleKw@62..68 "module"
                Whitespace@68..69 " "
                Name@69..75
                  Identifier@69..75 "module"
                Semi@75..76 ";"
              Eof@76..76 ""
        "#]],
    );
}

#[test]
fn a_word_that_is_a_keyword_elsewhere_is_a_name() {
    for text in [
        "package record;",
        "import record.sealed;",
        "import a.yield.var;",
    ] {
        assert_eq!(errors(text, JavaVersion::NEWEST), "", "{text}");
    }
}

#[test]
fn a_declaration_that_lacks_something() {
    reports(
        &[
            "package;",
            "package a",
            "package a.;",
            "package a.*;",
            "import;",
            "import a;",
            "import static a;",
            "import module;",
            "import a.",
            "import .a;",
            "import *;",
            "import a.*.b;",
            "import a.this;",
            "import a.this",
            "import module a.*;",
            "import static module a;",
            "import a.b",
        ],
        &expect![[r#"
            package;
            7..7: expected a name

            package a
            9..9: expected `;`

            package a.;
            10..10: expected a name

            package a.*;
            9..9: expected `;`

            import;
            6..6: expected a name

            import a;
            8..8: expected `.`

            import static a;
            15..15: expected `.`

            import module;
            13..13: expected `.`

            import a.
            9..9: expected a name

            import .a;
            6..6: expected a name

            import *;
            6..6: expected a name

            import a.*.b;
            10..10: expected `;`

            import a.this;
            9..9: expected a name

            import a.this
            9..9: expected a name

            import module a.*;
            15..15: expected `;`

            import static module a;
            20..20: expected `.`

            import a.b
            10..10: expected `;`

        "#]],
    );
}

#[test]
fn what_is_left_out_of_a_declaration() {
    reads(
        "import a.b c(;); import d.e;\nimport f.g h\nimport i.j;",
        &expect![[r#"
            CompilationUnit!@0..53
              ImportDecl!@0..16
                ImportKw@0..6 "import"
                Whitespace@6..7 " "
                Name@7..10
                  Identifier@7..8 "a"
                  Dot@8..9 "."
                  Identifier@9..10 "b"
                Whitespace@10..11 " "
                Error!@11..15
                  Identifier@11..12 "c"
                  LParen@12..13 "("
                  Semi@13..14 ";"
                  RParen@14..15 ")"
                Semi@15..16 ";"
              Whitespace@16..17 " "
              ImportDecl@17..28
                ImportKw@17..23 "import"
                Whitespace@23..24 " "
                Name@24..27
                  Identifier@24..25 "d"
                  Dot@25..26 "."
                  Identifier@26..27 "e"
                Semi@27..28 ";"
              LineTerminator@28..29 "\n"
              ImportDecl!@29..41
                ImportKw@29..35 "import"
                Whitespace@35..36 " "
                Name@36..39
                  Identifier@36..37 "f"
                  Dot@37..38 "."
                  Identifier@38..39 "g"
                Whitespace@39..40 " "
                Error!@40..41
                  Identifier@40..41 "h"
              LineTerminator@41..42 "\n"
              ImportDecl@42..53
                ImportKw@42..48 "import"
                Whitespace@48..49 " "
                Name@49..52
                  Identifier@49..50 "i"
                  Dot@50..51 "."
                  Identifier@51..52 "j"
                Semi@52..53 ";"
              Eof@53..53 ""
            10..10: expected `;`
            39..39: expected `;`
        "#]],
    );
}

#[test]
fn what_is_no_declaration() {
    reads(
        "import a.b; ) class A { ; } import c.d; + package e;",
        &expect![[r#"
            CompilationUnit!@0..52
              ImportDecl@0..11
                ImportKw@0..6 "import"
                Whitespace@6..7 " "
                Name@7..10
                  Identifier@7..8 "a"
                  Dot@8..9 "."
                  Identifier@9..10 "b"
                Semi@10..11 ";"
              Whitespace@11..12 " "
              Error!@12..13
                RParen@12..13 ")"
              Whitespace@13..14 " "
              ClassDecl@14..27
                ClassKw@14..19 "class"
                Whitespace@19..20 " "
                Identifier@20..21 "A"
                Whitespace@21..22 " "
                ClassBody@22..27
                  LBrace@22..23 "{"
                  Whitespace@23..24 " "
                  Semi@24..25 ";"
                  Whitespace@25..26 " "
                  RBrace@26..27 "}"
              Whitespace@27..28 " "
              ImportDecl@28..39
                ImportKw@28..34 "import"
                Whitespace@34..35 " "
                Name@35..38
                  Identifier@35..36 "c"
                  Dot@36..37 "."
                  Identifier@37..38 "d"
                Semi@38..39 ";"
              Whitespace@39..40 " "
              Error!@40..52
                Plus@40..41 "+"
                Whitespace@41..42 " "
                PackageKw@42..49 "package"
                Whitespace@49..50 " "
                Identifier@50..51 "e"
                Semi@51..52 ";"
              Eof@52..52 ""
            12..13: expected a declaration, found `)`
            28..34: an import cannot come after a declaration
            40..41: expected a declaration, found `+`
        "#]],
    );
}

#[test]
fn an_error_of_the_lexer_is_not_reported_again() {
    reports(
        &[
            "import a.#b;",
            "import a.'';",
            "import a.b #",
            "/* a",
            "import a.b; #",
        ],
        &expect![[r#"
            import a.#b;
            9..10: unexpected characters

            import a.'';
            9..11: a character literal cannot be empty

            import a.b #
            11..12: unexpected characters

            /* a
            0..2: this comment has no closing `*/`

            import a.b; #
            12..13: unexpected characters

        "#]],
    );
}

/// Code that shows a construct. `_` is a name at Java 8, and `var` at Java 8 and 9.
fn uses(construct: Construct) -> &'static str {
    match construct {
        Construct::TextBlock => "\"\"\"\na\"\"\"",
        Construct::SpaceEscape => "\"\\s\"",
        Construct::PrivateInterfaceMethod => "interface A { private void b() {} }",
        Construct::StaticMemberOfInnerClass => "class A { class B { static void c() {} } }",
        Construct::ResourceThatIsAVariable => "class A { { try (a) {} } }",
        Construct::VarLambdaParameter => "class A { B a = (var b) -> c; }",
        Construct::SwitchExpression => "class A { int a = switch (b) { default: yield 1; }; }",
        Construct::CompactSourceFile => "int a;",
        Construct::ModuleDeclaration => "module a { }",
        Construct::PatternAfterInstanceof => "class A { boolean a = b instanceof C c; }",
        Construct::RecordPattern => "class A { boolean a = b instanceof C(D d); }",
        Construct::PatternInSwitch => "class A { { switch (a) { case B b: } } }",
        Construct::CaseNull => "class A { { switch (a) { case null: } } }",
        Construct::SwitchRule => "class A { { switch (a) { case 1 -> {} } } }",
        Construct::SeveralConstants => "class A { { switch (a) { case 1, 2: } } }",
        Construct::Record => "record A() {}",
        Construct::LocalEnum => "class A { { enum B {} } }",
        Construct::LocalInterface => "class A { { interface B {} } }",
        Construct::SealedClass => "sealed class A permits B {}",
        Construct::UnnamedVariable => "class A { { int _ = 1; } }",
        Construct::ModuleImport => "import module a;",
        Construct::InferredAnonymousClass => "class A { B<C> a = new B<>() {}; }",
        Construct::StatementBeforeConstructorCall => "class A { A() { int a; this(1); } }",
    }
}

#[test]
fn a_construct_needs_the_first_version_that_has_it() {
    for &construct in Construct::ALL {
        for version in JavaVersion::all() {
            let needed: Vec<_> = parsed(uses(construct), version)
                .errors
                .into_iter()
                .filter(|error| matches!(error.kind, SyntaxErrorKind::NeedsVersion { .. }))
                .collect();
            let is_name = match construct {
                Construct::UnnamedVariable => version == JavaVersion::JAVA_8,
                Construct::VarLambdaParameter => version < JavaVersion::JAVA_10,
                _ => false,
            };
            if is_name || version >= construct.first_version() {
                assert_eq!(needed, [], "{construct:?} at {version}");
                continue;
            }
            let [error] = needed[..] else {
                panic!("{construct:?} at {version}: {needed:?}")
            };
            // For a token, the version is the lexer's.
            assert_eq!(
                error.kind,
                SyntaxErrorKind::NeedsVersion {
                    construct,
                    version: construct.first_version()
                }
            );
        }
    }
}

#[test]
fn a_construct_is_reported_once_in_a_file() {
    let text = "import module a;\nimport module b;\nimport c.D;";
    expect![[r#"
        7..13: a module import needs Java 25
    "#]]
    .assert_eq(&errors(text, JavaVersion::JAVA_24));
    // It is no error in the shape of the file, so the tree has no mark.
    assert!(!parsed(text, JavaVersion::JAVA_24).tree.has_errors());
    let tokens = "import a.b;\n\"\"\"\n \\s\\s\"\"\"; \"\"\"\n\"\"\"; '\\s';";
    expect![[r#"
        12..15: a text block needs Java 15
        17..19: the escape sequence `\s` needs Java 15
        26..33: expected a declaration, found a text block
        35..39: expected a declaration, found a character literal
    "#]]
    .assert_eq(&errors(tokens, JavaVersion::JAVA_11));
}

#[test]
fn a_mistake_at_a_newer_token_is_hidden_only_where_the_token_is_reported() {
    let block = "\"\"\"\n\"\"\"";
    let text = format!("import a.b {block};\nimport c.d {block};");
    expect![[r#"
        11..14: a text block needs Java 15
        30..30: expected `;`
    "#]]
    .assert_eq(&errors(&text, JavaVersion::JAVA_14));
}

#[test]
fn a_mistake_after_a_newer_construct_is_an_error_of_its_own() {
    expect![[r#"
        7..13: a module import needs Java 25
        15..15: expected `;`
        31..31: expected `;`
    "#]]
    .assert_eq(&errors(
        "import module a import module b.*;",
        JavaVersion::JAVA_17,
    ));
}

#[test]
fn a_semicolon_before_an_import() {
    for text in [
        "package a;;import b.C;",
        ";import b.C;",
        "import b.C;;;import d.E;",
    ] {
        is_refused_from(text, JavaVersion::JAVA_21);
    }
    for text in [";;", "import b.C;;", "package a;;"] {
        assert_eq!(errors(text, JavaVersion::NEWEST), "", "{text}");
    }
    reports(
        &[
            "import a.b;; ;import c.d;",
            "a;import c.d;",
            "import a;import c.d;",
        ],
        &expect![[r#"
            import a.b;; ;import c.d;
            11..12: a `;` on its own cannot stand before an import

            a;import c.d;
            0..1: expected a declaration, found a name

            import a;import c.d;
            8..8: expected `.`

        "#]],
    );
}

#[test]
fn an_underscore_is_a_name_at_java_8_alone() {
    for text in [
        "import _.a;",
        "import a._;",
        "package _;",
        "@_ package a;",
        "@A(_) package a;",
        "@A(_ = 1) package a;",
    ] {
        is_refused_from(text, JavaVersion::JAVA_9);
    }
    reads(
        "import a._;",
        &expect![[r#"
        CompilationUnit@0..11
          ImportDecl@0..11
            ImportKw@0..6 "import"
            Whitespace@6..7 " "
            Name@7..10
              Identifier@7..8 "a"
              Dot@8..9 "."
              Underscore@9..10 "_"
            Semi@10..11 ";"
          Eof@11..11 ""
        9..10: `_` is a keyword, and cannot be a name
    "#]],
    );
}

#[test]
fn a_ctrl_z_at_the_end_of_a_file() {
    let escape = |digits: &str| format!("\\u{digits}");
    for text in [
        format!("import a.b;{}", escape("001a")),
        format!("import a.b; {}{}", escape("0020"), escape("u001A")),
        escape("001a"),
    ] {
        is_refused_from(&text, JavaVersion::JAVA_27);
    }
    // As a byte it is accepted at every version, and so is an escape inside a comment. Another escape
    // may end the file at every version too.
    for text in [
        "import a.b;\u{1A}".to_owned(),
        format!("import a.b; //{}", escape("001a")),
        format!("import a.b;{}", escape("0020")),
    ] {
        for version in JavaVersion::all() {
            assert_eq!(errors(&text, version), "", "{text:?} at {version}");
        }
    }
    let text = format!("import a.b; {}", escape("001a"));
    expect![[r#"
        12..18: a Ctrl-Z written as a Unicode escape cannot end a file
    "#]]
    .assert_eq(&errors(&text, JavaVersion::NEWEST));
}

#[test]
fn annotations_before_a_package() {
    has_shapes(
        &[
            "@A package a;",
            "@A @b . C() @D package a; import b.C;",
            "@A(b) package a;",
            "@A(b = \"c\", d = 'e', f = @G) package a;",
            "@A({1, 2L, true,}) @A({}) @A({,}) package a;",
            "@A({@B, {null, 1.0f}}) package a;",
            // javac's parser takes any mix, and refuses this later.
            "@A(b, c = 1.0, d) package a;",
            "@var @record package a;",
        ],
        &expect![[r#"
            @A package a;
              PackageDecl(Annotation(@ Name(A)) package Name(a) ;)
            @A @b . C() @D package a; import b.C;
              PackageDecl(Annotation(@ Name(A)) Annotation(@ Name(b . C) AnnotationArguments(( ))) Annotation(@ Name(D)) package Name(a) ;)
              ImportDecl(import Name(b . C) ;)
            @A(b) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( NameExpr(b) ))) package Name(a) ;)
            @A(b = "c", d = 'e', f = @G) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( ElementPair(b = LiteralExpr("c")) , ElementPair(d = LiteralExpr('e')) , ElementPair(f = Annotation(@ Name(G))) ))) package Name(a) ;)
            @A({1, 2L, true,}) @A({}) @A({,}) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( ElementArray({ LiteralExpr(1) , LiteralExpr(2L) , LiteralExpr(true) , }) ))) Annotation(@ Name(A) AnnotationArguments(( ElementArray({ }) ))) Annotation(@ Name(A) AnnotationArguments(( ElementArray({ , }) ))) package Name(a) ;)
            @A({@B, {null, 1.0f}}) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( ElementArray({ Annotation(@ Name(B)) , ElementArray({ LiteralExpr(null) , LiteralExpr(1.0f) }) }) ))) package Name(a) ;)
            @A(b, c = 1.0, d) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( NameExpr(b) , ElementPair(c = LiteralExpr(1.0)) , NameExpr(d) ))) package Name(a) ;)
            @var @record package a;
              PackageDecl(Annotation(@ Name(var)) Annotation(@ Name(record)) package Name(a) ;)
        "#]],
    );
}

#[test]
fn an_annotation_that_lacks_something() {
    has_shapes(
        &[
            "@ package a;",
            "@1 package a;",
            "@A. package a;",
            "@A( package a;",
            "@A(b package a;",
            "@A(,) package a;",
            "@A(b,) package a;",
            "@A({b,,}) package a;",
            "@A({b c}) package a;",
            "@A({b) package a;",
            "@A(b = ) package a;",
            "@A(= b) package a;",
            "@A(b = c = d) package a;",
            "@A(@B = c) package a;",
            "@A(b;",
            "@A(;) package a;",
            "@A(b ;) package a;",
            "@A({b ;}) package a;",
            "@A(]) package a;",
            "@A(b }) package a;",
            "@A(@B(};]) @C) package a;",
        ],
        &expect![[r#"
            @ package a;
              Error(Modifiers(Annotation(@)))
              Error(package a ;)
              1..1: expected a name
            @1 package a;
              Error(Modifiers(Annotation(@)))
              Error(1 package a ;)
              1..1: expected a name
            @A. package a;
              Error(Modifiers(Annotation(@ Name(A .))))
              Error(package a ;)
              3..3: expected a name
            @A( package a;
              Error(Modifiers(Annotation(@ Name(A) AnnotationArguments(( Error(package a)))))
              4..11: expected a value, found `package`
            @A(b package a;
              Error(Modifiers(Annotation(@ Name(A) AnnotationArguments(( NameExpr(b) Error(package a)))))
              5..12: expected `)`, found `package`
            @A(,) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( , ))) package Name(a) ;)
              3..3: expected a value
              4..4: expected a value
            @A(b,) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( NameExpr(b) , ))) package Name(a) ;)
              5..5: expected a value
            @A({b,,}) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( ElementArray({ NameExpr(b) , , }) ))) package Name(a) ;)
              6..6: expected a value
            @A({b c}) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( ElementArray({ NameExpr(b) NameExpr(c) }) ))) package Name(a) ;)
              5..5: expected `,`
            @A({b) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( ElementArray({ NameExpr(b)) ))) package Name(a) ;)
              5..5: expected `}`
            @A(b = ) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( ElementPair(b =) ))) package Name(a) ;)
              6..6: expected a value
            @A(= b) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( Error(= b) ))) package Name(a) ;)
              3..4: expected a value, found `=`
            @A(b = c = d) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( ElementPair(b = NameExpr(c)) Error(= d) ))) package Name(a) ;)
              9..10: expected `)`, found `=`
            @A(@B = c) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( Annotation(@ Name(B)) Error(= c) ))) package Name(a) ;)
              6..7: expected `)`, found `=`
            @A(b;
              Error(Modifiers(Annotation(@ Name(A) AnnotationArguments(( NameExpr(b)))))
              4..4: expected `)`
            @A(;) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( Error(;) ))) package Name(a) ;)
              3..4: expected `)`, found `;`
            @A(b ;) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( NameExpr(b) Error(;) ))) package Name(a) ;)
              5..6: expected `)`, found `;`
            @A({b ;}) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( ElementArray({ NameExpr(b) Error(;) }) ))) package Name(a) ;)
              6..7: expected `}`, found `;`
            @A(]) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( Error(]) ))) package Name(a) ;)
              3..4: expected `)`, found `]`
            @A(b }) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( NameExpr(b) Error(}) ))) package Name(a) ;)
              5..6: expected `)`, found `}`
            @A(@B(};]) @C) package a;
              PackageDecl(Annotation(@ Name(A) AnnotationArguments(( Annotation(@ Name(B) AnnotationArguments(( Error(} ; ]) ))) Annotation(@ Name(C)) ))) package Name(a) ;)
              6..7: expected `)`, found `}`
              10..10: expected `,`
        "#]],
    );
}

#[test]
fn an_annotation_that_is_not_before_a_package() {
    has_shapes(
        &[
            "@A import b.C;",
            "@A; package a;",
            "import a.B; @A package a;",
            "@A public package a;",
            "@A<B> package a;",
        ],
        &expect![[r#"
            @A import b.C;
              Error(Modifiers(Annotation(@ Name(A))))
              ImportDecl(import Name(b . C) ;)
              2..2: expected a declaration
            @A; package a;
              Error(Modifiers(Annotation(@ Name(A))))
              Error(package a ;)
              2..2: expected a declaration
              4..11: expected a declaration, found `package`
            import a.B; @A package a;
              ImportDecl(import Name(a . B) ;)
              Error(Modifiers(Annotation(@ Name(A))))
              Error(package a ;)
              14..14: expected a declaration
            @A public package a;
              Error(Modifiers(Annotation(@ Name(A)) public))
              Error(package a ;)
              9..9: expected a declaration
            @A<B> package a;
              Error(Modifiers(Annotation(@ Name(A))) TypeParameters(< TypeParameter(B) >))
              Error(package a ;)
              5..5: expected a type
        "#]],
    );
}
