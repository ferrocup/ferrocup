//! Pairs of files that the check has to refuse or to take.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose texts can always be parsed"
)]

use std::sync::Arc;

use ferrocup_config::{FormatterSettings, LineEnding};
use ferrocup_java_format_check::{Difference, kept};
use ferrocup_java_lexer::lex;
use ferrocup_java_parser::{STACK_SIZE, parse};
use ferrocup_java_syntax::{SyntaxKind, SyntaxTree, TreeBuilder};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

/// The text of a file, in which `§` stands for a backslash and a `u`, so that no Unicode escape is
/// written here.
fn source(text: &str) -> Arc<SourceText> {
    Arc::new(SourceText::from_string(text.replace('§', "\\u")).unwrap())
}

/// The version that a file is read as. From Java 27, a Ctrl-Z that ends a file may be no escape.
const VERSION: JavaVersion = JavaVersion::JAVA_26;

/// The tree of a file, or its errors.
fn tree(text: &str) -> Result<SyntaxTree, String> {
    let parsed = parse(&source(text), VERSION).unwrap();
    if parsed.errors.is_empty() {
        Ok(parsed.tree)
    } else {
        Err(format!("{text}: {:?}", parsed.errors))
    }
}

/// What the check says of two files without an error, and the texts of the first difference.
fn check(before: &str, after: &str) -> Result<(), (String, String)> {
    let trees = [before, after].map(|text| tree(text).unwrap());
    let [before, after] = &trees;
    match kept(before, after, &FormatterSettings::default()) {
        Ok(()) => Ok(()),
        Err(Difference::Changed {
            before: left,
            after: right,
        }) => {
            let text = |tree: &SyntaxTree, range: ferrocup_text::TextRange| {
                let text = tree.text().as_str().get(range.to_usize()).unwrap();
                text.replace("\\u", "§")
            };
            Err((text(before, left), text(after, right)))
        }
        Err(other) => Err((other.to_string(), String::new())),
    }
}

#[test]
fn a_file_is_the_same_as_itself_and_with_another_layout() {
    for (before, after) in [
        ("", ""),
        ("", " \n\n"),
        ("class A{int a;}", "class A {\n  int a;\n}\n"),
        ("class A { }\r\n", "class A { }\n"),
        ("//a\nclass A { }", "//a\r\n\n  class A { }"),
        ("import a . b ;", "import a.b;"),
        (
            "class A { Map<A, List<B>> a; }",
            "class A { Map<A, List<B> > a; }",
        ),
        // The line endings in a comment and in a text block, and the spaces before one.
        ("/*a \t\r\n\r b*/", "/*a\n\n b*/"),
        ("/**a\r\n\u{C}\r*/", "/**a\n\n*/"),
        (
            "class A { String a = \"\"\" \r  b \r\"\"\"; }",
            "class A { String a = \"\"\"\n  b\n\"\"\"; }",
        ),
        // The other half of a line ending may be an escape.
        ("/*a§000d\nb\r§000ac*/", "/*a\nb\nc*/"),
        // An escape that a line ending would join.
        ("/*a§000d\r\nb*/", "/*a§000d \nb*/"),
        ("/*a\n§000ab*/", "/*a\r §000ab*/"),
        // The lines of a comment that move, and the whitespace that ends one.
        ("/*a\n   b\n\t   c \n   */", "/*a\nb\n c\n*/"),
        ("/*a\n   * b\n*/", "/*a\n* b\n   */"),
        ("/**\n* a\n\n*/", "/**\n * a \n\n */"),
        ("/*a\n   b\n \t\n  */", "/*a\n b\n\n*/"),
        ("/*a\n §000d*/", "/*a\n§000d*/"),
        ("/*a\n   b\r §000a*/", "/*a\n b\r    §000a*/"),
        ("//a \t\npackage b;", "//a\npackage b;"),
        ("///a ", "///a"),
        ("///  ", "///"),
        // Nothing reads the spaces of one that documents nothing.
        ("///a  ", "///a"),
        (
            "class A { String a = \"\"\"\n§000a  \"\"\"; }",
            "class A { String a = \"\"\"\r §000a  \"\"\"; }",
        ),
    ] {
        assert_eq!(check(before, after), Ok(()), "{before:?}");
        assert_eq!(check(after, before), Ok(()), "{after:?}");
    }
}

#[test]
fn one_thing_that_changed_is_a_difference() {
    for (before, after, left, right) in [
        // A token.
        ("import a.b;", "import a.c;", "b", "c"),
        ("import a.b;", "import a.b;;", "", ";"),
        (
            "int a; /** b */ ; int c;",
            "int a; /** b */ int c;",
            ";",
            "int c;",
        ),
        (
            "class A { long a = 1l; }",
            "class A { long a = 2L; }",
            "1l",
            "2L",
        ),
        (
            "class A { String a = \"b\"; }",
            "class A { String a = \"§0062\"; }",
            "\"b\"",
            "\"§0062\"",
        ),
        (
            "public final class A { }",
            "final public class A { }",
            "public",
            "final",
        ),
        // Whitespace in a text block that is a part of the string.
        (
            "class A { String a = \"\"\"\n  b \\s\"\"\"; }",
            "class A { String a = \"\"\"\n  b\\s\"\"\"; }",
            "\"\"\"\n  b \\s\"\"\"",
            "\"\"\"\n  b\\s\"\"\"",
        ),
        (
            "class A { String a = \"\"\"\n  b\n \"\"\"; }",
            "class A { String a = \"\"\"\n b\n \"\"\"; }",
            "\"\"\"\n  b\n \"\"\"",
            "\"\"\"\n b\n \"\"\"",
        ),
        // The same tokens with another meaning: the `else` is of the other `if`.
        (
            "class A { { if (a) { if (b) c(); } else d(); } }",
            "class A { { if (a) { if (b) c(); else d(); } } }",
            "}",
            "else",
        ),
    ] {
        let difference = Err((left.to_owned(), right.to_owned()));
        assert_eq!(check(before, after), difference, "{before:?} and {after:?}");
    }
}

#[test]
fn a_comment_that_changed_is_a_difference() {
    for (before, after, left, right) in [
        // A comment: gone, new, with another text, of another kind, and across a token.
        ("/*a*/ package b;", "package b;", "/*a*/", "package b;"),
        ("package b;", "package b; //a", "", "//a"),
        ("package b; //a", "package b; /*a*/", "//a", "/*a*/"),
        ("package /*a*/ b;", "package b /*a*/;", "/*a*/", "b"),
        (
            "/*a*/ package b;",
            "package /*a*/ b;",
            "/*a*/",
            "package /*a*/ b;",
        ),
        ("/*a*/ /*b*/", "/*b*/ /*a*/", "/*a*/", "/*b*/"),
        ("/** a */", "/** b */", "/** a */", "/** b */"),
        ("/// a", "/// b", "/// a", "/// b"),
        // A line ending more or less, and one that is an escape.
        ("/*a\r\nb*/", "/*a\n\nb*/", "/*a\r\nb*/", "/*a\n\nb*/"),
        ("/*a\n\rb*/", "/*a\nb*/", "/*a\n\rb*/", "/*a\nb*/"),
        ("/*a\nb*/", "/*a b*/", "/*a\nb*/", "/*a b*/"),
        ("/*a§000ab\n*/", "/*a\nb\n*/", "/*a§000ab\n*/", "/*a\nb\n*/"),
        ("/*a§0020\n*/", "/*a\n*/", "/*a§0020\n*/", "/*a\n*/"),
        // Whitespace that is not before a line ending.
        ("/*a */", "/*a*/", "/*a */", "/*a*/"),
        ("/*a §000a*/", "/*a§000a*/", "/*a §000a*/", "/*a§000a*/"),
        // The same inside a line of a comment, at the start of it, and where the space decides what
        // an escape is.
        ("/*a\nb c*/", "/*a\nbc*/", "/*a\nb c*/", "/*a\nbc*/"),
        ("/* a\n*/", "/*a\n*/", "/* a\n*/", "/*a\n*/"),
        ("//a b", "//ab", "//a b", "//ab"),
        ("//a §000a", "//a§000a", "//a ", "//a"),
        ("//§0020a", "//a", "//§0020a", "//a"),
        ("//  a", "// a", "//  a", "// a"),
        ("//\ta", "// a", "//\ta", "// a"),
        (
            "///a  \n///b\nclass A { }",
            "///a\n///b\nclass A { }",
            "///a  \n///b",
            "///a\n///b",
        ),
        // A comment that documented nothing.
        (
            "//// a\n\n/// b\nclass A { }",
            "//// a\n/// b\nclass A { }",
            "//// a",
            "//// a",
        ),
        // What another tool reads.
        (
            "//noinspection a",
            "// noinspection a",
            "//noinspection a",
            "// noinspection a",
        ),
        (
            "//$NON-NLS-1$",
            "// $NON-NLS-1$",
            "//$NON-NLS-1$",
            "// $NON-NLS-1$",
        ),
        (
            "//@formatter:off",
            "// @formatter:off",
            "//@formatter:off",
            "// @formatter:off",
        ),
        // Lines of a comment that moved apart, and the space after a star.
        (
            "/*\n a\n  b*/",
            "/*\n a\n b*/",
            "/*\n a\n  b*/",
            "/*\n a\n b*/",
        ),
        ("/*\n *a*/", "/*\n * a*/", "/*\n *a*/", "/*\n * a*/"),
        (
            "/*\n* a\n\n * b*/",
            "/*\n* a\n\n* b*/",
            "/*\n* a\n\n * b*/",
            "/*\n* a\n\n* b*/",
        ),
        ("/// a", "///a", "/// a", "///a"),
        ("//// a", "////a", "//// a", "////a"),
        ("/*a\n§0020b*/", "/*a\nb*/", "/*a\n§0020b*/", "/*a\nb*/"),
    ] {
        let difference = Err((left.to_owned(), right.to_owned()));
        assert_eq!(check(before, after), difference, "{before:?} and {after:?}");
    }
}

/// The white space of a comment that names what follows may become that of the style, and no other.
/// The JDK leaves out a vertical tab that ends a link definition, which to Markdown is text. So the lines of
/// a comment that has one may not be joined.
#[test]
fn the_lines_of_a_markdown_comment_with_a_vertical_tab_may_not_be_joined() {
    for tab in ["\u{B}", "§000b"] {
        let before = format!("/// [a]: b{tab}\n/// [a] c\nclass A {{ }}");
        let after = format!("/// [a]: b{tab} [a] c\nclass A {{ }}");
        assert!(check(&before, &after).is_err(), "{before:?}");
    }
}

#[test]
fn a_comment_that_names_an_argument_may_be_written_as_the_style_has_it() {
    for (before, after) in [
        (
            "class A { int a = f(/*b =*/ 1); }",
            "class A { int a = f(/* b= */ 1); }",
        ),
        ("/* b...\n = */ package c;", "/* b...= */ package c;"),
        // Inside an import that is sorted.
        (
            "import a.B;\nimport a./*n=*/A;\nclass C { A a; B b; }",
            "import a./* n= */ A;\nimport a.B;\nclass C { A a; B b; }",
        ),
    ] {
        assert_eq!(check(before, after), Ok(()), "{before:?} and {after:?}");
    }
    for (before, after, left, right) in [
        ("/* b= */", "/*b=*/", "/* b= */", "/*b=*/"),
        ("/* b.c = */", "/* b.c= */", "/* b.c = */", "/* b.c= */"),
        ("/* b = */", "/* c= */", "/* b = */", "/* c= */"),
    ] {
        let difference = Err((left.to_owned(), right.to_owned()));
        assert_eq!(check(before, after), difference, "{before:?} and {after:?}");
    }
}

/// The style adds the space after `//` and never takes it away.
#[test]
fn a_comment_may_get_the_space_after_its_slashes_and_not_lose_it() {
    for (before, after, left, right) in [
        ("//a \t\npackage b;", "// a\npackage b;", "//a \t", "// a"),
        ("//§0020a", "// §0020a", "//§0020a", "// §0020a"),
        (
            "//$NON-NLS-a",
            "// $NON-NLS-a",
            "//$NON-NLS-a",
            "// $NON-NLS-a",
        ),
        // Beside the space of another comment, in an import, and among modifiers that change places.
        ("// a\n//b", "// a\n// b", "//b", "// b"),
        (
            "import //b\na.A; class C extends A { }",
            "import // b\na.A; class C extends A { }",
            "//b",
            "// b",
        ),
        (
            "public //b\nfinal class A { }",
            "public // b\nfinal class A { }",
            "//b",
            "// b",
        ),
    ] {
        assert_eq!(check(before, after), Ok(()), "{before:?}");
        assert_eq!(check(before, before), Ok(()), "{before:?}");
        assert_eq!(check(after, after), Ok(()), "{after:?}");
        let difference = Err((right.to_owned(), left.to_owned()));
        assert_eq!(check(after, before), difference, "{after:?}");
    }
    // What else is allowed takes no comment along that lost its space.
    for (before, after) in [
        (
            "final // b\npublic class A { }",
            "public //b\nfinal class A { }",
        ),
        (
            "import b.B; // b\nimport a.A; class C extends A { B b; }",
            "import a.A; import b.B; //b\nclass C extends A { B b; }",
        ),
        (
            "import // b\nb.B; import a.A; class C extends A { B b; }",
            "import a.A; import //b\nb.B; class C extends A { B b; }",
        ),
        (
            "class A { { if (b) // c\nd(); } }",
            "class A { { if (b) { //c\nd(); } } }",
        ),
    ] {
        let spaced = after.replace("//", "// ").replace("//  ", "// ");
        assert_eq!(check(before, &spaced), Ok(()), "{before:?}");
        assert!(check(before, after).is_err(), "{before:?}");
    }
}

/// A comment whose text starts with whitespace gets no space, and neither does a marker. No region is
/// here, so nothing else holds the marker that ends one.
#[test]
fn a_space_after_the_slashes_of_a_comment_that_the_style_gives_none_is_a_difference() {
    for (before, after) in [
        ("//\ta", "// \ta"),
        ("//\u{C}a", "// \u{C}a"),
        ("/§002fa", "// u002fa"),
        ("§002f/a", "// 002f/a"),
        (
            "//@formatter:on\nclass A { }",
            "// @formatter:on\nclass A { }",
        ),
    ] {
        assert!(check(before, after).is_err(), "{before:?}");
        assert_eq!(check(before, before), Ok(()), "{before:?}");
    }
}

#[test]
fn whitespace_that_is_an_escape_is_kept() {
    for (before, after, left, right) in [
        ("package§0020a;", "package a;", "§0020", "a"),
        ("package a;", "package a;§0020", "", "§0020"),
        ("package§0020a;", "package§0009a;", "§0020", "§0009"),
        (
            "//a§000apackage b;",
            "//a\npackage b;",
            "§000a",
            "package b;",
        ),
        (
            "package§000d§000aa;",
            "package§000da;",
            "§000d§000a",
            "§000d",
        ),
        // Not at the end of the file, where no SUB is.
        ("package§000a§0020a;", "package§000aa;", "§0020", "a"),
    ] {
        let difference = Err((left.to_owned(), right.to_owned()));
        assert_eq!(check(before, after), difference, "{before:?} and {after:?}");
    }
    for (before, after) in [
        // The spaces beside it are layout.
        ("package \t§0020 a;", "package§0020\na;"),
        ("package§000c\u{C}a;", "package§000c a;"),
        // Half of a line terminator goes with the half that is a byte.
        ("package a;§000d\n", "package a;\n"),
        ("package a;\r§000a", "package a;\n"),
        // So does the SUB that ends the file.
        ("package a;§001a", "package a;\n"),
        ("package a;\u{1A}", "package a;\n"),
        ("package a;§0020§001a", "package a;§0020\n"),
    ] {
        assert_eq!(check(before, after), Ok(()), "{before:?} and {after:?}");
    }
}

#[test]
fn a_file_or_a_result_with_a_syntax_error_or_of_another_version_is_a_difference() {
    let parsed = |text, version| parse(&source(text), version).unwrap().tree;

    let right = parsed("class A { }", VERSION);
    let wrong = parsed("class A { ", VERSION);
    assert_eq!(
        kept(&right, &wrong, &FormatterSettings::default()),
        Err(Difference::SyntaxError)
    );
    assert_eq!(
        kept(&wrong, &right, &FormatterSettings::default()),
        Err(Difference::SyntaxError)
    );
    // The two have the same nodes and tokens.
    let apart = parsed("class A { int a = b > > c; }", VERSION);
    let shift = parsed("class A { int a = b >> c; }", VERSION);
    assert_eq!(
        kept(&apart, &shift, &FormatterSettings::default()),
        Err(Difference::SyntaxError)
    );
    assert_eq!(
        kept(&shift, &apart, &FormatterSettings::default()),
        Err(Difference::SyntaxError)
    );
    let older = parsed("class A { }", JavaVersion::OLDEST);
    assert_eq!(
        kept(&right, &older, &FormatterSettings::default()),
        Err(Difference::Version)
    );
}

