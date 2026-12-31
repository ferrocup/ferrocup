//! That a range of a file is formatted as a part of the whole file, and that the rest stays.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a helper of tests, whose files can always be read"
)]

use std::sync::Arc;

use ferrocup_config::FormatterSettings;
use ferrocup_java_format::{FormatError, format, format_ranges};
use ferrocup_java_format_check::kept;
use ferrocup_java_lexer::{Unit, units};
use ferrocup_java_parser::parse;
use ferrocup_java_syntax::SyntaxTree;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextEdit, TextRange, apply_edits};
use proptest::prelude::{ProptestConfig, any, prop, prop_assert_eq, proptest};

/// Something of most areas of the language, on few lines and on many.
const SOURCE: &str = r#"package  a.b ;
import c.D;
import static  b.C.d; import b.C;;
/** g */ public final @E class H<I extends J> extends K<L[]> implements M, N {
    int o = 1, p[] = {2, 3}; int[][] q = {{1, 2}, // c
    {3, 4}}; ;


    // r
    void r(int... s) throws T { /* t */
        for (int u = 0; u < v; u++) { break ; }
        if (y)
            z(); else assert z : a;
        if (y) { z( ) ; } // e

        // f
        else if ( z ) { y() ; ; }
        else {
            for (;;) x( ) ; }
        a.b(1, 2).c((d) -> { e(); }).f(g -> h, "i" + j); // k
        try (var e = f) { throw g; } catch (Q | R h) { }
        finally { new A( ) { int  b ; } ; }

        switch (i) { case 1: case 2 :  j(); /* l */
          k( ) ; default: { l( ) ; } }
        k = switch (l) { case 1 -> 1l; default -> { yield 2; } };
        switch ( l ) { case 1 -> m( ) ; case 2 -> { n( ) ;
          o( ) ; } }
        return """
              a
               b""" ; }
    enum F { G(1) { int  a ; }, H; int a; }
    enum I { J ,
       K } @interface L { int m( ) default 1 ; }
    static { a( ) ; }
}
"#;

/// Something of most areas of the language around `///` comments, moved text blocks and long strings.
const MARKDOWN_SOURCE: &str = r#"package  a.b ;
/// not  a comment of anything
import c.D ;
import c.E;  import c.F ;
import c.G ;; /// beside
/// g  [D] is
/// long
/// @throws E x
/// @param <I>  i

/// and `more  code`:
///
/// - an  item
/// - {@link  F}
public final @E class H<I> {
    int o = 1 ; /// beside  a field
    /// x  y
    String p = "aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll mmmm nnnn oooo pppp" + "qq"; int q;


    /// first

    /// second  z
    /// @return b
    ///   c
    /// @param s a
    String r(int s) { /// loose
        /// before  code
        a( """
              a
               b""" /* e
          f */ , c ) ;
        /// after  it
        return """
            g""" ; /// last
        /// of  all
    }
    /// {@code  F} k
    enum J { /// k  l
        K , /// @deprecated  m
        L } ; /// end  [G]
    /// end
}
/// after  all
"#;

fn tree(text: &str) -> Option<SyntaxTree> {
    let text = SourceText::from_string(text.to_owned()).unwrap();
    // `///` lines are a documentation comment in a new version only, and a semicolon can be beside the imports
    // in an old one.
    let version = if text.as_str().contains("///") {
        JavaVersion::NEWEST
    } else {
        JavaVersion::JAVA_20
    };
    let parsed = parse(&Arc::new(text), version).unwrap();
    parsed.errors.is_empty().then_some(parsed.tree)
}

fn range(start: usize, end: usize) -> TextRange {
    let [start, end] = [start, end].map(|at| Offset::from_usize(at).unwrap());
    TextRange::new(start, end).unwrap()
}