/// A tree made by hand. Each step is a kind of node to open, a kind of token to take, or `None` to
/// close the innermost node.
fn built(text: &str, steps: &[Option<SyntaxKind>]) -> SyntaxTree {
    let text = source(text);
    let mut builder = TreeBuilder::new(Arc::clone(&text), lex(&text, VERSION), VERSION);
    for step in steps {
        match step {
            Some(kind) if kind.is_node() => builder.start_node(*kind),
            Some(kind) => builder.token(*kind),
            None => builder.finish_node(),
        }
    }
    builder.finish().unwrap()
}

/// No text gives these trees, because the parser reads the same tokens one way. They show that the
/// nodes are compared too.
#[test]
fn the_same_tokens_in_other_nodes_are_a_difference() {
    use SyntaxKind::{
        CompilationUnit, Eof, FieldDecl, Identifier, IntKw, MethodDecl, Name, PackageDecl,
        PackageKw, PrimitiveType, Semi,
    };
    // The one `;` may go otherwise, and the difference is then after it.
    let settings = FormatterSettings {
        remove_redundant_semicolons: false,
        ..FormatterSettings::default()
    };
    let is_refused = |one: &SyntaxTree, other: &SyntaxTree| {
        let first = |tree: &SyntaxTree| tree.root().first_child().unwrap().range();
        let difference = Difference::Changed {
            before: first(one),
            after: first(other),
        };
        assert_eq!(kept(one, other, &settings), Err(difference));
        assert_eq!(kept(one, one, &FormatterSettings::default()), Ok(()));
    };
    let package = |end: [Option<SyntaxKind>; 2]| {
        let start = [CompilationUnit, PackageDecl, PackageKw, Name, Identifier].map(Some);
        let after_name = [&start[..], &[None, Some(Semi)], &end, &[Some(Eof), None]];
        built("package a;;", &after_name.concat())
    };
    is_refused(&package([None, Some(Semi)]), &package([Some(Semi), None]));
    let declaration = |kind| {
        let start = [CompilationUnit, kind, PrimitiveType, IntKw].map(Some);
        let end = [None, Some(Semi), None, Some(Eof), None];
        built("int;", &[&start[..], &end].concat())
    };
    is_refused(&declaration(FieldDecl), &declaration(MethodDecl));
}

/// Something of each area of the language.
const SOURCE: &str = r#"
/* a */ @B(c = {1, 2}) package d.e; // f

import static g.h.*;
import i.J; ;

/** k */
public final @L class M<N extends O & P> extends Q<? super R[]> implements S, T {
  static int u = 1, v[] = {2, 3};;
  M() throws V { this(1); }
  <W> void x(final int y, Z... z) { ; ; }
  abstract int a() /* b */ ;
  { }
  void c() {
    int d = -1 + +2 - (3 * 4) >> 5 >>> 6; d >>>= 7; d++; ++d;
    e: for (int f = 0, g = 1; f < g; f++, g--) { break e; }
    for (var h : i) continue;
    if (j) k(); else if (l) m(); else { n(o, p); }
    while (q) do r(); while (s);
    try (t; var u = v) { } catch (W | X y) { } finally { }
    switch (z) { case 1, 2: a(); default: }
    int b = switch (c) { case D(int e, _) when f -> 1; default -> { yield 2; } };
    g = h ? (I) j : k[1][2].l.m().new N(3) { };
    o = p instanceof Q r && (s, t) -> { } == u::v | (w) -> 'x' + "y";
    assert a : """
      b
      """;
    synchronized (c) { return; }
  }
  sealed interface A permits B { } non-sealed class B { }
  enum C { @D E, F(1) { }, ; int g; } record H(int i) { H { } }
  @interface J { int k() default 1; }
}
"#;

/// The texts of the tokens of [`SOURCE`], and whether each is whitespace.
fn pieces() -> Vec<(String, bool)> {
    let tree = tree(SOURCE).unwrap();
    let is_space = |kind| matches!(kind, SyntaxKind::Whitespace | SyntaxKind::LineTerminator);
    let tokens = tree.tokens();
    tokens
        .map(|token| (token.text().to_owned(), is_space(token.kind())))
        .collect()
}

#[test]
fn a_token_or_a_comment_that_is_gone_doubled_or_moved_is_never_taken() {
    let pieces = pieces();
    let before = tree(SOURCE).unwrap();
    let words: Vec<&str> = pieces.iter().map(|(text, _)| text.as_str()).collect();
    // Its semicolons may go otherwise, which has a test of its own.
    let settings = FormatterSettings {
        remove_redundant_semicolons: false,
        ..FormatterSettings::default()
    };
    let mut tried = 0;
    let mut try_one = |words: &[&str], what: &str| {
        if let Ok(after) = tree(&words.concat()) {
            tried += 1;
            assert!(kept(&before, &after, &settings).is_err(), "{what}");
        }
    };
    let written: Vec<usize> = (0..words.len())
        // The end of the file has no text.
        .filter(|&at| !pieces[at].1 && !words[at].is_empty())
        .collect();
    for (&at, &next) in written.iter().zip(&written[1..]) {
        let word = words[at];
        let mut changed = words.clone();
        changed[at] = " ";
        try_one(&changed, &format!("{word} is gone"));
        let doubled = format!("{word}\n{word}");
        changed[at] = &doubled;
        try_one(&changed, &format!("{word} is doubled"));
        if word != words[next] {
            let (first, second) = (format!("{}\n", words[next]), format!("{word}\n"));
            (changed[at], changed[next]) = (&first, &second);
            try_one(&changed, &format!("{word} is after {first}"));
        }
    }
    // Most of the changes are no Java.
    assert!(tried > 100, "{tried}");
}

#[test]
fn whitespace_that_changed_everywhere_is_taken() {
    let text: String = pieces()
        .iter()
        .map(|(text, is_space)| if *is_space { "\r\n \t" } else { text })
        .collect();
    assert_ne!(text, SOURCE);
    assert_eq!(check(SOURCE, &text), Ok(()));
}

/// What the check says of two files of a version, with some options.
fn check_at(version: JavaVersion, before: &str, after: &str, settings: &FormatterSettings) -> bool {
    let trees = [before, after].map(|text| {
        let parsed = parse(&source(text), version).unwrap();
        assert_eq!(parsed.errors, [], "{text}");
        parsed.tree
    });
    kept(&trees[0], &trees[1], settings).is_ok()
}

#[test]
fn the_suffix_of_a_long_may_be_uppercase_while_the_option_is_on() {
    let is_off = FormatterSettings {
        uppercase_long_suffix: false,
        ..FormatterSettings::default()
    };
    for (before, after) in [
        ("1l", "1L"),
        ("0xF_1l", "0xF_1L"),
        ("1§006c", "1L"),
        ("§0031§uu006C", "§0031L"),
        (
            "/* @formatter:off */ 2 /* @formatter:on */ + 1l",
            "/* @formatter:off */ 2 /* @formatter:on */ + 1L",
        ),
    ] {
        let [before, after] =
            [before, after].map(|value| format!("class A {{ long a = {value}; }}"));
        let is_taken = |settings: &FormatterSettings| check_at(VERSION, &before, &after, settings);
        assert!(is_taken(&FormatterSettings::default()), "{before}");
        assert!(!is_taken(&is_off), "{before}");
    }
    for (before, after) in [
        ("1L", "1l"),
        ("1L", "1§006c"),
        ("1l", "1§004c"),
        ("1l", "1"),
        ("1", "1L"),
        ("1l", "11L"),
        ("0x1l", "1L"),
        ("0x1l", "0X1L"),
        ("1_1l", "11L"),
        ("§0031l", "1L"),
        ("\"1l\"", "\"1L\""),
        ("1.0f", "1.0F"),
        ("/* @formatter:off */ 1l", "/* @formatter:off */ 1L"),
        ("/* 1l */ 1", "/* 1L */ 1"),
    ] {
        let [before, after] =
            [before, after].map(|value| format!("class A {{ Object a = {value}; }}"));
        let is_taken = check_at(VERSION, &before, &after, &FormatterSettings::default());
        assert!(!is_taken, "{before} and {after}");
    }
}

#[test]
fn the_content_of_a_text_block_may_be_moved_while_its_string_is_the_same() {
    for (before, after, is_right) in [
        ("\n  a\n   b\n  ", "\n      a\n       b\n      ", true),
        ("\n\t\ta\n\t\t\tb\n\t\t", "\n  a\n  \tb\n  ", true),
        ("\n  a\n ", "\n     a\n    ", true),
        ("\n  a\n     ", "\n a\n ", true),
        ("  \n  a  \n\n   \t\n  b\n  ", "\n a\n\n\n b\n ", true),
        ("\r\n  a\r\n  ", "\n a\n ", true),
        // The closing delimiter on a line of its own.
        ("\n  a  ", "\n  a\\\n  ", true),
        ("\n  a\\\\", "\n  a\\\\\\\n  ", true),
        ("\n  a", "\n  a\n  ", false),
        ("\n  a  ", "\n  a  \\\n  ", false),
        ("\n  a\\\\\n  ", "\n  a\\\\", false),
        ("\n  a \\\n  ", "\n  a ", false),
        ("\n  a \\\n  b", "\n  a b", false),
        // A line at another place among the others.
        ("\n  a\n   b\n  ", "\n  a\n  b\n  ", false),
        ("\n  a\n ", "\n  a\n  ", false),
        ("\n  a\n\n  ", "\n  a\n  ", false),
        ("\n\ta\n  b\n  ", "\n  a\n  b\n  ", false),
        // Whitespace that is a part of the string, or is written in another way.
        ("\n  a\\s\n  ", "\n  a\n  ", false),
        ("\n  a§0009b\n  ", "\n  a\tb\n  ", false),
        ("\n  \u{A0}a\n  ", "\n  a\n  ", false),
        ("\n  a\u{A0}\n  ", "\n  a\n  ", false),
        ("\n  a\n  ", "\n  b\n  ", false),
        ("\n  a\u{1C}\n  \u{1C}b\n  \u{1C}", "\n a\n b\n ", false),
        ("\n \u{1C}a\u{1D}\n \u{1F}", "\n  a\n  ", true),
        // A backslash that is escaped, or is a Unicode escape.
        ("\n  a§005c\\", "\n  a§005c\\\\\n  ", true),
        // What some versions of javac read in another way.
        ("\n  a§d83d\\\\b\n  ", "\n a§d83d\\\\b\n ", false),
    ] {
        let [before, after] = [before, after].map(|text| {
            let block = ["\"\"\"", text, "\"\"\""].concat();
            format!("class A {{ Object a = {block}; }}")
        });
        let is_taken = check_at(VERSION, &before, &after, &FormatterSettings::default());
        assert_eq!(is_taken, is_right, "{before} and {after}");
        // Nothing is moved in a region.
        let [before, after] = [before, after].map(|text| format!("// @formatter:off\n{text}"));
        let is_taken = check_at(VERSION, &before, &after, &FormatterSettings::default());
        assert!(!is_taken, "{before} and {after}");
    }
}

#[test]
fn strings_may_be_cut_at_other_places_while_the_option_is_on() {
    let is_off = FormatterSettings {
        reflow_strings: false,
        ..FormatterSettings::default()
    };
    for (before, after) in [
        ("\"a b\"", "\"a\" + \" b\""),
        ("\"a\" + \" b\"", "\"a b\""),
        ("\"a\" + \"b\" + \"c\"", "\"ab\" + \"c\""),
        ("\"\" + \"a\" + \"\"", "\"a\""),
        ("\"\" + \"\"", "\"\""),
        ("a + \"b c\" + d", "a + \"b\" + \" c\" + d"),
        ("a - b + \"b c\" - d", "a - b + \"b\" + \" c\" - d"),
        ("(\"a b\").c()", "(\"a\" + \" b\").c()"),
        ("\"a b\" == c", "\"a\" + \" b\" == c"),
        ("a(b, \"c d\")", "a(b, \"c\" + \" d\")"),
        ("\"a\\n§0041§005cnb\"", "\"a\\n§0041\" + \"§005cnb\""),
        ("\"\\12\" + \"8\"", "\"\\128\""),
        ("§0022a b§0022", "\"a\" + \" b\""),
        ("a + /* b */ \"c d\"", "a + /* b */ \"c\" + \" d\""),
    ] {
        let [before, after] =
            [before, after].map(|value| format!("class A {{ Object a = {value}; }}"));
        let is_taken = |settings: &FormatterSettings| check_at(VERSION, &before, &after, settings);
        assert!(is_taken(&FormatterSettings::default()), "{before}");
        assert!(!is_taken(&is_off), "{before}");
    }
    for (before, after) in [
        // Another string.
        ("\"a b\"", "\"a\" + \"b\""),
        ("\"a b\"", "\"a \" + \" b\""),
        ("\"a\" + \"b\"", "\"b\" + \"a\""),
        ("\"a\" + \"b\"", "\"a\""),
        ("\"a b\"", "\"a§0020b\""),
        // An escape that is cut, or that takes the next character.
        ("\"\\12\"", "\"\\1\" + \"2\""),
        ("\"\\1\" + \"2\"", "\"\\12\""),
        ("\"\\37\" + \"7\"", "\"\\377\""),
        ("\"\\\\\" + \"u0041\"", "\"§0041\""),
        ("\"\\\\n\"", "\"\\\\\\n\""),
        // What javac reads as a Unicode escape after half of a character.
        ("\"§d83d\" + \"\\\\u0074\"", "\"§d83d\\\\u0074\""),
        ("\"§d83d\\\\u0074\"", "\"§d83d\" + \"\\\\u0074\""),
        ("\"§d83d\" + \"\" + \"\\\\u0074\"", "\"§d83d\\\\u0074\""),
        ("\"§d83d\\\\\" + \"\\\\u0074\"", "\"§d83d\\\\\\\\u0074\""),
        ("\"§d83d§005c\\\" + \"\\n\"", "\"§d83d§005c\\\\n\""),
        (
            "\"a\" + \"b§d83d\" + \"\" + \"\\\\u0074\"",
            "\"ab§d83d\\\\u0074\"",
        ),
        // What binds tighter, or has something else on its left.
        ("\"a b\".c()", "\"a\" + \" b\".c()"),
        ("(A) \"a b\"", "(A) \"a\" + \" b\""),
        ("a - \"b c\"", "a - \"b\" + \" c\""),
        ("a * \"b c\"", "a * \"b\" + \" c\""),
        ("a + \"b\" + \"c\"", "a + (\"b\" + \"c\")"),
        ("\"a b\"", "(\"a\" + \" b\")"),
        ("1 + 2 + \"a\"", "12 + \"a\""),
        ("\"a\" + 'b'", "\"ab\""),
        ("\"a\" - \"b\"", "\"ab\""),
        // A comment, or whitespace that is an escape.
        ("\"a\" /* b */ + \"c\"", "\"ac\" /* b */"),
        ("\"a\" + /* b */ \"c\"", "/* b */ \"ac\""),
        ("\"a\"§0020+ \"b\"", "\"ab\"§0020"),
        // A region.
        (
            "/* @formatter:off */ \"a b\"",
            "/* @formatter:off */ \"a\" + \" b\"",
        ),
        (
            "\"a\" /* @formatter:off */ + \"b\" /* @formatter:on */",
            "\"ab\" /* @formatter:off */ /* @formatter:on */",
        ),
    ] {
        let [before, after] =
            [before, after].map(|value| format!("class A {{ Object a = {value}; }}"));
        let is_taken = check_at(VERSION, &before, &after, &FormatterSettings::default());
        assert!(!is_taken, "{before} and {after}");
    }
}

#[test]
fn the_directives_of_a_module_may_be_in_the_order_of_the_guide_while_the_option_is_on() {
    let is_off = FormatterSettings {
        sort_module_directives: false,
        ..FormatterSettings::default()
    };
    for (before, after) in [
        ("uses a.B; requires c;", "requires c; uses a.B;"),
        (
            "provides a.B with c.D; uses a.B; opens a; exports a; requires d; requires c;",
            "requires d; requires c; exports a; opens a; uses a.B; provides a.B with c.D;",
        ),
        // The comments that go with a directive, and those that go with none.
        (
            "/* a */\n// b\n\n// c\nuses a.B; // d\n\n// e\n\n/* f */ requires c; /** g */ exports a;\n// h\n",
            "/* a */\n// b\n\n// e\n\n/* f */ requires c; /** g */ exports a;\n// c\nuses a.B; // d\n// h\n",
        ),
        (
            "\n/** a */\n\nuses a.B; requires c;",
            "requires c; /** a */ uses a.B;",
        ),
        // A `///` documents nothing here, and is as a `//`.
        (
            "/// a\n\n/// b\nuses a.B; /// c\n requires d;",
            "/// a\n\n requires d; /// b\nuses a.B; /// c\n",
        ),
    ] {
        let [before, after] = [before, after].map(|body| format!("module m {{ {body} }}"));
        let on = FormatterSettings::default();
        assert!(check_at(VERSION, &before, &after, &on), "{before}");
        assert!(!check_at(VERSION, &before, &after, &is_off), "{before}");
        assert!(!check_at(VERSION, &after, &before, &on), "{before}");
    }
    for (before, after) in [
        ("requires a; requires b;", "requires b; requires a;"),
        (
            "uses a.B; requires c; requires d;",
            "requires d; requires c; uses a.B;",
        ),
        ("uses a.B; requires c;", "requires c;"),
        ("uses a.B; requires c;", "requires c; uses a.B; uses a.B;"),
        ("uses a.B; requires c;", "requires static c; uses a.B;"),
        (
            "uses a.B; exports a; requires c;",
            "exports a; requires c; uses a.B;",
        ),
        // A comment that goes with the other directive, or is gone.
        (
            "uses a.B; // a\n requires c;",
            "// a\n requires c; uses a.B;",
        ),
        (
            "uses a.B;\n// a\n requires c;",
            "requires c; // a\n uses a.B;",
        ),
        ("uses a.B; // a\n requires c;", "requires c; uses a.B;"),
        (
            "\n// a\n\nuses a.B; requires c;",
            "requires c; // a\n uses a.B;",
        ),
        // A region, and an escape.
        (
            "uses a.B; /* @formatter:off */ requires c; /* @formatter:on */ exports d;",
            "/* @formatter:off */ requires c; /* @formatter:on */ exports d; uses a.B;",
        ),
        ("uses a.B;§0020 requires c;", "requires c; uses a.B;§0020"),
    ] {
        let [before, after] = [before, after].map(|body| format!("module m {{ {body} }}"));
        let settings = FormatterSettings::default();
        assert!(
            !check_at(VERSION, &before, &after, &settings),
            "{before} and {after}"
        );
    }
}

/// The directives stay as they are when a region touches one, also when the region would move as a whole. A
/// documentation comment goes with the directive below it, and not with the one on whose line it is.
#[test]
fn directives_in_an_order_that_moves_a_region_or_takes_documentation_along_are_a_difference() {
    let settings = FormatterSettings::default();
    for (before, after) in [
        (
            "uses a.B;\n/* @formatter:off */ requires c; /* @formatter:on */ exports d;",
            "/* @formatter:off */ requires c; /* @formatter:on */ exports d; uses a.B;",
        ),
        (
            "uses a.B; /** c */ requires d;",
            "requires d; uses a.B; /** c */",
        ),
        (
            "uses a.B; /*** c */ /** d */ requires e;",
            "requires e; uses a.B; /*** c */ /** d */",
        ),
    ] {
        let [before, after] = [before, after].map(|body| format!("module m {{ {body} }}"));
        assert!(!check_at(VERSION, &before, &after, &settings), "{before}");
    }
}

#[test]
fn modifiers_may_be_in_the_order_of_the_guide_while_the_option_is_on() {
    let is_off = FormatterSettings {
        reorder_modifiers: false,
        ..FormatterSettings::default()
    };
    let takes = |before: &str, after: &str, settings: &FormatterSettings| {
        check_at(VERSION, before, after, settings)
    };
    let default = FormatterSettings::default();
    let class = |modifiers: &str| format!("{modifiers} class A {{ }}");
    let field = |modifiers: &str| format!("class A {{ {modifiers} int a; }}");
    for (before, after) in [
        (class("final public"), class("public final")),
        (class("static non-sealed public"), class("public static non-sealed")),
        (
            class("strictfp static sealed abstract private"),
            class("private abstract static sealed strictfp"),
        ),
        (
            field("volatile transient final static protected"),
            field("protected static final transient volatile"),
        ),
        (
            "interface A { static private strictfp void a() {} strictfp default void b() {} }".into(),
            "interface A { private static strictfp void a() {} default strictfp void b() {} }".into(),
        ),
        (
            "class A { native synchronized void a(); }".into(),
            "class A { synchronized native void a(); }".into(),
        ),
        (
            "module a { requires static transitive b; }".into(),
            "module a { requires transitive static b; }".into(),
        ),
        // A comment and an escape keep their places, and an annotation parts two runs.
        (
            field("/* a */ static /* b */ public // c\n"),
            field("/* a */ public /* b */ static // c\n"),
        ),
        (field("static§0020 public"), field("public§0020 static")),
        (
            field("final static @B(1) volatile public"),
            field("static final @B(1) public volatile"),
        ),
        // One that is in no region, and one in a region that stays.
        (
            field("static /* @formatter:on */ public"),
            field("public /* @formatter:on */ static"),
        ),
        (
            "class A { /* @formatter:off */ final static int a; /* @formatter:on */ static public int b; }".into(),
            "class A { /* @formatter:off */ final static int a; /* @formatter:on */ public static int b; }".into(),
        ),
    ] {
        assert!(takes(&before, &after, &default), "{before}");
        assert!(!takes(&before, &after, &is_off), "{before}");
        assert!(!takes(&after, &before, &default), "{after}");
    }
    for (before, after) in [
        // Another order, and another keyword.
        (class("final public static"), class("public final static")),
        (field("final public"), field("public")),
        (field("final public"), field("public static")),
        (field("public"), field("public final")),
        // Across an annotation, and a comment that moved.
        (field("final @B public"), field("public @B final")),
        (field("@B final public"), field("public final @B")),
        (field("final /* a */ public"), field("/* a */ public final")),
        (field("final /* a */ public"), field("public final /* a */")),
        (field("/* a */ final public"), field("public /* a */ final")),
        (field("final /* a */ public"), field("public final")),
        // A region that touches the list.
        (
            field("static /* @formatter:off */ public"),
            field("public /* @formatter:off */ static"),
        ),
        (
            field("@B /* @formatter:off */ /* @formatter:on */ static public"),
            field("@B /* @formatter:off */ /* @formatter:on */ public static"),
        ),
        (
            "module a { requires static /* @formatter:off */ transitive b; }".into(),
            "module a { requires transitive /* @formatter:off */ static b; }".into(),
        ),
    ] {
        assert!(!takes(&before, &after, &default), "{before} and {after}");
    }
}

/// The region is the same in both, so only the rule that no rewrite reaches into one refuses it.
#[test]
fn modifiers_of_a_requires_that_change_places_around_a_region_are_a_difference() {
    let region = "/* @formatter:off */ /* @formatter:on */";
    let [before, after] = [("static", "transitive"), ("transitive", "static")]
        .map(|(one, other)| format!("module a {{ requires {one} {region} {other} b; }}"));
    let settings = FormatterSettings::default();
    assert!(!check_at(VERSION, &before, &after, &settings));
}

/// A range of the file can have been formatted.
#[test]
fn the_semicolons_beside_one_import_may_be_gone() {
    let settings = FormatterSettings::default();
    let version = JavaVersion::JAVA_20;
    let text =
        |a: &str, b: &str| format!("{a} import q.A;{b} import q.B;; class C {{ A a; B b; }}");
    let before = text(";;", ";;");
    for (a, b, is_kept) in [
        ("", ";;", true),
        (";;", "", true),
        ("", "", true),
        (";", ";;", false),
        (";;", ";", false),
        (";;", ";;;", false),
        ("", ";;;;", false),
    ] {
        let after = text(a, b);
        assert_eq!(
            check_at(version, &before, &after, &settings),
            is_kept,
            "{after}"
        );
    }
}

#[test]
fn semicolons_that_add_nothing_may_be_gone_while_the_option_is_on() {
    let default = FormatterSettings::default();
    let is_off = FormatterSettings {
        remove_redundant_semicolons: false,
        ..FormatterSettings::default()
    };
    let version = JavaVersion::JAVA_26;
    let block = |statements: &str| format!("class A {{ void a() {{ {statements} }} }}");
    let group = |statements: &str| {
        block(&format!(
            "switch (b) {{ case C c: {statements} default: d(); }}"
        ))
    };
    for (before, after) in [
        (";; class A { }; ;".to_owned(), "class A { }".to_owned()),
        (
            "class A { ; int a;; ; }".into(),
            "class A { int a; }".into(),
        ),
        ("enum A { ; ; }".into(), "enum A { }".into()),
        (
            "enum A { B, ; ; int c;; }".into(),
            "enum A { B, ; int c; }".into(),
        ),
        ("enum A { ; ; { ; } }".into(), "enum A { ; { } }".into()),
        (
            block("; b();; { ; }; class C { ; }"),
            block("b(); { } class C { }"),
        ),
        (
            block("while (b) { ; } ; c: { ; }"),
            block("while (b) { } c: { }"),
        ),
        (group("; ;"), group(";")),
        (group("; e(); ;"), group("e();")),
        // The comments stay, and one at the end of a group is after it then.
        (
            group("/* a */ ; e(); /* b */ ; // c\n"),
            group("/* a */ e(); /* b */ // c\n"),
        ),
        (
            "class A { /** a */ ; ; }".into(),
            "class A { /** a */ }".into(),
        ),
        (block("/** b */ ; c();"), block("/** b */ c();")),
        (
            "class A { /** a */ ; ; int b; }".into(),
            "class A { /** a */ ; int b; }".into(),
        ),
    ] {
        assert!(check_at(version, &before, &after, &default), "{before}");
        assert!(!check_at(version, &before, &after, &is_off), "{before}");
        assert!(!check_at(version, &after, &before, &default), "{after}");
        assert!(check_at(version, &before, &before, &default), "{before}");
    }
    for (before, after) in [
        ("enum A { B; }", "enum A { B }"),
        ("enum A { B; ; }", "enum A { B }"),
        ("/** a */ ; class B { }", "/** a */ class B { }"),
        (
            "class A { /** a */ ; int b; }",
            "class A { /** a */ int b; }",
        ),
        (
            "class A { /** a */ /* b */ ; /* c */ ; int d; }",
            "class A { /** a */ /* b */ /* c */ int d; }",
        ),
        (
            "class A { /* @formatter:off */ ; /* @formatter:on */ }",
            "class A { /* @formatter:off */ /* @formatter:on */ }",
        ),
        // One of two, and a comment that went with it.
        ("class A { ; ; }", "class A { ; }"),
        ("class A { /* a */ ; }", "class A { }"),
        ("class A { /* a */ ; int b; }", "class A { int b; /* a */ }"),
        ("class A { int b§0020; ; }", "class A { int b§0020; ; ; }"),
    ] {
        assert!(!check_at(version, before, after, &default), "{before}");
    }
    for (before, after) in [
        (block("/** b */ ; int c;"), block("/** b */ int c;")),
        (
            block("/** b */ ; class C { }"),
            block("/** b */ class C { }"),
        ),
        (block("if (b) ; c();"), block("if (b) c();")),
        (block("b: ; c();"), block("b: c();")),
        (block("while (b) ; { }"), block("while (b) { }")),
        (group(";"), group("")),
        (group("; ;"), group("")),
        (group("; e();"), group("; ; e();")),
        (block("b();§0020; c();"), block("b();§0020 c();")),
        (block("; { }"), block("{ ; }")),
    ] {
        assert!(!check_at(version, &before, &after, &default), "{before}");
    }
}

/// A documentation comment would come to be of what is after the `;`, also one with `///` and also of a
/// record or an enum in a block. An escape of whitespace right after the `;` keeps it too.
#[test]
fn a_semicolon_that_parts_documentation_or_an_escape_from_what_is_next_stays() {
    let settings = FormatterSettings::default();
    let block = |statements: &str| format!("class A {{ void a() {{ {statements} }} }}");
    for (before, after) in [
        (
            "class A { /// a\n ; int b; }".to_owned(),
            "class A { /// a\n int b; }".to_owned(),
        ),
        (block("/// b\n ; int c;"), block("/// b\n int c;")),
        (
            block("/** b */ ; record C() { }"),
            block("/** b */ record C() { }"),
        ),
        (block("/** b */ ; enum C { }"), block("/** b */ enum C { }")),
        (
            block("/** b */ ; interface C { }"),
            block("/** b */ interface C { }"),
        ),
        (block("; §0020 c();"), block("§0020 c();")),
    ] {
        assert!(!check_at(VERSION, &before, &after, &settings), "{before}");
    }
}

/// From JDK 21, the first declaration of a file with neither a package nor an import has the comment before
/// the first token of the file, also when that is a `;`. Older files are read by those JDKs too.
#[test]
fn a_result_whose_first_declaration_has_other_documentation_is_a_difference() {
    let default = FormatterSettings::default();
    let keeps_semicolons = FormatterSettings {
        remove_redundant_semicolons: false,
        ..FormatterSettings::default()
    };
    let versions = [
        JavaVersion::JAVA_8,
        JavaVersion::JAVA_17,
        JavaVersion::JAVA_21,
        VERSION,
    ];
    let c = "class C { }";
    for (before, after, settings, is_kept) in [
        ("import a.A; /** d */ ;", "/** d */ ;", &default, false),
        (
            "import a.A; /** d */ ; /** e */",
            "/** d */ ; /** e */",
            &default,
            false,
        ),
        (
            "import a.A; ; /** d */",
            "; /** d */",
            &keeps_semicolons,
            false,
        ),
        ("; /** d */", "/** d */", &default, false),
        ("; /** d */ ;", "/** d */ ;", &default, false),
        // An import or a package is still there, or the class has what it had.
        (
            "import a.A; import a.*; /** d */ ;",
            "import a.*; /** d */ ;",
            &default,
            true,
        ),
        (
            "package p; import a.A; /** d */ ;",
            "package p; /** d */ ;",
            &default,
            true,
        ),
        ("import a.A; ; /** d */", "/** d */", &default, true),
        ("import a.A; ;", ";", &keeps_semicolons, true),
        ("import a.A; /* d */ ;", "/* d */", &default, true),
        ("; ; /** d */", "; /** d */", &default, true),
        ("; /** d */ ; ;", "; /** d */ ;", &default, true),
        ("/** d */ ; ;", "/** d */ ;", &default, true),
        (
            "package p; ; /** d */",
            "package p; /** d */",
            &default,
            true,
        ),
    ] {
        let [before, after] = [before, after].map(|start| format!("{start} {c}"));
        for version in versions {
            assert_eq!(
                check_at(version, &before, &after, settings),
                is_kept,
                "{before} at {version:?}"
            );
        }
    }
    // Nothing is after the comment that it could be of.
    assert!(check_at(VERSION, "; /** d */", "/** d */", &default));
    // The import is what the JDK looks above. From Java 21 the first of the two is a syntax error.
    let [before, after] = ["; /** d */ import a.*;", "/** d */ import a.*;"];
    assert!(check_at(
        JavaVersion::JAVA_17,
        &format!("{before} {c}"),
        &format!("{after} {c}"),
        &default
    ));
    // A `///` is documentation from Java 23.
    for (before, after) in [
        ("import a.A;\n/// d\n; class C { }", "/// d\n; class C { }"),
        ("; /// d\nclass C { }", "/// d\nclass C { }"),
    ] {
        assert!(!check_at(VERSION, before, after, &default), "{before}");
    }
    let [before, after] = ["; /// d\nclass C { }", "/// d\nclass C { }"];
    assert!(check_at(JavaVersion::JAVA_22, before, after, &default));
}

#[test]
fn braces_may_be_new_around_the_body_of_a_statement_while_the_option_is_on() {
    let is_off = FormatterSettings {
        add_braces: false,
        ..FormatterSettings::default()
    };
    let default = FormatterSettings::default();
    let method = |statements: &str| format!("class A {{ void a() {{ {statements} }} }}");
    for (before, after) in [
        ("if (b) c();", "if (b) { c(); }"),
        ("if (b) c(); else d();", "if (b) { c(); } else { d(); }"),
        (
            "if (b) c(); else if (d) e();",
            "if (b) { c(); } else if (d) { e(); }",
        ),
        (
            "if (b) if (c) d(); else e();",
            "if (b) { if (c) { d(); } else { e(); } }",
        ),
        ("while (b) c();", "while (b) { c(); }"),
        ("do b(); while (c);", "do { b(); } while (c);"),
        ("for (;;) b();", "for (;;) { b(); }"),
        ("for (B c : d) e();", "for (B c : d) { e(); }"),
        ("if (b) ; else ;", "if (b) { } else { }"),
        ("while (b) ; c();", "while (b) { } c();"),
        (
            "while (b) while (c) ; d();",
            "while (b) { while (c) { } } d();",
        ),
        // The comments before the statement, and those after it on its line, go with it.
        (
            "if (b) /* c */ d(); /* e */ f();",
            "if (b) { /* c */ d(); /* e */ } f();",
        ),
        (
            "if (b) // c\n d(); // e\n f();",
            "if (b) { // c\n d(); // e\n } f();",
        ),
        (
            "if (b) if (c) d(); // e\n",
            "if (b) { if (c) { d(); // e\n } }",
        ),
        // A `///` that documents nothing does as well.
        (
            "if (b) c(); /// d\n int e;",
            "if (b) { c(); /// d\n } int e;",
        ),
        ("while (b) /* c */ ; // d\n", "while (b) { /* c */ // d\n }"),
        ("if (b) c();; // d\n", "if (b) { c(); // d\n }"),
        (
            "switch (b) { case 1: if (c) d(); // e\n }",
            "switch (b) { case 1: if (c) { d(); // e\n } }",
        ),
        (
            "do if (!(b instanceof C d)) return; while (e);",
            "do if (!(b instanceof C d)) { return; } while (e);",
        ),
        (
            "do b(c instanceof D e); while (f);",
            "do { b(c instanceof D e); } while (f);",
        ),
        (
            "if (b) if (c) d(); /* e */ /* f */ g();",
            "if (b) { if (c) { d(); /* e */ /* f */ } } g();",
        ),
        // One of two is still a change that keeps the program.
        ("if (b) c(); else d();", "if (b) { c(); } else d();"),
    ] {
        let (before, after) = (method(before), method(after));
        assert!(check_at(VERSION, &before, &after, &default), "{before}");
        assert!(!check_at(VERSION, &before, &after, &is_off), "{before}");
        assert!(!check_at(VERSION, &after, &before, &default), "{after}");
    }
}