/// Where a range is after some edits. An end inside one is at that end of what the edit writes.
fn moved(old: TextRange, edits: &[TextEdit]) -> TextRange {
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

/// A file with some ranges of it formatted, once it is known to be the same program, to stay as it is
/// when they are formatted again, and to be what the whole file is after that is formatted.
fn formatted(text: &str, settings: &FormatterSettings, ranges: &[TextRange]) -> String {
    let before = tree(text).unwrap();
    let all = format(&before, settings).unwrap();
    let edits = format_ranges(&before, settings, ranges).unwrap();
    for edit in &edits {
        // A part of a line terminator can be a Unicode escape.
        let is_space = |unit: Unit| [' ', '\r', '\n'].iter().any(|&space| unit.is(space));
        let mut old = units(before.text(), edit.range()).unwrap();
        let is_layout = old.all(is_space) && edit.replacement().trim().is_empty();
        assert!(is_layout || all.contains(edit), "{edit:?}");
    }
    let result = apply_edits(text, &edits).unwrap();
    let after = tree(&result).expect("the result has no syntax error");
    assert_eq!(kept(&before, &after, settings), Ok(()), "{result}");
    let again: Vec<_> = ranges
        .iter()
        .filter(|range| !range.is_empty())
        .map(|&range| moved(range, &edits))
        .collect();
    let edits = format_ranges(&after, settings, &again);
    assert_eq!(edits, Ok(Vec::new()), "{result}");
    let edits = format(&after, settings).unwrap();
    let whole = apply_edits(&result, &edits).unwrap();
    assert_eq!(whole, apply_edits(text, &all).unwrap(), "{result}");
    result
}

/// Formats what is between each `«` and the `»` after it.
fn marked(text: &str, settings: &FormatterSettings) -> String {
    let mut source = String::new();
    let mut ranges = Vec::new();
    let mut start = 0;
    for part in text.split_inclusive(['«', '»']) {
        source.push_str(part.trim_end_matches(['«', '»']));
        if part.ends_with('«') {
            start = source.len();
        } else if part.ends_with('»') {
            ranges.push(range(start, source.len()));
        }
    }
    formatted(&source, settings, &ranges)
}

/// Files with marked ranges, and what they become.
const CASES: &[(&str, &str)] = &[
    // A statement, and not the ones beside it, but the empty lines around it.
    (
        "class A {\n    {\n        a( ) ;\n\n\n        b( )«;»\n\n\n        c( ) ;\n    }\n}\n",
        "class A {\n    {\n        a( ) ;\n\n    b();\n\n        c( ) ;\n    }\n}\n",
    ),
    // All that is on the line of a unit in the file.
    (
        "class A {\n {\n  a( ) ; «b»( ) ;\n  c( ) ; } }",
        "class A {\n {\n    a();\n    b();\n  c( ) ; } }",
    ),
    (
        "class A { int  a ; {\n  «b»( ) ;\n } }",
        "class A { int  a ; {\n    b();\n } }",
    ),
    // Whitespace alone, and nothing.
    ("class A {« »int  a ; }", "class A { int  a ; }"),
    ("class A { int «» a ; }", "class A { int  a ; }"),
    // The comments that lead it, and the one that trails it. Whitespace that ends one is no part of it.
    (
        "class A {\n int  a ; // a\n // b\n int  «b» ; // c\n // d\n}",
        "class A {\n int  a ; // a\n  // b\n  int b; // c\n // d\n}",
    ),
    (
        "class A {\n int  a ; // a\n // «b\n» int  b ;\n}",
        "class A {\n int  a ; // a\n  // b\n  int b;\n}",
    ),
    (
        "class A {\n     // why  \n     int  «a» ;\n}",
        "class A {\n  // why\n  int a;\n}",
    ),
    // The parts of a statement with blocks.
    (
        "class A {\n {\n  if  ( «a» )  {\n   a( ) ;\n  }  else  {\n   b( ) ;\n  }\n }\n}",
        "class A {\n {\n    if (a) {\n   a( ) ;\n  }  else  {\n   b( ) ;\n  }\n }\n}",
    ),
    (
        "class A {\n {\n  if  ( a )  {\n   a( ) ;\n  }  «else»  {\n   b( ) ;\n  }\n }\n}",
        "class A {\n {\n  if  ( a )  {\n   a( ) ;\n    } else {\n   b( ) ;\n  }\n }\n}",
    ),
    (
        "class A {\n {\n  if  ( a )  {\n   a( ) ;\n  }  else  {\n   b( ) ;\n  «}»\n }\n}",
        "class A {\n {\n  if  ( a )  {\n   a( ) ;\n  }  else  {\n   b( ) ;\n    }\n }\n}",
    ),
    // One without a block is a part of its statement.
    (
        "class A {\n {\n  while  ( a )\n   a«(» ) ;\n  b( ) ;\n }\n}",
        "class A {\n {\n    while (a) {\n      a();\n    }\n  b( ) ;\n }\n}",
    ),
    // What is inside an expression is too.
    (
        "class A {\n {\n  a( ( ) -> {\n   «b»( ) ;\n   c( ) ;\n  } ) ;\n  d( ) ;\n }\n}",
        "class A {\n {\n    a(() -> {\n      b();\n      c();\n    });\n  d( ) ;\n }\n}",
    ),
    (
        "class A {\n {\n  new A( ) {\n   int  «a» ;\n   int  b ;\n  } ;\n  d( ) ;\n }\n}",
        "class A {\n {\n    new A() {\n      int a;\n      int b;\n    };\n  d( ) ;\n }\n}",
    ),
    (
        "class A {\n int  a = switch  ( b )  {\n  case  1 -> «c» ;\n  default -> d ;\n } ;\n int  e ;\n}",
        "class A {\n  int a =\n      switch (b) {\n        case 1 -> c;\n        default -> d;\n      };\n int  e ;\n}",
    ),
    // The parts of a switch.
    (
        "class A {\n {\n  switch  ( a )  {\n   case  «1» :\n    a( ) ;\n    b( ) ;\n  }\n }\n}",
        "class A {\n {\n  switch  ( a )  {\n      case 1:\n    a( ) ;\n    b( ) ;\n  }\n }\n}",
    ),
    (
        "class A {\n {\n  switch  ( a )  {\n   case  1 :\n    a( ) ;\n    b( )« »;\n    «c»( ) ;\n  }\n }\n}",
        "class A {\n {\n  switch  ( a )  {\n   case  1 :\n    a( ) ;\n    b( ) ;\n        c();\n  }\n }\n}",
    ),
    (
        "class A {\n {\n  switch  ( a )  {\n   case  1 -> a«(» ) ;\n   case  2 -> {\n    b( ) ;\n   }\n  }\n }\n}",
        "class A {\n {\n  switch  ( a )  {\n      case 1 -> a();\n   case  2 -> {\n    b( ) ;\n   }\n  }\n }\n}",
    ),
    // The constants of an enum are apart when each has a line, in the file and in what it becomes.
    (
        "enum  A  {\n B ,\n «C» ,\n D ;\n int  a ;\n}",
        "enum  A  {\n B ,\n  C,\n D ;\n int  a ;\n}",
    ),
    (
        "enum  A  {\n B ,  «C» ,  D ;\n int  a ; }",
        "enum  A  {\n  B,\n  C,\n  D;\n int  a ; }",
    ),
    // A region is copied, and is no part of what is beside it.
    (
        "class A {\n int  a ;\n // @formatter:off\n int  «b» ;\n // @formatter:on\n int  c ;\n}",
        "class A {\n int  a ;\n  // @formatter:off\n int  b ;\n // @formatter:on\n int  c ;\n}",
    ),
    // Several ranges.
    (
        "class A {\n int  «a ;\n int » b ;\n int  c ;\n int  «d» ;\n}",
        "class A {\n  int a;\n  int b;\n int  c ;\n  int d;\n}",
    ),
    // The imports are one unit when one goes or moves, and the package is no part of it.
    (
        "package  a ;\nimport  c.C ;\nimport  b.«B» ;\nclass  A  { B  b ; C  c ; }",
        "package  a ;\n\nimport b.B;\nimport c.C;\n\nclass  A  { B  b ; C  c ; }",
    ),
    (
        "package  a ;\nimport  b.B ;\nimport  «c.C» ;\nclass  A  { B  b ; }",
        "package  a ;\n\nimport b.B;\n\nclass  A  { B  b ; }",
    ),
    (
        "package  «a» ;\nimport  b.B ;\nclass  A  { }",
        "package a;\nimport  b.B ;\nclass  A  { }",
    ),
    (
        "import  b.B ;\nimport  c.«C» ;\nclass  A  { B  b ; C  c ; }",
        "import  b.B ;\nimport c.C;\n\nclass  A  { B  b ; C  c ; }",
    ),
    (
        "import  c.C ;\nimport  b.B ;\nclass  A  { «B»  b ; C  c ; }",
        "import  c.C ;\nimport  b.B ;\n\nclass A {\n  B b;\n  C c;\n}\n",
    ),
    // Also when a comment is the first of what is written for the imports.
    (
        "package  a ;\n\nimport  c.C ;\n// b\nimport  b.B ;\n\nclass  «A»  {\n  B  b ; C  c ; }",
        "package  a ;\n\nimport  c.C ;\n// b\nimport  b.B ;\n\nclass A {\n  B  b ; C  c ; }",
    ),
    (
        "package  a ;\n\nimport  «c.C» ;\n// b\nimport  b.B ;\n\nclass  A  {\n  B  b ; C  c ; }",
        "package  a ;\n\n// b\nimport b.B;\nimport c.C;\n\nclass  A  {\n  B  b ; C  c ; }",
    ),
    // The comments of an import that is removed lead what follows.
    (
        "import  a.A ;\nimport  «/* b */»  b.B ;\nclass  A  { }",
        "/* b */\nclass A {}\n",
    ),
    // Semicolons beside the imports go with them.
    (
        "«// h»\n\n;\nimport a.B;\nclass  A  {}\n",
        "// h\n\nclass A {}\n",
    ),
    (
        "// h\n\n;\nimport «a.B»;\nclass  A  {}\n",
        "// h\n\nclass A {}\n",
    ),
    (
        "// @formatter:off\npackage p;\n// @formatter:on\n;\nimport  a.«D»;\nimport a.B;\nclass  A { B b; D d; }\n",
        "// @formatter:off\npackage p;\n// @formatter:on\n\nimport a.D;\nimport a.B;\n\nclass  A { B b; D d; }\n",
    ),
    (
        "package  p;\n;\nimport  a.«B»;\nclass  A { B b; }\n",
        "package  p;\n\nimport a.B;\n\nclass  A { B b; }\n",
    ),
    // The comments of an import that goes stay below the package, which is not touched.
    (
        "package  p;\nimport «q».C; /* a */ /* b */\n",
        "package  p;\n/* a */\n/* b */\n",
    ),
    (
        "package  «p»;\n;\nimport  a.B;\nclass  A { B b; }\n",
        "package p;\n;\nimport  a.B;\nclass  A { B b; }\n",
    ),
    // Those beside another import stay.
    (
        "«imp»ort q.A;;\nimport q.B;;\nclass Z { A a; B b; }\n",
        "import q.A;\nimport q.B;;\nclass Z { A a; B b; }\n",
    ),
    (
        "import q.A;«;»\nimport q.B;;\nclass Z { A a; B b; }\n",
        "import q.A;\nimport q.B;;\nclass Z { A a; B b; }\n",
    ),
    (
        "import q.A;;\n«imp»ort q.B;;\nclass Z { A a; B b; }\n",
        "import q.A;;\nimport q.B;\n\nclass Z { A a; B b; }\n",
    ),
    // Semicolons that go do so together.
    (
        "class  A  { }\n;/* a */\n/* b */«;»\nclass  B  { }",
        "class A {}\n\n/* a */\n/* b */\nclass B {}\n",
    ),
    (
        "class A {\n {\n  a( ) ;\n  ; /* b */\n  «;»\n  ;\n  int  c ;\n }\n}",
        "class A {\n {\n    a();\n    /* b */\n    int c;\n }\n}",
    ),
    // A comment that gets a line of its own leads what follows.
    (
        "class A {\n void  «a»( ) { /* b */\n  c( ) ;\n  d( ) ;\n }\n}",
        "class A {\n  void a() {\n    /* b */\n    c();\n  d( ) ;\n }\n}",
    ),
    (
        "class  A  {\n  int  «a» ; /** b\n              c */ int  d ;\n int  e ;\n}",
        "class  A  {\n  int a;\n\n  /** b c */\n  int d;\n\n int  e ;\n}",
    ),
    // A comment of `///` lines is a part of the unit that it leads, whole.
    (
        "class A {\n int  a ;\n /// b\n /// «c»\n int  d ;\n /// e\n /// f\n int  g ;\n}",
        "class A {\n int  a ;\n\n  /// b c\n  int d;\n\n /// e\n /// f\n int  g ;\n}",
    ),
    (
        "class A {\n int  a ;\n /// b\n /// c\n int  d ;\n /// e\n /// f\n int  «g» ;\n}",
        "class A {\n int  a ;\n /// b\n /// c\n int  d ;\n\n  /// e f\n  int g;\n}",
    ),
    (
        "class A {\n int  «a» ; /// b\n /// c\n int  d ;\n int  e ;\n}",
        "class A {\n  int a;\n\n  /// b c\n  int d;\n\n int  e ;\n}",
    ),
    (
        "class A {\n /// @return a\n /// @param b c\n int  a(int b) {\n  «b»( ) ;\n }\n}",
        "class A {\n /// @return a\n /// @param b c\n int  a(int b) {\n    b();\n }\n}",
    ),
    // One beside text blocks that move, and strings that are cut.
    (
        "class A {\n /// a\n /// b\n String  c = \"\"\"\n   d\n   «e»\"\"\" ; /// f\n /// g\n int  h ;\n int  i ;\n}",
        "class A {\n  /// a b\n  String c =\n      \"\"\"\n      d\n      e\\\n      \"\"\";\n\n  /// f g\n  int h;\n\n int  i ;\n}",
    ),
    // An import that only a comment outside the range uses stays.
    (
        "import  a.A ;\nimport  «b.B» ;\n/// a\n/// [A]\nclass  A  { }",
        "import a.A;\n\n/// a\n/// [A]\nclass  A  { }",
    ),
    (
        "import  a.A ;\nimport  b.B ;\n/// a\n/// «[A]»\nclass  C  { }",
        "import  a.A ;\nimport  b.B ;\n\n/// a [A]\nclass C {}\n",
    ),
    // One in a region stays as it is.
    (
        "class A {\n // @formatter:off\n /// a\n /// «b»\n int  c ;\n // @formatter:on\n /// d\n /// e\n int  f ;\n}",
        "class A {\n  // @formatter:off\n /// a\n /// b\n int  c ;\n // @formatter:on\n\n /// d\n /// e\n int  f ;\n}",
    ),
    (
        "class A {\n /// «a»\n /// b\n // @formatter:off\n /// c\n /// d\n int  e ;\n}",
        "class A {\n  /// a\n  /// b\n  // @formatter:off\n /// c\n /// d\n int  e ;\n}",
    ),
    // The comments that start a file lead what follows them.
    ("//  a\n// «b»\nclass  A  { }", "//  a\n// b\nclass A {}\n"),
    ("//  «a»\n// b\nclass  A  { }", "//  a\n// b\nclass A {}\n"),
    // So does one that starts the output, after an import that is removed.
    (
        "import a.A;\n///  «a»\n/// @return b\nclass  A  { }",
        "/// a\n///\n/// @return b\nclass A {}\n",
    ),
    // The directives of a module.
    (
        "module  a  {\n requires  b ;\n exports  «c» ;\n}",
        "module  a  {\n requires  b ;\n\n  exports c;\n}",
    ),
];

#[test]
fn a_range_is_formatted_as_far_as_the_units_that_it_touches() {
    let mut wrong = Vec::new();
    for (text, right) in CASES {
        let result = marked(text, &FormatterSettings::default());
        if result != *right {
            wrong.push(format!("{text:?}\n  {result:?}\n  {right:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A `///` comment that is wrapped is one rewrite, and its lines are pieces of their own when it is
/// formatted again. What a range touches must not change with that.
#[test]
fn a_comment_that_starts_the_output_is_in_one_unit_with_what_follows_it() {
    let settings = FormatterSettings {
        line_width: 60,
        ..FormatterSettings::default()
    };
    let words = "extends ".repeat(22);
    let text =
        format!("import «a.A;\n/// a\n/// @return {words}[a]: b\n/// *[a]: b»\nclass A {{ }}");
    let result = marked(&text, &settings);
    assert!(result.ends_with("\nclass A {}\n"), "{result}");
}

#[test]
fn a_line_terminator_that_is_an_escape_in_part_is_layout() {
    let text = "class A {\n    int  «a» ;§000d\n    int  b ;\n}".replace('§', "\\u");
    let result = marked(&text, &FormatterSettings::default());
    assert_eq!(result, "class A {\n  int a;\n    int  b ;\n}");
}

#[test]
fn braces_are_added_when_the_statement_is_touched() {
    let settings = FormatterSettings {
        add_braces: true,
        ..FormatterSettings::default()
    };
    let right = "class A {\n {\n    if (a) {\n      b();\n    }\n  c( ) ;\n }\n}";
    for text in [
        "class A {\n {\n  «if»  ( a )\n   b( ) ;\n  c( ) ;\n }\n}",
        "class A {\n {\n  if  ( a )\n   «b»( ) ;\n  c( ) ;\n }\n}",
    ] {
        assert_eq!(marked(text, &settings), right, "{text}");
    }
}

#[test]
fn a_file_with_a_syntax_error_is_refused_wherever_the_error_is() {
    let text = SourceText::from_string("class A { int  a ; } class".to_owned()).unwrap();
    let parsed = parse(&Arc::new(text), JavaVersion::NEWEST).unwrap();
    let edits = format_ranges(&parsed.tree, &FormatterSettings::default(), &[range(0, 5)]);
    assert_eq!(edits, Err(FormatError::SyntaxError));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 300,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn any_range_is_formatted_as_a_part_of_the_file(
        is_markdown in any::<bool>(),
        ends in prop::collection::vec((0..=SOURCE.len().max(MARKDOWN_SOURCE.len()), 0..80_usize), 0..3),
        line_width in prop::sample::select(&[1, 40, 100][..]),
        switches in any::<[bool; 4]>(),
    ) {
        let source = if is_markdown { MARKDOWN_SOURCE } else { SOURCE };
        let [add_braces, sort_imports, reorder_modifiers, rest] = switches;
        let settings = FormatterSettings {
            line_width,
            add_braces,
            sort_imports,
            reorder_modifiers,
            remove_unused_imports: rest,
            remove_redundant_semicolons: rest,
            ..FormatterSettings::default()
        };
        let ranges: Vec<_> = ends
            .iter()
            .map(|&(start, length)| range(start.min(source.len()), (start + length).min(source.len())))
            .collect();
        formatted(source, &settings, &ranges);
        let whole = formatted(source, &settings, &[range(0, source.len())]);
        let edits = format(&tree(source).unwrap(), &settings).unwrap();
        prop_assert_eq!(whole, apply_edits(source, &edits).unwrap());
    }
}