#[test]
fn braces_may_be_new_nowhere_else() {
    let default = FormatterSettings::default();
    let method = |statements: &str| format!("class A {{ void a() {{ {statements} }} }}");
    for (before, after) in [
        // Another statement is in them.
        ("if (b) c(); d();", "if (b) { c(); d(); }"),
        ("if (b) c();", "if (b) { }"),
        ("if (b) ;", "if (b) { ; }"),
        ("if (b) c(); else d();", "if (b) { d(); } else { c(); }"),
        (
            "if (b) if (c) d(); else e();",
            "if (b) { if (c) { d(); } } else { e(); }",
        ),
        (
            "if (b) c(); else if (d) e();",
            "if (b) { c(); } else { if (d) { e(); } }",
        ),
        ("if (b) c();", "if (b) { { c(); } }"),
        // They are around something else.
        ("b();", "{ b(); }"),
        ("b: c();", "b: { c(); }"),
        // A comment that is not on the line, or can be of what comes next, stays where it is.
        ("if (b) c();\n// d\n", "if (b) { c(); // d\n }"),
        ("if (b) c(); // d\n// e\n", "if (b) { c(); // d\n// e\n }"),
        (
            "if (b) c(); /** d */ int e;",
            "if (b) { c(); /** d */ } int e;",
        ),
        (
            "if (b) c(); /*** d */ int e;",
            "if (b) { c(); /*** d */ } int e;",
        ),
        ("if (b) /* c */ d();", "if (b) /* c */ { d(); }"),
        ("if (b) /* c */ d();", "if (b) { d(); /* c */ }"),
        ("if (b) c(); // d\n", "if (b) { c(); }"),
        // The first is with the inner statement, and the second is not on the line or is of what follows.
        (
            "if (b) if (c) d(); /* e */ /** f */ int g;",
            "if (b) { if (c) { d(); /* e */ } /** f */ } int g;",
        ),
        (
            "if (b) if (c) d(); // e\n // f\n g();",
            "if (b) { if (c) { d(); // e\n } // f\n } g();",
        ),
        (
            "if (b) if (c) d(); /* e */ /* @formatter:off */ f();",
            "if (b) { if (c) { d(); /* e */ } /* @formatter:off */ } f();",
        ),
        // A pattern variable can be in scope after the body of a `do`.
        (
            "do if (!(b instanceof C d)) return; while (e);",
            "do { if (!(b instanceof C d)) { return; } } while (e);",
        ),
        (
            "do f: while (!(b instanceof C(D d))) g(); while (e);",
            "do { f: while (!(b instanceof C(D d))) { g(); } } while (e);",
        ),
        (
            "do do g(); while (!(b instanceof C d)); while (e);",
            "do { do { g(); } while (!(b instanceof C d)); } while (e);",
        ),
        // Formatting is off.
        (
            "/* @formatter:off */ if (b) c();",
            "/* @formatter:off */ if (b) { c(); }",
        ),
        (
            "if (b) while (c) { /* @formatter:off */ }",
            "if (b) { while (c) { /* @formatter:off */ } }",
        ),
    ] {
        let (before, after) = (method(before), method(after));
        assert!(!check_at(VERSION, &before, &after, &default), "{before}");
    }
}

/// Each of these has the braces around the right statement, with a comment, an escape, a region or a pattern
/// that keeps them out.
#[test]
fn braces_that_only_what_is_beside_or_in_the_body_keeps_out_are_a_difference() {
    let settings = FormatterSettings::default();
    let method = |statements: &str| format!("class A {{ void a() {{ {statements} }} }}");
    for (before, after) in [
        // A region in the body, which is the same in both.
        (
            "if (b) while (c) { /* @formatter:off */ d(); /* @formatter:on */ }",
            "if (b) { while (c) { /* @formatter:off */ d(); /* @formatter:on */ } }",
        ),
        // A line comment and the escaped line terminator that ends it stay together, after the `}`.
        (
            "if (b) c(); // d§000a e();",
            "if (b) { c(); // d§000a } e();",
        ),
        // What is after an escaped line terminator is on another line.
        (
            "if (b) c();§000a /* d */ e();",
            "if (b) { c();§000a /* d */ } e();",
        ),
        (
            "if (b) c(); // d§000a /* e */ f();",
            "if (b) { c(); // d§000a /* e */ } f();",
        ),
        // It is of the declaration after it.
        (
            "if (b) c(); /// d\n class E { }",
            "if (b) { c(); /// d\n } class E { }",
        ),
        // The escaped line terminator that ends a `///` goes with it too.
        (
            "if (b) c(); /// d§000a e();",
            "if (b) { c(); /// d§000a } e();",
        ),
        // javac lets the variable of the pattern out of the body of the `do`.
        (
            "do for (; !(b instanceof C d); ) e(); while (f);",
            "do { for (; !(b instanceof C d); ) { e(); } } while (f);",
        ),
    ] {
        let (before, after) = (method(before), method(after));
        assert!(!check_at(VERSION, &before, &after, &settings), "{before}");
    }
}

/// The parser reads no deeper than a limit, which new braces can pass.
#[test]
fn a_result_that_is_nested_too_deeply_has_an_answer_of_its_own() {
    let check = || {
        let nested = |open: &str, close: &str, levels: usize| {
            let (open, close) = (open.repeat(levels), close.repeat(levels));
            format!("class A {{ void a() {{ {open} b(); {close} }} }}")
        };
        let default = FormatterSettings::default();
        let is_off = FormatterSettings {
            add_braces: false,
            reflow_strings: false,
            ..FormatterSettings::default()
        };
        let read = |text: String| parse(&source(&text), VERSION).unwrap();
        let mut answers = Vec::new();
        for levels in (50..2_000).step_by(50) {
            let before = read(nested("if (c)", "", levels));
            if !before.errors.is_empty() {
                break;
            }
            let after = read(nested("if (c) {", "}", levels)).tree;
            answers.push(kept(&before.tree, &after, &default));
            let is_right = matches!(
                kept(&before.tree, &after, &is_off),
                Err(Difference::Changed { .. } | Difference::SyntaxError)
            );
            assert!(is_right);
        }
        assert_eq!(answers.first(), Some(&Ok(())));
        assert_eq!(answers.last(), Some(&Err(Difference::TooDeep)));
        answers.dedup();
        assert_eq!(answers.len(), 2);
        // Another error is none of these.
        let before = read(nested("if (c)", "", 1)).tree;
        for text in [
            "class A { void a() { if (c) { b(; } }",
            "class A { ) }",
            "class A { int",
        ] {
            let after = read(text.to_owned()).tree;
            let answer = kept(&before, &after, &default);
            assert_eq!(answer, Err(Difference::SyntaxError), "{text}");
        }
    };
    let thread = std::thread::Builder::new().stack_size(STACK_SIZE);
    thread.spawn(check).unwrap().join().unwrap();
}

#[test]
fn the_empty_parentheses_of_an_annotation_may_be_gone_while_the_option_is_on() {
    let is_off = FormatterSettings {
        remove_empty_annotation_parentheses: false,
        ..FormatterSettings::default()
    };
    let takes = |before: &str, after: &str, settings: &FormatterSettings| {
        check_at(VERSION, before, after, settings)
    };
    let default = FormatterSettings::default();
    for (before, after) in [
        ("@A() class B { }", "@A class B { }"),
        (
            "@A.B( ) /* a */ @C class D { }",
            "@A.B /* a */ @C class D { }",
        ),
        (
            "@A(b = {@B(), @C()}) class D { }",
            "@A(b = {@B, @C()}) class D { }",
        ),
        (
            "class A { int @B() [] c() { return (@D() int) 1; } }",
            "class A { int @B [] c() { return (@D int) 1; } }",
        ),
        (
            "class A { final @B() static @C() int a; }",
            "class A { final @B static @C int a; }",
        ),
    ] {
        assert!(takes(before, after, &default), "{before}");
        assert!(!takes(before, after, &is_off), "{before}");
        assert!(!takes(after, before, &default), "{after}");
    }
    for (before, after) in [
        ("@A(/* a */) class B { }", "@A /* a */ class B { }"),
        ("@A(/* a */) class B { }", "@A class B { }"),
        ("@A /* a */ () class B { }", "@A /* a */ class B { }"),
        ("@A(§0020) class B { }", "@A§0020 class B { }"),
        ("@A({}) class B { }", "@A class B { }"),
        ("@A(1) class B { }", "@A class B { }"),
        ("@A() @B(1) class C { }", "@A(1) @B class C { }"),
        (
            "/* @formatter:off */ @A() class B { }",
            "/* @formatter:off */ @A class B { }",
        ),
        ("class A { int a = b(); }", "class A { int a = b; }"),
    ] {
        assert!(!takes(before, after, &default), "{before}");
    }
}

#[test]
fn the_parentheses_around_a_name_before_an_arrow_may_be_gone_while_the_option_is_on() {
    let is_off = FormatterSettings {
        remove_lambda_parameter_parentheses: false,
        ..FormatterSettings::default()
    };
    let takes = |before: &str, after: &str, settings: &FormatterSettings| {
        let class = |given: &str| format!("class A {{ B b = {given}; }}");
        check_at(VERSION, &class(before), &class(after), settings)
    };
    let default = FormatterSettings::default();
    for (before, after) in [
        ("(a) -> b", "a -> b"),
        ("( _ ) -> { }", "_ -> { }"),
        ("/* a */ (var) /* b */ -> c", "/* a */ var /* b */ -> c"),
        ("(a) -> (b) -> (c) -> d", "a -> (b) -> c -> d"),
        (
            "b((c) -> { return (d) -> 1; }, (e))",
            "b(c -> { return d -> 1; }, (e))",
        ),
    ] {
        assert!(takes(before, after, &default), "{before}");
        assert!(!takes(before, after, &is_off), "{before}");
        assert!(!takes(after, before, &default), "{after}");
    }
    for (before, after) in [
        ("(a) -> b", "b -> b"),
        ("(/* a */ b) -> c", "/* a */ b -> c"),
        ("(/* a */ b) -> c", "b -> c"),
        ("(a /* b */) -> c", "a /* b */ -> c"),
        ("(a§0020) -> b", "a§0020 -> b"),
        ("(var a) -> b", "a -> b"),
        ("(A a) -> b", "a -> b"),
        ("(a, b) -> c", "a -> c"),
        ("(a) -> (b)", "a -> b"),
        ("() -> (a)", "() -> a"),
        (
            "/* @formatter:off */ (a) -> b",
            "/* @formatter:off */ a -> b",
        ),
    ] {
        assert!(!takes(before, after, &default), "{before}");
    }
}

#[test]
fn imports_in_another_order_are_taken_while_the_option_is_on() {
    let is_off = FormatterSettings {
        sort_imports: false,
        ..FormatterSettings::default()
    };
    for (before, after) in [
        (
            "import b.B; import a.A; class C { A a; B b; }",
            "import a.A; import b.B; class C { A a; B b; }",
        ),
        // The comments that go with an import.
        (
            "package p; // p\n// b\nimport b.*; /* c */ // d\n\n// a\nimport a./*e*/ *; /** f */ ;",
            "package p; // p\n// a\nimport a./*e*/ *;\n// b\nimport b.*; /* c */ // d\n/** f */ ;",
        ),
        (
            "/* head */\n\n/* b */ import b.*; import a.*;",
            "/* head */\n\nimport a.*; /* b */ import b.*;",
        ),
    ] {
        assert!(
            check_at(
                JavaVersion::JAVA_26,
                before,
                after,
                &FormatterSettings::default()
            ),
            "{before}"
        );
        assert!(
            !check_at(JavaVersion::JAVA_26, before, after, &is_off),
            "{before}"
        );
    }
}

#[test]
fn imports_in_an_order_that_may_change_something_are_a_difference() {
    for (before, after) in [
        // A comment that went with another import, or with none, or that left the head.
        (
            "import b.*; // b\nimport a.*;",
            "import a.*; // b\nimport b.*;",
        ),
        (
            "import b.*;\n// a\nimport a.*;",
            "import a.*;\n// a\nimport b.*;",
        ),
        (
            "import b.*;\nimport a.*;\n// c\n",
            "import a.*;\n// c\nimport b.*;",
        ),
        (
            "/* head */\n\nimport b.*; import a.*;",
            "import a.*; /* head */ import b.*;",
        ),
        // A documentation comment that has come to document the class.
        (
            "import b.*;\n/** a */ import a.*; class C { }",
            "import a.*; import b.*;\n/** a */ class C { }",
        ),
        (
            "import b.*; import a.*; /** a */ class C { }",
            "/** a */ import a.*; import b.*; class C { }",
        ),
        // The first of two repeated imports that is gone.
        (
            "import q.H.I; import q.*; import q.H.§0049; class C { I i; }",
            "import q.*; import q.H.§0049; class C { I i; }",
        ),
        // Another order that is not the style's.
        ("import a.*; import b.*;", "import b.*; import a.*;"),
        (
            "import static a.B.*; import a.*;",
            "import a.*; import static a.B.*;",
        ),
        // A region, and what goes with no import.
        (
            "import b.*; import a.*; // @formatter:off\n",
            "import a.*; // @formatter:off\nimport b.*;",
        ),
        ("import b.*; ; import a.*;", "import a.*; ; import b.*;"),
        (
            "import b.*;§0020 import a.*;",
            "import a.*;§0020 import b.*;",
        ),
        (
            "§0020 import b.*; import a.*;",
            "§0020 import a.*; import b.*;",
        ),
        ("import§0020b.*; import a.*;", "import a.*; import§0020b.*;"),
    ] {
        assert!(
            !check_at(
                JavaVersion::JAVA_17,
                before,
                after,
                &FormatterSettings::default()
            ),
            "{before}"
        );
    }
}

/// A region leaves the whole section as written, also when it would move as a whole, and so does an escape of
/// whitespace right after the imports. A documentation comment before the first import stays there.
#[test]
fn imports_that_change_places_beside_a_region_an_escape_or_documentation_are_a_difference() {
    let settings = FormatterSettings::default();
    for (before, after) in [
        (
            "import b.*;\n/* @formatter:off */ import a.*; /* @formatter:on */\nclass C { }",
            "/* @formatter:off */ import a.*; /* @formatter:on */\nimport b.*;\nclass C { }",
        ),
        (
            "import b.*; import a.*;§0020 class C { }",
            "import a.*; import b.*;§0020 class C { }",
        ),
        (
            "package p; /** a */ import b.*; import a.*;",
            "package p; import a.*; /** a */ import b.*;",
        ),
    ] {
        assert!(!check_at(VERSION, before, after, &settings), "{before}");
    }
}

#[test]
fn imports_at_java_8_keep_what_is_before_one_of_a_member() {
    let class = "class C { A a; B b; D d; I i; } class c { }";
    for (before, after, is_taken) in [
        ("import q.B; import q.A;", "import q.A; import q.B;", true),
        ("import q.B; import q.*;", "import q.*; import q.B;", true),
        (
            "import static r.H.*; import q.B; import q.A;",
            "import static r.H.*; import q.A; import q.B;",
            true,
        ),
        (
            "import q.B; import static r.H.*;",
            "import static r.H.*; import q.B;",
            false,
        ),
        (
            "import static r.H.*; import static r.G.*;",
            "import static r.G.*; import static r.H.*;",
            false,
        ),
        (
            "import r.H.*; import q.B;",
            "import q.B; import r.H.*;",
            false,
        ),
        (
            "import r.H.I; import q.B;",
            "import q.B; import r.H.I;",
            false,
        ),
        (
            "import q.B; import p.c.D;",
            "import p.c.D; import q.B;",
            false,
        ),
        (
            "import static p.C.*; import q.B; import q.A;",
            "import static p.C.*; import q.A; import q.B;",
            false,
        ),
        // One that is gone, which nothing uses.
        ("import r.H.X; import q.B;", "import q.B;", false),
        ("import static r.H.x; import q.B;", "import q.B;", false),
        ("import p.c.X; import q.B;", "import q.B;", false),
        ("import q.B; import r.H.X;", "import q.B;", false),
        ("import r.H.X;", "", false),
        ("import static r.H.x;", "", false),
        ("import p.C.X;", "", false),
        ("import static p.C.X;", "", false),
        ("import r.X;", "", true),
        ("import r.X; import q.B;", "import q.B;", true),
        (
            "import r.H.I; import r.H.I; import q.B;",
            "import r.H.I; import q.B;",
            true,
        ),
    ] {
        let [before, after] =
            [before, after].map(|imports| format!("package p; {imports} {class}"));
        let settings = FormatterSettings::default();
        assert_eq!(
            check_at(JavaVersion::JAVA_8, &before, &after, &settings),
            is_taken,
            "{before}"
        );
        assert!(
            check_at(JavaVersion::JAVA_9, &before, &after, &settings),
            "{before}"
        );
    }
}

/// The name of a type can start with a lowercase letter, but a static import is always of a member of one.
#[test]
fn an_import_that_moves_past_a_static_one_at_java_8_is_a_difference() {
    let settings = FormatterSettings::default();
    let before = "import q.B; import static q.c.d; class C { B b = d; }";
    let after = "import static q.c.d; import q.B; class C { B b = d; }";
    assert!(!check_at(JavaVersion::JAVA_8, before, after, &settings));
    assert!(check_at(JavaVersion::JAVA_9, before, after, &settings));
}

#[test]
fn an_import_that_is_gone_is_taken_only_when_it_adds_nothing() {
    let is_off = FormatterSettings {
        remove_unused_imports: false,
        ..FormatterSettings::default()
    };
    // The import, and what is after it.
    for (import, rest) in [
        ("import a.A;", "class C { }"),
        ("import static a.B.A;", "class C { }"),
        (
            "import a.A;",
            "class A { int A = a.A + b(); int c() { A: while (d) break A; } }",
        ),
        ("import a.A;", "class C { B c = d::A; }"),
        ("import a.A;", "// A\nclass C { String a = \"A\"; }"),
        ("import p.A;", "class C extends A { }"),
        ("import p.*;", "class C extends A { }"),
        ("import java.lang.*;", "class C extends A { }"),
        ("import a.*;", "import a.*; class C extends A { }"),
        (
            "import module a.b;",
            "import module a.b; class C extends A { }",
        ),
        ("import a.A;", "import a.A; class C extends A { }"),
        ("import/*b*/a.A;//c\n", "import a.B; class C extends B { }"),
    ] {
        let kept_comments = if import.contains("/*b*/") {
            "/*b*/ //c\n"
        } else {
            ""
        };
        let before = format!("package p; {import} {rest}");
        let after = format!("package p; {kept_comments} {rest}");
        assert!(
            check_at(
                JavaVersion::JAVA_26,
                &before,
                &after,
                &FormatterSettings::default()
            ),
            "{before}"
        );
        assert!(
            !check_at(JavaVersion::JAVA_26, &before, &after, &is_off),
            "{before}"
        );
    }
    for (import, rest) in [
        ("import a.A;", "class C extends A { }"),
        ("import a.A;", "class C extends §0041 { }"),
        ("import a.§0041;", "class C extends A { }"),
        ("import a.A;", "class C { A.B c; }"),
        ("import a.A;", "@A class C { }"),
        ("import a.A;", "/** {@link A} */ class C { }"),
        ("import a.A;", "/** {@link §0041#b} */ class C { }"),
        ("import a.A;", "/// [A]\nclass C { }"),
        ("import static a.B.A;", "class C { int c = A(); }"),
        ("import static a.B.*;", "class C { }"),
        ("import static p.A;", "class C extends A { }"),
        ("import a.*;", "class C { }"),
        ("import module a.b;", "class C { }"),
        ("import java.lang.String;", "class C { String a; }"),
        ("import java.lang.annotation.*;", "class C { }"),
        ("import p.q.A;", "class C extends A { }"),
        // Characters of a name that are no letters, and one that is ignored in it.
        ("import a.€b;", "/** {@link €b} */ class C { }"),
        (
            "import a.e\u{301}b;",
            "/** {@link e\u{301}b} */ class C { }",
        ),
        ("import a.b\u{AD}c;", "/** {@link bc} */ class C { }"),
        // An escape in the import, which goes too.
        ("import§0020a.A;", "class C { }"),
        // One right before it, which would come to stand beside what is after it.
        ("§0020import a.A;", "class C { }"),
        ("/** @deprecated */§0020import a.A;", "class C { }"),
        // A comment that is gone too, and one that would document the class.
        ("import a./*b*/A;", "class C { }"),
        ("/** @deprecated */ import a.A;", "class C { }"),
        ("// @formatter:off\nimport a.A;", "class C { }"),
    ] {
        let before = format!("package p;\n{import} {rest}");
        let (left, _) = import.rsplit_once("import").unwrap();
        let after = format!("package p;\n{left} {rest}");
        assert!(
            !check_at(
                JavaVersion::JAVA_26,
                &before,
                &after,
                &FormatterSettings::default()
            ),
            "{before}"
        );
    }
}

/// The markers are the same in both, on lines of their own, so only the rule that a region leaves the whole
/// section as written refuses it.
#[test]
fn an_import_that_is_gone_from_beside_a_region_is_a_difference() {
    let settings = FormatterSettings::default();
    let text = |import: &str| {
        format!("package p;\n// @formatter:off\n// @formatter:on\n{import}class C {{ }}")
    };
    assert!(!check_at(
        VERSION,
        &text("import a.A;\n"),
        &text(""),
        &settings
    ));
}

/// The version of the file reads no reference to `B` in these comments, or needs the import for a full name.
/// A newer JDK can find a reference where the version has text.
#[test]
fn an_import_that_a_documentation_comment_may_need_stays() {
    let settings = FormatterSettings::default();
    for (version, comment) in [
        // JDK 8 finds a type by its full name only with an import of it.
        (JavaVersion::JAVA_8, "{@link q.B}"),
        // A tag in the text of another, before Java 17.
        (JavaVersion::JAVA_11, "{@index a {@link B}}"),
        // A doctype before Java 10, a CDATA section before Java 20, and the attribute before Java 9.
        (JavaVersion::JAVA_9, "<!DOCTYPE a> {@code b {@link B} }"),
        (JavaVersion::JAVA_17, "<![CDATA[ {@code ]]> {@link B} }"),
        (
            JavaVersion::JAVA_8,
            "a < b <a data-x=\"a\"> <!-- {@link B} -->",
        ),
        // White space that can come to start a line.
        (VERSION, "\u{2003}<!-- {@link B} -->"),
    ] {
        let text = |import: &str| format!("{import}/** {comment} */ class C {{ }}");
        let (before, after) = (text("import q.B; "), text(""));
        assert!(
            !check_at(version, &before, &after, &settings),
            "{comment} at Java {}",
            version.number()
        );
    }
}

/// Whether the check takes one documentation comment for another, without their marks.
fn takes_comment(
    version: JavaVersion,
    before: &str,
    after: &str,
    settings: &FormatterSettings,
) -> bool {
    let [before, after] = [before, after].map(|text| format!("/**{text}*/ class A {{}}"));
    check_at(version, &before, &after, settings)
}

#[test]
fn the_words_of_a_documentation_comment_may_be_on_other_lines_while_the_option_is_on() {
    let is_off = FormatterSettings {
        format_doc_comments: false,
        ..FormatterSettings::default()
    };
    for (before, after) in [
        ("a", " a "),
        (" a\n * b", " a b "),
        (" a   b\t c ", "\n * a\n * b c\n "),
        (" a\n *\n * b ", "\n * a\n *\n * <p>b\n "),
        (" <p>a<P> b</p> ", "\n * a\n *\n * <p>b\n "),
        (" a<br/>b ", " a <br>\n * b "),
        (
            " a\n * @return   b\n *\n * c ",
            " a\n *\n * @return b\n *     <p>c ",
        ),
        (
            " <ul><li>a</li><li>b</li></ul>c ",
            "\n * <ul>\n *   <li>a\n *   <li>b\n * </ul>\n *\n * c ",
        ),
        (
            " a<pre>\n *  b\n * </pre>c ",
            " a\n *\n * <pre>\n *  b\n * </pre>\n *\n * c ",
        ),
        (
            " <h1>a </h1>b<blockquote>c</blockquote> ",
            " <h1>a </h1>\n *\n * b\n * <blockquote>\n * c\n * </blockquote> ",
        ),
        (" {@link   A\n * b} ", " {@link A b} "),
        (" <a   href=b>c</a> ", " <a href=b>c</a> "),
        (" a <!-- b --> c ", " a\n * <!-- b -->\n * c "),
        (
            " <p>a</p> <!-- b --> <p>c</p> <!-- d --> ",
            "\n * a\n * <!-- b -->\n *\n * <p>c\n * <!-- d -->\n ",
        ),
        (" * a ", " a "),
        (" @see \"a\n * b\" ", "\n * @see \"a b\"\n "),
        (" {@code a  b} c   d ", " {@code a  b} c d "),
    ] {
        let takes = |settings: &FormatterSettings| takes_comment(VERSION, before, after, settings);
        assert!(takes(&FormatterSettings::default()), "{before:?}");
        assert!(!takes(&is_off), "{before:?}");
        let version = JavaVersion::JAVA_8;
        assert!(
            takes_comment(version, before, after, &FormatterSettings::default()),
            "{before:?}"
        );
    }
}

#[test]
fn a_documentation_comment_that_says_something_else_is_a_difference() {
    for (before, after) in [
        // Words, and the white space between them.
        (" a b ", " a "),
        (" a b ", " b a "),
        (" a b ", " a b b "),
        (" a b ", " ab "),
        (" ab ", " a b "),
        (" a-\n * b ", " a-b "),
        (" <a href=b> c</a> ", " <a href=b>c</a> "),
        (" a {@link B} ", " a{@link B} "),
        (" a<!-- b --> ", " a <!-- b --> "),
        (" <!-- b -->a ", " <!-- b --> a "),
        // Paragraphs, and what else has a place of its own.
        (" a b ", " a\n *\n * b "),
        (" a\n *\n * b ", " a b "),
        (" a<p>b ", " a b "),
        // An empty line may become a `<p>`, and not the reverse.
        (" a\n *\n * <p>b ", " a\n *\n * b "),
        (" a<p>b ", " a\n *\n * b "),
        (" @return a\n *\n * <p>b ", " @return a\n *\n * b "),
        (" a\n *\n * b\n *\n * c ", " a\n *\n * <p>b\n *\n * c "),
        (" a<br>b ", " a b "),
        (" a<br class=c>b ", " a<br>b "),
        (" <p class=a>b ", " <p>b "),
        (" <p>a</p> b ", " a b "),
        (" <p>a</p><br>b ", " a<br>b "),
        (" <p>a</p> <!-- b --> c ", " a <!-- b --> c "),
        (" a <!-- b --> c ", " <p>a</p> <!-- b --> c "),
        (
            " <p>a</p>\n * <!-- b -->\n * <!-- c -->\n *\n * d ",
            " a\n * <!-- b -->\n * <!-- c -->\n *\n * d ",
        ),
        (" <p>a</p> <!-- b --><br>c ", " a <!-- b --><br>c "),
        (
            " <dl><dt>a</dt> <!-- b --> c</dl> ",
            " <dl><dt>a <!-- b --> c</dl> ",
        ),
        (" <ul><li>a</li> b</ul> ", " <ul><li>a b</ul> "),
        (" <ul><li></li>a</ul> ", " <ul><li>a</ul> "),
        (" <ul><li>a</ul> ", " <ul><li>a "),
        (" <h1>a </h1> ", " <h1>a</h1> "),
        (" @return a\n * b ", " @return a\n * <p>b "),
        // Copied text.
        (" {@code a  b} ", " {@code a b} "),
        (" {@code a\n * b} ", " {@code a b} "),
        (" {@value  #A} ", " {@value #A} b "),
        (" {@index \"a  b\" c} ", " {@index \"a b\" c} "),
        (" {@unknown a  b} ", " {@unknown a b} "),
        (" <code>a  b</code> ", " <code>a b</code> "),
        (" <pre>a  b</pre> ", " <pre>a b</pre> "),
        (" <pre>\n *  b\n *   c</pre> ", " <pre>\n * b\n * c</pre> "),
        (
            " <table><tr>  <td>a</table> ",
            " <table><tr> <td>a</table> ",
        ),
        (" <!-- a  b --> ", " <!-- a b --> "),
        (" <img alt=\"a  b\"> ", " <img alt=\"a b\"> "),
        // Block tags.
        (" a\n * @return b ", " a @return b "),
        (" a @return b ", " a\n * @return b "),
        (" @param a\n * @return b ", " @return b\n * @param a "),
        (" @throws A a ", " @exception A a "),
        // What marks a declaration for javac, which is not read as a tag in code.
        (" {@code a\n * @deprecated } ", " {@code a @deprecated } "),
        (" <!--\n * @deprecated --> ", " <!-- @deprecated --> "),
        ("\n *\u{2003}@deprecated a ", "\n * @deprecated a "),
        // What the tree does not show of a tag that is wrong.
        (
            "\n * @throws A: a\n * <pre>\n *   b\n * </pre> ",
            " @throws A: a <pre> b </pre> ",
        ),
        ("\n * @throws A: a\n *\n * b ", " @throws A: a b "),
        ("\n * @throws A: a\n *\n * <p>b ", " @throws A: a <p>b "),
        (" @see a-b {@code c  d} ", " @see a-b {@code c d} "),
        // One that is never laid out, and text that is no comment of the kind.
        ("* a  b ", "* a b "),
        (" a  b ", "* a b "),
    ] {
        for version in [JavaVersion::JAVA_8, JavaVersion::JAVA_17, VERSION] {
            let settings = FormatterSettings::default();
            assert!(
                !takes_comment(version, before, after, &settings),
                "{before:?} and {after:?}"
            );
        }
    }
}

#[test]
fn a_documentation_comment_is_compared_as_the_version_reads_it() {
    let settings = FormatterSettings::default();
    for (first, before, after) in [
        (JavaVersion::JAVA_9, " {@index a  b} ", " {@index a b} "),
        (
            JavaVersion::JAVA_10,
            " {@summary a  b} ",
            " {@summary a b} ",
        ),
        (JavaVersion::JAVA_16, " {@return a  b} ", " {@return a b} "),
        // The white space that all lines start with.
        (
            JavaVersion::JAVA_25,
            "\n *   <pre>\n *    b\n *   </pre>\n ",
            "\n * <pre>\n *  b\n * </pre>\n ",
        ),
    ] {
        for version in [JavaVersion::JAVA_8, first, VERSION] {
            assert_eq!(
                takes_comment(version, before, after, &settings),
                version >= first,
                "{before:?} at Java {}",
                version.number()
            );
        }
    }
}

/// JDKs read a block tag in some places that no line starts at: before Java 21 right after the name of
/// another, and at every version after an element that a line ends in. A line starts with a block tag
/// exactly when it did before.
#[test]
fn a_block_tag_that_comes_to_start_a_line_or_stops_is_a_difference() {
    let settings = FormatterSettings::default();
    for (inside, at_start) in [
        ("\n * @author @jdoe\n ", "\n * @author\n * @jdoe\n "),
        (
            "\n * @return @see \"a  b\"\n ",
            "\n * @return\n * @see \"a  b\"\n ",
        ),
        (
            "\n * @param a @Nullable the b\n ",
            "\n * @param a\n * @Nullable the b\n ",
        ),
        (
            "\n * @return @throws A: b\n ",
            "\n * @return\n * @throws A: b\n ",
        ),
        (
            "\n * a <b\n * id=c>@since 1\n ",
            "\n * a <b id=c>\n * @since 1\n ",
        ),
    ] {
        for version in [JavaVersion::JAVA_8, JavaVersion::JAVA_17, VERSION] {
            for (before, after) in [(inside, at_start), (at_start, inside)] {
                assert!(
                    !takes_comment(version, before, after, &settings),
                    "{before:?} and {after:?} at Java {}",
                    version.number()
                );
            }
            // One that is only moved.
            let moved = inside.replace("\n ", "\n     ");
            assert!(takes_comment(version, inside, &moved, &settings));
        }
    }
}

/// A comment that was laid out goes with its import, and one of a region stays as it is.
#[test]
fn a_documentation_comment_that_was_laid_out_is_the_same_for_the_other_rewrites() {
    let settings = FormatterSettings::default();
    let imports = "class C extends A { B b; }";
    let before = format!("import q.C;\n/** a\n  b */\nimport p.B;\nimport p.A;\n{imports}");
    let after = format!("import q.C;\n\n/** a b */\nimport p.B;\nimport p.A;\n{imports}");
    assert!(check_at(VERSION, &before, &after, &settings));
    // Two comments that say the same, of which one was laid out before.
    let before = "class A { /** a  b */ int a; /** a b */ int b; }";
    let after = "class A { /** a b */ int a; /** a\n * b */ int b; }";
    assert!(check_at(VERSION, before, after, &settings));
    let [before, after] =
        ["a  b", "a b"].map(|text| format!("// @formatter:off\n/** {text} */ class A {{}}"));
    assert!(!check_at(VERSION, &before, &after, &settings));
    // One that was laid out elsewhere lets nothing change in the region.
    let [before, after] = ["a  b", "a b"].map(|text| {
        format!("class A {{\n/** {text} */ int a;\n// @formatter:off\n/** {text} */ int b;\n}}")
    });
    assert!(!check_at(VERSION, &before, &after, &settings));
}

#[test]
fn block_tags_are_in_the_order_of_the_guide_or_as_they_were() {
    let sorted = FormatterSettings::default();
    let written = FormatterSettings {
        sort_doc_tags: false,
        ..FormatterSettings::default()
    };
    let tags = |order: &[usize]| {
        let tags = [
            "@deprecated a",
            "@see B",
            "@throws C c",
            "@return d {@code e  f}",
            "@exception G g",
            "@param h <ul><li>i</ul>",
            "@param<p>j",
        ];
        let tags: Vec<&str> = order.iter().map(|at| tags[*at]).collect();
        format!(" a\n *\n * {} ", tags.join("\n * "))
    };
    let all = [0, 1, 2, 3, 4, 5, 6];
    let right = [5, 6, 3, 2, 4, 0, 1];
    for version in [JavaVersion::JAVA_8, JavaVersion::JAVA_17, VERSION] {
        let takes =
            |after: &[usize], settings| takes_comment(version, &tags(&all), &tags(after), settings);
        assert!(takes(&right, &sorted));
        assert!(!takes(&right, &written));
        // Among the places that they held is no order of the guide.
        assert!(!takes(&[5, 1, 6, 3, 2, 4, 0], &sorted));
        // What is before the first of them stays there.
        let before = tags(&[1, 3, 5]);
        let takes_before = |after: &[usize]| takes_comment(version, &before, &tags(after), &sorted);
        assert!(takes_before(&[1, 5, 3]));
        assert!(!takes_before(&[5, 3, 1]));
        assert!(takes(&all, &sorted));
        assert!(takes(&all, &written));
        // Two in each other's place, and one that is gone.
        for one in all {
            let mut gone = right.to_vec();
            gone.remove(one);
            assert!(!takes(&gone, &sorted), "{gone:?}");
            for other in one + 1..right.len() {
                let mut swapped = right;
                swapped.swap(one, other);
                assert!(!takes(&swapped, &sorted), "{swapped:?}");
            }
        }
    }
}

/// The order of one comment says nothing about another with the same tags.
#[test]
fn the_order_of_block_tags_is_that_of_each_comment() {
    let sorted = "/**\n * a\n *\n * @param b c\n * @return d\n */";
    let written = "/**\n * a\n *\n * @return d\n * @param b c\n */";
    let file = |[one, two]: [&str; 2]| format!("class A {{\n{one}\nint e;\n{two}\nint f;\n}}");
    let settings = FormatterSettings::default();
    let takes = |before, after| {
        let [before, after] = [before, after].map(|both| tree(&file(both)).unwrap());
        kept(&before, &after, &settings).is_ok()
    };
    let before = [written, sorted];
    assert!(takes(before, [sorted, sorted]));
    assert!(takes(before, [written, sorted]));
    assert!(!takes(before, [written, written]));
    assert!(!takes(before, [sorted, written]));
}

/// What is between two items is in neither, and without the end tag it is in the first.
#[test]
fn an_end_of_an_item_that_is_gone_before_something_else_is_a_difference() {
    let settings = FormatterSettings::default();
    for version in [JavaVersion::JAVA_8, JavaVersion::JAVA_17, VERSION] {
        let takes = |before: &str, after: &str| takes_comment(version, before, after, &settings);
        for after_item in [
            "<ul><li>b</ul>",
            "<!-- b --> <ul><li>c</ul>",
            "\n *\n * <p>b",
            "<p class=b>c",
            "<pre>b</pre>",
            "<table><tr><td>b</table>",
            "<blockquote>b</blockquote>",
            "<h2>b</h2>",
            "<br>b",
        ] {
            for (list, item) in [("ul", "li"), ("dl", "dt"), ("dl", "dd")] {
                for text in ["a", "<ul><li>a</ul>"] {
                    let with = format!(" <{list}><{item}>{text}</{item}> {after_item}</{list}> ");
                    let without = format!(" <{list}><{item}>{text} {after_item}</{list}> ");
                    assert!(takes(&with, &with));
                    assert!(!takes(&with, &without), "{with:?}");
                    assert!(!takes(&without, &with), "{with:?}");
                }
            }
        }
        // One text more, after a list in the item.
        assert!(!takes(
            " <ul><li>a<ul><li>b</ul></li> c</ul> ",
            " <ul><li>a<ul><li>b</ul> c</ul> "
        ));
        for (with, without) in [
            (" <ul><li>a</li><li>b</li></ul>c ", " <ul><li>a<li>b</ul>c "),
            (" <p>a</p><ul><li>b</li></ul> ", " <p>a<ul><li>b</ul> "),
            (
                " <dl><dd>a</dd></dl>\n * @return b ",
                " <dl><dd>a</dl>\n * @return b ",
            ),
        ] {
            assert!(takes(with, without), "{with:?}");
        }
    }
}

/// JDK 21 and 22 were seen to read `@@` in a tag as one `@` once a line has ended in the tag, and the same
/// for the other escapes. So a line may neither start nor stop to end there.
#[test]
fn a_line_that_ends_in_a_tag_with_a_possible_escape_is_a_difference_at_java_21_and_22() {
    let settings = FormatterSettings::default();
    for (one, two) in [
        (" {@link A b @@} ", " {@link A\n * b @@} "),
        (" {@summary a b@@c} ", " {@summary a\n * b@@c} "),
        (" {@linkplain A b @*} ", " {@linkplain A\n * b @*} "),
        (" {@return b *@/} ", " {@return\n * b *@/} "),
    ] {
        for (version, is_taken) in [
            (JavaVersion::JAVA_21, false),
            (JavaVersion::JAVA_22, false),
            (JavaVersion::JAVA_23, true),
            (VERSION, true),
        ] {
            for (before, after) in [(one, two), (two, one)] {
                let takes = takes_comment(version, before, after, &settings);
                assert_eq!(takes, is_taken, "{before:?} at Java {}", version.number());
            }
        }
    }
    let (before, after) = (" {@code a @@}  b @@ ", " {@code a @@} b\n * @@ ");
    assert!(!takes_comment(
        JavaVersion::JAVA_21,
        before,
        after,
        &settings
    ));
    let after = " {@code a @@}\n * b @@ ";
    assert!(takes_comment(
        JavaVersion::JAVA_21,
        before,
        after,
        &settings
    ));
}

/// Each word of a comment that is gone, doubled or in the place of the next.
#[test]
fn a_word_of_a_documentation_comment_that_changed_is_never_taken() {
    let text = "\n * One two <b>three</b> four.\n *\n * <p>Five {@link A#b(int) six} seven.\n *\n \
                * <ul>\n *   <li>eight\n *   <li>nine {@code ten  eleven}\n * </ul>\n *\n \
                * <pre>\n *   twelve  thirteen\n * </pre>\n *\n * @param a fourteen\n \
                * @return fifteen &lt; sixteen\n ";
    let words: Vec<&str> = text.split_inclusive(' ').collect();
    let settings = FormatterSettings::default();
    for version in [JavaVersion::JAVA_8, VERSION] {
        assert!(takes_comment(version, text, text, &settings));
        for (at, word) in words.iter().enumerate() {
            if word.trim_matches([' ', '\n', '*']).is_empty() {
                continue;
            }
            let mut others = vec![String::new(), [word, *word].concat()];
            others.extend(
                word.trim_end()
                    .strip_suffix('.')
                    .map(|word| format!("{word} ")),
            );
            for other in others {
                let mut changed = words.clone();
                changed[at] = &other;
                assert!(
                    !takes_comment(version, text, &changed.concat(), &settings),
                    "{word:?} as {other:?}"
                );
            }
        }
    }
}

#[test]
fn a_region_is_the_same_but_for_its_line_endings() {
    let region =
        |text: &str| format!("class A {{ /*@formatter:off*/{text}/*@formatter:on*/ int  z; }}");
    for (before, after) in [
        ("int  a;\n\n int b;", "int  a;\r\n\r\n int b;"),
        ("int  a;\r int b; // c \n", "int  a;\n int b; // c \n"),
        ("int  a;§000d\r\n", "int  a;§000d \n"),
        (
            "Object a = \"\"\"\n  b \n\"\"\";",
            "Object a = \"\"\"\r  b \r\"\"\";",
        ),
    ] {
        let after = region(after).replace("int  z", "int z");
        assert_eq!(check(&region(before), &after), Ok(()), "{before:?}");
    }
    for (before, after) in [
        ("int  a;", "int a;"),
        ("int a;\n", "int a;"),
        ("int a;\n\n", "int a;\n"),
        ("int a; \n", "int a;\n"),
        ("int a;\n b();", "int a;\n  b();"),
        ("int a; // b \n", "int a; // b\n"),
        ("/* a\n b */", "/* a\n  b */"),
        (
            "Object a = \"\"\"\n  b \n\"\"\";",
            "Object a = \"\"\"\n  b\n\"\"\";",
        ),
        ("int a;", " int a;"),
        ("int a;§000a§000a", "int a;§000a §000a"),
        ("int a;\n\n", "int a;\n \n"),
    ] {
        // One whose code the parser does not read there says nothing.
        let [before, after] = [before, after].map(|text| region(&text.replace("b();", "int b;")));
        assert!(check(&before, &after).is_err(), "{before:?}");
    }
    // A space parts a carriage return from an escaped line feed, where the first is written.
    let [before, after, other] = ["\n§000a", "\r §000a", "\n §000a"]
        .map(|end| tree(&region(&format!("int a;{end}"))).unwrap());
    let is_cr = FormatterSettings {
        line_ending: LineEnding::Cr,
        ..FormatterSettings::default()
    };
    assert_eq!(kept(&before, &after, &is_cr), Ok(()));
    assert!(kept(&before, &other, &FormatterSettings::default()).is_err());
    // One that no comment ends has the whitespace at the end of the file.
    for (before, after, is_taken) in [
        (
            "//@formatter:off\nclass A { }\n\n",
            "//@formatter:off\r\nclass A { }\r\n\r\n",
            true,
        ),
        (
            "//@formatter:off\nclass A { }\n\n",
            "//@formatter:off\nclass A { }\n",
            false,
        ),
        (
            "//@formatter:off\nclass A { }",
            "//@formatter:off\nclass A { }\n",
            false,
        ),
        ("class A { }\n\n", "class A { }\n", true),
    ] {
        assert_eq!(check(before, after).is_ok(), is_taken, "{before:?}");
    }
}

/// Whether one text of a Markdown comment is taken for another, both without the `///` of the lines.
fn takes_lines(before: &str, after: &str, settings: &FormatterSettings) -> bool {
    let [before, after] = [before, after].map(|text| {
        let lines: Vec<String> = text.split('\n').map(|line| format!("/// {line}")).collect();
        format!("{}\nclass A {{}}", lines.join("\n"))
    });
    check_at(VERSION, &before, &after, settings)
}

#[test]
fn a_markdown_comment_may_have_its_words_on_other_lines_while_the_option_is_on() {
    let off = FormatterSettings {
        format_doc_comments: false,
        ..FormatterSettings::default()
    };
    for (before, after) in [
        ("a\nb  c", "a b c"),
        ("a\n\nb\n*c* d", "a\n\nb *c* d"),
        ("a\n   *b* c\nd", "a\n*b* c d"),
        ("{@inheritDoc}\n*a* b\nc", "{@inheritDoc}\n*a* b c"),
        ("a [b][A#c(int,\nd)]", "a\n[b][A#c(int,\nd)]"),
        ("a\n\nb\n\n\nc", "a\n\nb\n\nc"),
        ("*   a\n    b", "* a b"),
        ("a.\n\n> a\n> b", "a.\n\n> a b"),
        (">> a", "> > a"),
        ("a.\n\nb\n```\n x\n```", "a.\n\nb\n\n```\n x\n```"),
        ("> ```\n>  x\n> ```", ">```\n>  x\n>```"),
        ("a <br>b", "a <br>\nb"),
        ("a <pre></pre>\n  b\n  ===", "a <pre></pre>\nb\n==="),
        ("a {@index b <c>}", "a\n{@index b <c>}"),
        ("@return a\n@param b\n    c", "@param b c\n@return a"),
    ] {
        assert!(
            takes_lines(before, after, &FormatterSettings::default()),
            "{before}"
        );
        assert!(!takes_lines(before, after, &off), "{before}");
    }
}

#[test]
fn a_markdown_comment_that_says_something_else_is_a_difference() {
    let settings = FormatterSettings::default();
    for (before, after) in [
        ("a b", "a\n\nb"),
        ("a\n\nb", "a b"),
        ("a - b", "a\n- b"),
        // A line that is out of the item with a snippet.
        (
            "1. a\n{@snippet :\n b\n}\nc\n===",
            "1. a\n   {@snippet :\n b\n}\n   c ===",
        ),
        // A snippet, whose line has no Markdown to the JDK.
        ("{@snippet :\n a\n}\n*b*", "{@snippet :\n a\n} *b*"),
        // References.
        ("[A#b(int, C)]", "[A#b(int,\nC)]"),
        ("a\n\n> [b c][A]", "a\n\n> [b\n> c][A]"),
        ("a\\ \nb", "a\\\nb"),
        ("a\n    *b* c", "a\n*b* c"),
        (
            "*   a\n    ```\n    # c\n    ```",
            "* a\n  ```\n  # c\n  ```",
        ),
        (
            "<p>a\n<pre>\nb\n\nc\nd\n</pre>",
            "<p>a\n<pre>\nb\n\nc d </pre>",
        ),
        ("@param b\n```\n}\n```", "@param b\n\n  ```\n  }\n  ```"),
        (
            "1.  a\n    {@snippet :\n     b\n    }\n\n    c",
            "1. a\n   {@snippet :\n     b\n    }\n\n   c",
        ),
        ("a (e.g. b) *c* d", "a (e.g. b)\n*c* d"),
        ("a (e.g. b `)`) *c* d", "a (e.g. b `)`)\n*c* d"),
        ("* a\n    * b", "* a\n  * b"),
        (
            "{@inheritDoc}\n\na [A] b\nc",
            "{@inheritDoc}\n\na [A] b\n\nc",
        ),
        ("{@inheritDoc}\n*a* b. c", "{@inheritDoc} *a* b. c"),
        ("\n- a\n- b\n\nc", "- a\n- b\n\nc"),
        (
            "{@snippet :\n a\n}\n| b |\n|---|",
            "{@snippet :\n a\n}\n| b | |---|",
        ),
        ("{@snippet :\n a\n}\n    b", "{@snippet :\n a\n}\nb"),
        ("{@snippet :\n a\n}\n<b>\nc", "{@snippet :\n a\n}\n<b> c"),
        (
            "@param b\n    a\n    - c\n\n      d",
            "@param b a - c\n\n      d",
        ),
        ("a [ A ] b", "a [\nA ] b"),
        ("a [ A ] b", "a [ A\n] b"),
        ("a <pre>b\nc</pre>", "a <pre>b c</pre>"),
        ("# <pre>\nb\nc</pre>", "# <pre>\nb c</pre>"),
        ("a <pre>b\nc</pre>\n---", "a <pre>b c</pre>\n---"),
        ("| <pre> |\n|---|\n\nb\nc", "| <pre> |\n|---|\n\nb c"),
        ("a  \nb", "a b"),
        // After such an end of a line, one that ends in a mark is one as well.
        ("a  \n*b*\nc", "a  \n*b* c"),
        ("a\\\nb\n*c* d", "a\\\nb *c*\nd"),
        ("a\\\nb", "a\\ b"),
        ("- a\n- b", "- a\n\n- b"),
        ("- a\n  - b", "- a\n- b"),
        ("- a", "* a"),
        ("# a\nb", "# a b"),
        ("## a", "# a"),
        ("a\n===", "# a"),
        ("> a\n\nb", "> a\nb"),
        ("```\n x\n```", "```\nx\n```"),
        ("```\na\nb\n```", "```\na b\n```"),
        ("```\na\n\nb\n```", "```\na\nb\n```"),
        ("a\n\n    b\n     c", "a\n\n    b\n    c"),
        ("<pre>\n  a\n</pre>", "<pre>\n a\n</pre>"),
        (
            "- a\n    <pre>\n     b\n    </pre>",
            "- a\n  <pre>\n   b\n  </pre>",
        ),
        (
            "> a\n>   <pre>\n>    b\n>   </pre>",
            "> a\n> <pre>\n>  b\n> </pre>",
        ),
        (
            ">- a\n>   <pre>\n>    b\n>   </pre>",
            "> - a\n>    <pre>\n>     b\n>    </pre>",
        ),
        ("`a  b`", "`a b`"),
        ("`a\nb`", "`a b`"),
        ("a `b` c", "a`b` c"),
        ("[a](b \"c  d\")", "[a](b \"c d\")"),
        ("a\n\n[b]: c", "a\n\n[b]: d"),
        ("<a b=\"c  d\">e</a>", "<a b=\"c d\">e</a>"),
        ("{@code a\n  b}", "{@code a\nb}"),
        ("@param a b\n@return c", "@return c\n@param a b"),
        ("@param a\n  - b\n  - c", "@param a\n  - b\n- c"),
    ] {
        assert!(!takes_lines(before, after, &settings), "{before}");
    }
    // A run that documents nothing, and a banner.
    for (start, end) in [("", "\n/// d\nclass A {}"), ("/", "class A {}")] {
        let [before, after] =
            ["/// a\n/// b", "/// a b"].map(|text| format!("{start}{text}\n{end}"));
        assert!(!check_at(VERSION, &before, &after, &settings), "{before}");
    }
}

/// The JDK reads the text of an inline tag apart. So a line that ends on the page inside one says nothing of the
/// lines after the tag, and one outside of it does.
#[test]
fn a_line_break_in_an_inline_tag_makes_none_after_the_tag() {
    let settings = FormatterSettings::default();
    for (before, after) in [
        ("{@index a a\\\nb}* c", "{@index a a\\\nb}*\nc"),
        ("{@summary a  \nb}*c* d", "{@summary a  \nb}*c*\nd"),
    ] {
        assert!(takes_lines(before, after, &settings), "{before}");
    }
    for (before, after) in [
        ("a\\\n{@index b c\\\nd}* e", "a\\\n{@index b c\\\nd}*\ne"),
        (
            "{@index a b\\\nc} d\\\n*e* f",
            "{@index a b\\\nc} d\\\n*e*\nf",
        ),
    ] {
        assert!(!takes_lines(before, after, &settings), "{before}");
    }
}

/// The page has all white space after the name of the tag but one space. It shows where no other is before
/// the tag.
#[test]
fn text_may_come_up_to_the_name_of_its_tag_where_the_page_stays_the_same() {
    let settings = FormatterSettings::default();
    let takes = |before: &str, after: &str| {
        let [first, second] =
            [before, after].map(|text| format!(" {} ", text.replace('\n', "\n * ")));
        let versions = [JavaVersion::JAVA_8, JavaVersion::JAVA_17, VERSION];
        let taken = versions.map(|version| takes_comment(version, &first, &second, &settings));
        assert_eq!(
            taken,
            [takes_lines(before, after, &settings); 3],
            "{before:?}"
        );
        taken == [true; 3]
    };
    for (before, after) in [
        ("a {@code\nb} c", "a {@code b} c"),
        ("a {@code  \n   b} c", "a {@code b} c"),
        ("a\n{@code\nb} c", "a {@code b} c"),
        ("{@code\nb  c\n d} e", "{@code b  c\n d} e"),
        ("a\n\n@return {@code\nb} c", "a\n\n@return {@code b} c"),
        ("a {@literal\nb} c", "a {@literal b} c"),
        ("a {@literal b} c", "a {@literal\nb} c"),
        ("a ({@literal b  c}) d", "a ({@literal b\nc}) d"),
        ("a ({@literal\nb}) d", "a ({@literal\nb})\nd"),
        // Half of the line ending is an escape.
        ("a {@code§000d\nb} c", "a {@code b} c"),
        ("{@code  §000d\n  /} c", "{@code /} c"),
        ("a ({@literal§000d\nb}) d", "a ({@literal\nb})\nd"),
    ] {
        assert!(takes(before, after), "{before:?}");
    }
    for (before, after) in [
        ("a ({@code\nb}) c", "a ({@code b}) c"),
        ("a ({@literal\nb}) c", "a ({@literal b}) c"),
        ("a ({@literal b}) c", "a ({@literal\nb}) c"),
        ("a ({@literal  b}) c", "a ({@literal b}) c"),
        ("a ({@literal\n}) c", "a ({@literal }) c"),
        ("{@return {@literal\n}} c", "{@return {@literal }} c"),
        ("a <b>{@code\nb}</b> c", "a <b>{@code b}</b> c"),
        ("a {@code\n} c", "a {@code } c"),
        ("a {@code  b} c", "a {@code b} c"),
        ("a {@code b} c", "a {@code\nb c} c"),
        ("a <pre>{@code\nb}</pre>", "a <pre>{@code b}</pre>"),
        ("a ({@code§000d\nb}) c", "a ({@code b}) c"),
        ("a ({@literal§000d\nb}) c", "a ({@literal b}) c"),
        ("a {@code§000d\n} c", "a {@code } c"),
        ("a {@code§000d\n\nb} c", "a {@code b} c"),
    ] {
        assert!(!takes(before, after), "{before:?}");
    }
    // A line end that is an escape as a whole is text of its line, which the style leaves as it is.
    assert!(!takes_comment(
        VERSION,
        " a {@code§000db} c ",
        " a {@code b} c ",
        &settings
    ));
    let [before, after] = ["\n * ", " "].map(|space| format!(" {{@return {{@code{space}b}} c}} "));
    assert!(takes_comment(VERSION, &before, &after, &settings));
    // Before the label of a link, white space of the file is none of the page.
    for tag in ["code", "literal"] {
        let [before, after] =
            ["\n * ", " "].map(|space| format!(" a ({{@link A {{@{tag}{space}b}}}}) c "));
        assert!(!takes_comment(VERSION, &before, &after, &settings), "{tag}");
    }
    // The same for a `@see`, whose label the page can have right after a name it does not know.
    for (before, after) in [
        ("a\n\n@see B {@code\nb} c", "a\n\n@see B {@code b} c"),
        ("a\n\n@see B {@literal\nb} c", "a\n\n@see B {@literal b} c"),
        ("a\n\n@see B\n{@code\nb} c", "a\n\n@see B {@code b} c"),
    ] {
        assert!(!takes(before, after), "{before:?}");
    }
    assert!(takes(
        "a\n\n@see B b {@code\nb} c",
        "a\n\n@see B b {@code b} c"
    ));
    // The tag itself may come up to the reference.
    for tag in ["code", "literal"] {
        let [before, after] = ["\n", " "].map(|space| format!("a\n\n@see B{space}{{@{tag}\nb}} c"));
        assert!(takes(&before, &after), "{before:?}");
    }
}

/// White space after what starts a line of the page shows nowhere.
#[test]
fn code_that_starts_a_line_of_the_page_may_come_up_to_the_name_of_its_tag() {
    let settings = FormatterSettings::default();
    // The parts of a `{@return}` that start on a line of the page.
    for start in ["<p>", "<br>", "<ul><li>", "</ul>", "<h1>", "<blockquote>"] {
        for tag in ["code", "literal"] {
            let [before, after] =
                ["\n * ", " "].map(|space| format!(" {{@return a {start}{{@{tag}{space}b}}}} "));
            assert!(
                takes_comment(VERSION, &before, &after, &settings),
                "{before}"
            );
        }
    }
    // White space after a `<br>` shows nowhere.
    for tag in ["code", "literal"] {
        let [before, after] = ["\n", " "].map(|space| format!("a<br>{{@{tag}{space}b}} c"));
        assert!(takes_lines(&before, &after, &settings), "{before:?}");
    }
    // The parts of a comment that start on a line of the page.
    for start in ["<p>", "a<br>", "<ul><li>", "<h1>", "<pre>a</pre>"] {
        let [before, after] = ["\n * ", " "].map(|space| format!(" {start}{{@code{space}b}} "));
        assert!(
            takes_comment(VERSION, &before, &after, &settings),
            "{before}"
        );
    }
    // A mark that starts a line can end the summary, and one of a quote is a part of the text.
    for (before, after) in [
        ("a {@code\n- b} c", "a {@code - b} c"),
        ("a\n\n> b {@code\n> c} d", "a\n\n> b {@code c} d"),
        ("a\n\n> b {@code\n> c} d", "a\n\n> b {@code > c} d"),
        ("```\n{@code\nb}\n```", "```\n{@code b}\n```"),
    ] {
        assert!(!takes_lines(before, after, &settings), "{before:?}");
    }
}

/// The JDK does not see the two characters after a backslash, and the one after a `{@@`. Without the white
/// space the end of the line would be one of them.
#[test]
fn a_markdown_comment_without_white_space_that_is_hidden_is_a_difference() {
    let settings = FormatterSettings::default();
    for (before, after) in [
        (
            "a\n\n@param b c \\* \n@return d",
            "a\n\n@param b c \\*\n@return d",
        ),
        ("a \\* \n\n    {@code b} c", "a \\*\n\n    {@code b} c"),
        ("a \\* ", "a \\*"),
        ("a \\ ", "a \\"),
        ("a \\ \n", "a \\\n"),
        ("a { ", "a {"),
        ("a §007b@@ \nb", "a §007b@@\nb"),
        ("a \\*\t\nb", "a \\* b"),
        ("a {@@ \nb", "a {@@\nb"),
        ("a §005c* \nb", "a §005c*\nb"),
        ("a §uu005C§002a \nb", "a §uu005C§002a\nb"),
        ("a §005c \nb", "a §005c\nb"),
        ("a {@@\n \n@return b", "a {@@\n\n@return b"),
    ] {
        assert!(!takes_lines(before, after, &settings), "{before}");
        assert!(takes_lines(before, before, &settings), "{before}");
    }
}

/// The JDK ends a line on the page as the last line that ended in text did. White space after a mark is text.
#[test]
fn a_markdown_comment_without_white_space_that_stops_a_line_break_is_a_difference() {
    let settings = FormatterSettings::default();
    for (before, after) in [
        ("a  \n`b` \nc", "a  \n`b`\nc"),
        ("a  \n`b`\n<c>\t\nd", "a  \n`b`\n<c>\nd"),
        ("a  \nb\\\n&amp; \nd", "a  \nb\\\n&amp;\nd"),
        ("- a  \n  `b` \n  c", "- a  \n  `b`\n  c"),
        ("a  \n b `b` \nc", "a  \nb `b`\nc"),
        ("a  \n`b\nc` \nd", "a  \n`b\nc`\nd"),
        ("a  \n[x `b` \nd](y)", "a  \n[x `b`\nd](y)"),
        ("a  \n[x ![i](j) \nc](y) d", "a  \n[x ![i](j)\nc](y) d"),
        ("a  \nb \\.\n`c` \nd", "a  \nb \\.\n`c`\nd"),
        ("a§005c\\§0020 \nb", "a§005c\\§0020\nb"),
        ("a  \n§005c\\§0060 \nb", "a  \n§005c\\§0060\nb"),
        ("a  \n§0060b§0060 \nc", "a  \n§0060b§0060\nc"),
        ("a§0020 \n`b` \nc", "a§0020 \n`b`\nc"),
        ("a§0020 \nb", "a§0020\nb"),
    ] {
        assert!(!takes_lines(before, after, &settings), "{before}");
        assert!(takes_lines(before, before, &settings), "{before}");
    }
    // Nothing in a line above says whether two spaces are further up than the formatter looks.
    let [before, after] = [" ", ""].map(|end| format!("a  \n{}`c`{end}\nd", "`b`\n".repeat(70)));
    assert!(!takes_lines(&before, &after, &settings));
    assert!(!takes_lines("a  \nb \\.\nc", "a  \nb \\. c", &settings));
    for (before, after) in [
        ("a  \nb  §0063\nd", "a  \nb §0063 d"),
        ("a  \n` \n`b\nc", "a  \n`\n`b\nc"),
        ("a  \n[x](y 'c] \nd')", "a  \n[x](y 'c]\nd')"),
        (
            "a  \n![x `b`](y 'c] \nd')\ne",
            "a  \n![x `b`](y 'c]\nd')\ne",
        ),
        ("a  \n`c* \nd`b\ne", "a  \n`c*\nd`b\ne"),
        ("a \\§002a \nb", "a \\§002a b"),
        ("a\nis\\§0020", "a is\\§0020"),
        ("a  \nb  c \nd", "a  \nb c\nd"),
        ("a  \n{@code b} \nc", "a  \n{@code b}\nc"),
        ("a\n`b` \nc", "a\n`b`\nc"),
        ("a  \n`b` \n\nc", "a  \n`b`\n\nc"),
    ] {
        assert!(takes_lines(before, after, &settings), "{before}");
    }
}

/// Two `///` lines are one comment when exactly one line end is between them, written out or as an escape.
/// So one more or less takes a line out of what the JDK reads, or adds one to it.
#[test]
fn a_markdown_comment_with_another_line_end_beside_an_escape_is_a_difference() {
    let around = |lines: &str| {
        [
            format!("{lines}\npackage a;"),
            format!("{lines}\nclass A {{ }}"),
            format!("{lines}\nmodule a {{ }}"),
            format!("class A {{\n{lines}\nint a; }}"),
            format!("class A {{\n{lines}\nvoid a() {{ }} }}"),
        ]
    };
    for (one, two) in [
        ("/// a§000a /// b", "/// a§000a\n/// b"),
        ("/// a§000d/// b", "/// a§000d \n/// b"),
        ("/// a\n§0020/// b", "/// a\n§0020\n/// b"),
        ("//// a§000a /// b", "//// a§000a\n/// b"),
        ("/// a§0020§000a/// b", "/// a§0020§000a\n/// b"),
    ] {
        for (one, two) in around(one).iter().zip(around(two)) {
            assert!(check(one, &two).is_err(), "{one}");
            assert!(check(&two, one).is_err(), "{one}");
            assert_eq!(check(one, one), Ok(()));
            assert_eq!(check(&two, &two), Ok(()));
        }
    }
    for (before, after) in [
        // The lines are the same comment, or are two in both.
        (
            "/// a§000a /// b\nclass A { }",
            "/// a§000a/// b\n\nclass A { }",
        ),
        (
            "/// a§000a\n/// b\nclass A { }",
            "/// a§000a\n\n/// b\nclass A { }",
        ),
        // They document nothing.
        (
            "class A { /// a§000a /// b\n}",
            "class A {\n/// a§000a\n/// b\n}",
        ),
    ] {
        assert_eq!(check(before, after), Ok(()), "{before}");
    }
}

/// The JDK leaves out the marker of an item with white space after it, but for a `-`, at the end of a
/// description. Without the white space it is text.
#[test]
fn a_markdown_comment_without_the_white_space_after_a_marker_alone_is_a_difference() {
    let settings = FormatterSettings::default();
    for (before, after) in [
        ("a\n10. ", "a\n10."),
        ("a\n10. ", "a 10."),
        ("a\n+ ", "a\n+"),
        ("a\n10§002e ", "a\n10§002e"),
        ("a\n§0031. ", "a\n§0031."),
        ("a\n\n§0040return + ", "a\n\n§0040return +"),
        ("a\n\n@return b\n* ", "a\n\n@return b\n*"),
        ("a\n\n@return 1)\t\n@since 2", "a\n\n@return 1)\n@since 2"),
        ("> - + ", "> - +"),
        ("@see A#b(int, int) + ", "@see A#b(int, int) +"),
        ("a\n\n@param\nb 10. ", "a\n\n@param\nb 10."),
        ("a\n\n@see A#b(\nint) + ", "a\n\n@see A#b(\nint) +"),
    ] {
        assert!(!takes_lines(before, after, &settings), "{before}");
        assert!(!takes_lines(after, before, &settings), "{before}");
        assert!(takes_lines(before, before, &settings), "{before}");
    }
    assert!(takes_lines("a\n\n- b\n- ", "a\n\n- b\n-", &settings));
    // After a `///` in the text of the line, the marker is not alone.
    assert!(takes_lines("a\n/// + ", "a /// +", &settings));
}

/// The `>` that ends the type arguments of a name can start a line, where it is no mark of a quote.
#[test]
fn a_name_may_have_the_end_of_its_type_arguments_on_another_line() {
    let settings = FormatterSettings::default();
    for (before, after) in [
        ("@throws A<b\n> ", "@throws A<b >"),
        ("@throws A<b\n> c", "@throws A<b > c"),
        ("@see A<b\n>#c", "@see A<b >#c"),
        ("> a\n\n@throws A<b\n> c", "> a\n\n@throws A<b > c"),
    ] {
        assert!(takes_lines(before, after, &settings), "{before}");
        let (start, end) = after.rsplit_once('>').unwrap();
        assert!(
            !takes_lines(before, &format!("{start}{end}"), &settings),
            "{before}"
        );
    }
}

/// The mark of a quote is not a part of the text, so it is as if white space was before the tag.
#[test]
fn a_tag_may_have_a_space_before_it_after_the_mark_of_a_quote() {
    let settings = FormatterSettings::default();
    assert!(takes_lines(">{@literal b}", "> {@literal b}", &settings));
    assert!(!takes_lines(
        ">{@literal b}",
        "> {@literal\n> b}",
        &settings
    ));
    for tag in ["code", "literal"] {
        for (before, after) in [
            ("> a\n>{@ b}", "> a\n> {@ b}"),
            ("a\n\n> b\n>{@ c}", "a\n\n> b {@ c}"),
            ("a\n\n>> b\n>>{@ c} d", "a\n\n> > b\n> > {@ c} d"),
            ("a\n\n- > b\n  >{@ c}", "a\n\n- > b\n  > {@ c}"),
        ] {
            let [before, after] =
                [before, after].map(|text| text.replace("{@", &format!("{{@{tag}")));
            assert!(takes_lines(&before, &after, &settings), "{before:?}");
        }
    }
    // A `>` in the text is no mark.
    for (before, after) in [
        ("a\n\n> b ->{@code c}", "a\n\n> b -> {@code c}"),
        ("a\n\n> b ->{@literal\n> c}", "a\n\n> b -> {@literal\n> c}"),
    ] {
        assert!(!takes_lines(before, after, &settings), "{before:?}");
    }
}

/// The JDK reads the description from where it starts on the line of the tag, so nothing is before the fence.
#[test]
fn code_that_starts_on_the_line_of_a_block_tag_keeps_its_columns() {
    let settings = FormatterSettings::default();
    for start in [
        "@return ```",
        "@param a ```",
        "@throws B   ```",
        "- @return ```",
    ] {
        let text = |first: &str, second: &str| {
            format!("a.\n\n{start}\n{first}if (b)\n{second}c();\n  ```\n@since 1")
        };
        let before = text("  ", "    ");
        assert!(takes_lines(&before, &before, &settings), "{before}");
        for (first, second) in [("  ", "  "), ("  ", "     "), ("", "    "), ("", "  ")] {
            let after = text(first, second);
            assert!(!takes_lines(&before, &after, &settings), "{after}");
            assert!(!takes_lines(&after, &before, &settings), "{after}");
        }
    }
    // In an item the columns of its text count.
    let text = |space: &str| format!("a.\n\n@return - ```\n{space}b\n  ```");
    assert!(!takes_lines(&text("    "), &text("  "), &settings));
}

/// After a heading with such a tag, in an item, the JDK reads no tag in text that is four columns in.
#[test]
fn text_after_a_heading_in_an_item_that_comes_to_be_far_in_is_a_difference() {
    let settings = FormatterSettings::default();
    let text = |space: &str, heading: &str| {
        format!("a\n\n@return b\n{space}- # c {heading}\n\n{space}  d {{@link A}}")
    };
    for heading in ["{@link A}", "{@summary e}", "{@index e f}"] {
        let [before, after] = ["", "  "].map(|space| text(space, heading));
        assert!(!takes_lines(&before, &after, &settings), "{heading}");
        assert!(!takes_lines(&after, &before, &settings), "{heading}");
        assert!(takes_lines(&after, &after, &settings), "{heading}");
    }
    let [before, after] = ["", "  "].map(|space| text(space, "{@code A}"));
    assert!(takes_lines(&before, &after, &settings));
    // Also when other text after it was that far in before.
    let [before, after] = ["", "  "].map(|space| {
        let text = text(space, "{@link A}");
        format!("{text}\n\n{space}      e")
    });
    assert!(!takes_lines(&before, &after, &settings));
    // The same after a snippet, for which such text is code.
    let [before, after] = ["", "  "].map(|space| {
        format!("a\n\n@return b\n{space}- {{@snippet :\n c\n }}\n\n{space}  d\n\n{space}      e")
    });
    assert!(!takes_lines(&before, &after, &settings));
}

/// Right after a table, or a heading with a tag, the JDK reads the tags in code. After an empty line it does not.
#[test]
fn an_empty_line_before_code_in_which_the_jdk_reads_tags_is_a_difference() {
    let settings = FormatterSettings::default();
    for block in ["| a |\n|---|\n| b |", "# b {@link A}"] {
        let [before, after] =
            ["\n", "\n\n"].map(|end| format!("a\n\n{block}{end}    c {{@link A}}"));
        assert!(!takes_lines(&before, &after, &settings), "{block}");
        assert!(takes_lines(&before, &before, &settings), "{block}");
    }
    assert!(takes_lines(
        "a\n\n# b\n    c",
        "a\n\n# b\n\n    c",
        &settings
    ));
}

/// A fence that is four columns in is one of the lines of the code.
#[test]
fn code_whose_end_is_text_is_a_difference() {
    let settings = FormatterSettings::default();
    let text = |space: &str| format!("a\n\n@return b\n\n  ```\n  c\n{space}```");
    assert!(takes_lines(&text("    "), &text("    "), &settings));
    assert!(!takes_lines(&text("  "), &text("    "), &settings));
    let before = "a\n\n@return b\n\n```\nc\n  ```";
    let after = "a\n\n@return b\n\n  ```\n  c\n    ```";
    assert!(!takes_lines(before, after, &settings));
}

/// The page shows the white space in the two tags. That before other lines of a heading it does not.
#[test]
fn a_heading_with_other_white_space_in_a_tag_is_a_difference() {
    let settings = FormatterSettings::default();
    for tag in ["literal", "code"] {
        let text = |space: &str| format!("a <pre>{{@{tag} b\n{space}c}}</pre>\n===");
        assert!(!takes_lines(&text("     "), &text(""), &settings), "{tag}");
        assert!(!takes_lines(&text(""), &text(" "), &settings), "{tag}");
        assert!(takes_lines(&text("  "), &text("  "), &settings), "{tag}");
    }
    let text = |space: &str| format!("a <pre>{{@literal b}}\n{space}c</pre>\n===");
    assert!(takes_lines(&text("   "), &text(""), &settings));
}

/// The rest of the line after such a tag is no Markdown to the JDK, and the next line is.
#[test]
fn a_markdown_comment_with_another_line_end_by_html_in_a_tag_is_a_difference() {
    let settings = FormatterSettings::default();
    for (before, after) in [
        (
            "a {@summary b <div>c</div>}\nd *e*",
            "a {@summary b <div>c</div>} d *e*",
        ),
        (
            "a {@summary b <div>c</div>} d *e*",
            "a {@summary b <div>c</div>} d\n*e*",
        ),
        ("{@return a <hr>}\nb", "{@return a <hr>} b"),
        ("- a {@linkplain B <P>c}\n  d", "- a {@linkplain B <P>c} d"),
        ("{@inheritDoc}\nb *c*", "{@inheritDoc} b *c*"),
        ("{@inheritDoc} b *c* d", "{@inheritDoc} b *c*\nd"),
        (
            "a\n\n@param b {@inheritDoc}\n  c",
            "a\n\n@param b {@inheritDoc} c",
        ),
        (
            "a\n\n@return {@inheritDoc}\n  c",
            "a\n\n@return {@inheritDoc} c",
        ),
        ("a {@custom b}\nc", "a {@custom b} c"),
        ("a {@summary b\n\nc}\nd", "a {@summary b\n\nc} d"),
        ("a {@return b\n- c}\nd", "a {@return b\n- c} d"),
        ("a [b <div>c</div>][D]\ne", "a [b <div>c</div>][D] e"),
        (
            "a {@summary b {@inheritDoc}}\nc",
            "a {@summary b {@inheritDoc}} c",
        ),
        ("> {@inheritDoc}\nb", "> {@inheritDoc}\n> b"),
        // The line goes on through a later tag.
        (
            "a {@summary b <div>c</div>} {@linkplain D e\n  f} g\nh *i*",
            "a {@summary b <div>c</div>} {@linkplain D e\n  f} g h *i*",
        ),
        // The next line is code.
        (
            "a {@summary b <div>c</div>}\n     d e\nf",
            "a {@summary b <div>c</div>}\n     d e f",
        ),
    ] {
        assert!(!takes_lines(before, after, &settings), "{before}\n{after}");
        assert!(takes_lines(before, before, &settings), "{before}");
    }
    // What is before it, and what is on later lines, is filled.
    for (before, after) in [
        ("a\n{@inheritDoc}\nb\nc", "a {@inheritDoc}\nb c"),
        ("a {@custom b}\nc d", "a {@custom b}\nc\nd"),
        ("a {@summary b}\nc", "a {@summary b} c"),
        ("a [b][D]\ne", "a [b][D] e"),
        ("a [b <div>c</div>](d)\ne", "a [b <div>c</div>](d) e"),
    ] {
        assert!(takes_lines(before, after, &settings), "{before}\n{after}");
    }
}

/// `javadoc` shows the first sentence as the summary. It can end at any of these empty lines and marks.
#[test]
fn a_markdown_comment_with_another_line_where_its_summary_can_end_is_a_difference() {
    let settings = FormatterSettings::default();
    for (before, after) in [
        ("a\n\n\nb", "a\n\nb"),
        ("\na", "a"),
        ("a (b .c) d. e", "a (b\n.c) d. e"),
        ("a (b\n.c) d. e", "a (b .c) d. e"),
        ("a. b\n*c* d", "a. b *c* d"),
        ("a\n    *b* c", "a *b* c"),
        ("a.\n> a\n> b", "a.\n> a b"),
        ("a.\n```\n x\n```", "a.\n\n```\n x\n```"),
        ("[a. b](c) d\n*e*", "[a. b](c) d *e*"),
        ("a (`b()`). c *d* `e`", "a (`b()`). c\n*d* `e`"),
        ("\n    a\n\nb", "    a\n\nb"),
        (
            "{@inheritDoc}\n\na\n\nb\n# c",
            "{@inheritDoc}\n\na\n\nb\n\n# c",
        ),
        ("a\n*b* c", "a *b* c"),
        ("a *b* c", "a\n*b* c"),
        ("# a\nb", "# a\n\nb"),
        ("a\n```\nb\n```", "a\n\n```\nb\n```"),
    ] {
        assert!(!takes_lines(before, after, &settings), "{before}");
    }
}

/// Each character of a comment that is no white space is a part of what it says.
#[test]
fn a_markdown_comment_without_one_of_its_characters_is_a_difference() {
    let settings = FormatterSettings::default();
    let text = "a *b* `c` {@code d} <e>f</e>\n\n# g\n\n> h\n> 1. i\n\n```\nj\n```\n\n| k | l |\n|---|---|\n\n[m]: n 'o'\n@param p q\n  - r\n@return {@link S t}";
    let layout = format!("{text}\n");
    assert!(takes_lines(&layout, text, &settings));
    for (at, character) in text.char_indices() {
        if !character.is_whitespace() {
            let mut other = text.to_owned();
            other.remove(at);
            assert!(!takes_lines(text, &other, &settings), "{other}");
        }
    }
}

#[test]
fn a_comment_that_does_not_fit_may_be_cut_into_several() {
    let settings = FormatterSettings {
        line_width: 20,
        ..FormatterSettings::default()
    };
    let cases = [
        ("// aaaa bbbb cccc dddd", "// aaaa bbbb\n// cccc dddd", true),
        ("//aaaa bbbb cccc  dddd", "// aaaa bbbb cccc\n// dddd", true),
        (
            "// aaaa bbbb cccc dddd",
            "// aaaa\n// bbbb\n// cccc\n// dddd",
            true,
        ),
        // An escape in a part, which no cut is inside.
        (
            "// aaaa \\u0041 bbbb cccc",
            "// aaaa \\u0041\n// bbbb cccc",
            true,
        ),
        // It fits.
        ("// aaaa bbbb", "// aaaa\n// bbbb", false),
        // A word is gone, cut in two, new, or at another place.
        ("// aaaa bbbb cccc dddd", "// aaaa bbbb\n// cccc", false),
        (
            "// aaaa bbbb cccc dddd",
            "// aaaa bb\n// bb cccc dddd",
            false,
        ),
        (
            "// aaaa bbbb cccc dddd",
            "// aaaa bbbb\n// e cccc dddd",
            false,
        ),
        (
            "// aaaa bbbb cccc dddd",
            "// cccc dddd\n// aaaa bbbb",
            false,
        ),
        // A part is not right after the one before.
        (
            "// aaaa bbbb cccc dddd",
            "// aaaa bbbb\n\n// cccc dddd",
            false,
        ),
        // Another start of a part.
        ("// aaaa bbbb cccc dddd", "// aaaa bbbb\n//cccc dddd", false),
        (
            "// aaaa bbbb cccc dddd",
            "// aaaa bbbb\n/// cccc dddd",
            false,
        ),
        // A part starts with the tab that the line was cut at, and with no blank in its place or
        // beside it.
        ("// aaaa bbbb ccc\tdddd", "// aaaa bbbb ccc\n//\tdddd", true),
        (
            "// aaaa bbbb ccc\t\tdddd",
            "// aaaa bbbb ccc\n//\tdddd",
            true,
        ),
        ("// aaaa bbbb ccc\tdddd", "// aaaa bbbb ccc\n// dddd", false),
        ("// aaaa bbbb ccc dddd", "// aaaa bbbb ccc\n//\tdddd", false),
        (
            "// aaaa bbbb ccc\u{c}dddd",
            "// aaaa bbbb ccc\n//\tdddd",
            false,
        ),
        (
            "// aaaa bbbb ccc\tdddd",
            "// aaaa bbbb ccc\n//\t\t\tdddd",
            false,
        ),
        // Two comments of the file may not become one.
        (
            "// aaaa bbbb cccc\n// dddd",
            "// aaaa bbbb cccc dddd",
            false,
        ),
    ];
    for (before, after, is_right) in cases {
        let [before, after] = [before, after].map(|comment| format!("class A {{\n{comment}\n}}\n"));
        assert_eq!(
            check_at(VERSION, &before, &after, &settings),
            is_right,
            "{before}{after}"
        );
    }
}

#[test]
fn a_comment_that_was_cut_is_compared_with_the_one_it_was_cut_from() {
    let settings = FormatterSettings {
        line_width: 20,
        ..FormatterSettings::default()
    };
    // More spaces than one where it is cut, and white space that is no blank, which stays.
    for (comment, result, is_right) in [
        ("// aaaa bbbb ccc  dddd", "// aaaa bbbb ccc\n//  dddd", true),
        (
            "// aaaa bbbb ccc  dddd",
            "// aaaa bbbb ccc\n//   dddd",
            false,
        ),
        ("// aaaa bbbb ccc\t dddd", "// aaaa bbbb ccc\n// dddd", true),
        (
            "// aaaa bbbb ccc \u{a0}dddd",
            "// aaaa bbbb ccc\n// \u{a0}dddd",
            true,
        ),
        (
            "// aaaa bbbb ccc \u{a0}dddd",
            "// aaaa bbbb ccc\n// dddd",
            false,
        ),
        (
            "// aaaa bbbb ccc\u{a0} dddd",
            "// aaaa bbbb ccc\n// dddd",
            false,
        ),
    ] {
        let [before, after] = [comment, result].map(|text| format!("class A {{\n{text}\n}}\n"));
        assert_eq!(
            check_at(VERSION, &before, &after, &settings),
            is_right,
            "{before}{after}"
        );
    }
    // The first part of one can be all of another, which is cut too, further in.
    let before = "class A {\n    // aaaa bbbb ccc dd\n        // aaaa bbbb ccc\n}\n";
    let after =
        "class A {\n    // aaaa bbbb ccc\n    // dd\n        // aaaa bbbb\n        // ccc\n}\n";
    assert!(check_at(VERSION, before, after, &settings));
    // The part of a cut comment can be all of a short one, which an import that moves takes along.
    let before = "import b.B; // TODO\n// TODO aaaaaaaaaaaaaaaaaaaaaaaa x\nimport a.A;\nclass Q { A a; B b; }\n";
    let after = "// TODO\n// aaaaaaaaaaaaaaaaaaaaaaaa x\nimport a.A;\nimport b.B; // TODO\n\nclass Q {\n  A a;\n  B b;\n}\n";
    assert!(check_at(VERSION, before, after, &settings));
    // One cut at a tab, which an import that moves takes the place of.
    let before = "import b.B; // z\n// aaaa bbbb ccc\tdddddd\nimport a.A;\nclass Q { A a; B b; }\n";
    let after = "// aaaa bbbb ccc\n//\tdddddd\nimport a.A;\nimport b.B; // z\n\nclass Q {\n  A a;\n  B b;\n}\n";
    assert!(check_at(VERSION, before, after, &settings));
    // Comments that differ only in the spaces at the cut are each compared with their own.
    let two = "class A {\n// aaaa bbbb ccc =  dd\n// aaaa bbbb ccc =      dd\n}\n";
    let cut = "class A {\n// aaaa bbbb ccc =\n// dd\n// aaaa bbbb ccc =\n// dd\n}\n";
    assert!(check_at(VERSION, two, cut, &settings));
    // One after code, and one that a part of would be code after.
    let before = "class A {} // aaaa bbbb cccc dddd\n";
    let after = "class A {} // aaaa bbbb\n// cccc dddd\n";
    assert!(!check_at(VERSION, before, after, &settings));
}
