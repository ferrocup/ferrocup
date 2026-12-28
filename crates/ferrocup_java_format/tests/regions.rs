//! That a region in which formatting is turned off is copied, wherever it is.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose files can always be read"
)]
#![expect(
    clippy::indexing_slicing,
    reason = "each index is at most the number of tokens, or a remainder of the length"
)]

use std::sync::Arc;

use ferrocup_config::{FormatterSettings, LineEnding};
use ferrocup_java_format::{format, print_tree};
use ferrocup_java_format_check::kept;
use ferrocup_java_parser::parse;
use ferrocup_java_syntax::{SyntaxToken, SyntaxTree};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, apply_edits};

/// Something of most areas of the language.
const SOURCE: &str = r#"package a.b;
import c.D;
import b.C;
/** g */ public final @E class H<I extends J> extends K<L[]> implements M, N {
  int o = 1, p[] = {2, 3}; int[][] q = {{1, 2}, // c
    {3, 4}}; ;
  void r(int... s) throws T {
    for (int u = 0; u < v; u++) { break; }
    if (y) z(); else assert z : a;
    a.b(1, 2).c((d) -> { e(); }).f(g -> h, "i" + j); // k
    try (var e = f) { throw g; } catch (Q | R h) { }

    switch (i) { case 1: j(); default: }
    k = switch (l) { case 1 -> 1l; default -> { yield 2; } };
  }
  enum F { G(1) { }, H; int a; }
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

/// How a comment that is a marker stands between two tokens.
const AROUND: [(&str, &str); 5] = [
    ("/* ", " */"),
    ("\n/* ", " */"),
    ("// ", "\n"),
    ("\n\n//", "\n"),
    ("\n/*", "*/\n\n"),
];

/// The tree of a file, or `None` when it has an error. `§` stands for a backslash and a `u`, so that no
/// Unicode escape is written here.
fn tree(text: &str) -> Option<SyntaxTree> {
    let text = SourceText::from_string(text.replace('§', "\\u")).unwrap();
    let parsed = parse(&Arc::new(text), JavaVersion::NEWEST).unwrap();
    parsed.errors.is_empty().then_some(parsed.tree)
}

/// A file as the edits lay it out, once it is known to be the same program, with the same regions, and to
/// stay as it is.
fn formatted(text: &str, settings: &FormatterSettings) -> String {
    let before = tree(text).unwrap();
    let edits = format(&before, settings).unwrap();
    let result = apply_edits(before.text().as_str(), &edits).unwrap();
    assert_eq!(result, print_tree(&before, settings).unwrap().text());
    let after = tree(&result).unwrap();
    // This compares the regions too.
    assert_eq!(kept(&before, &after, settings), Ok(()), "{text:?}");
    assert_eq!(
        print_tree(&after, settings).unwrap().text(),
        result,
        "{text:?}"
    );
    result.replace("\\u", "§")
}

/// It can start in one part of the program and end in another. What is around it is laid out so that a
/// second run changes nothing, and the rewrites do not reach into it.
#[test]
fn a_region_can_be_between_any_two_tokens() {
    regions_between(SOURCE, 1000);
}

#[test]
fn a_region_can_be_between_any_two_tokens_around_markdown_comments() {
    regions_between(MARKDOWN_SOURCE, 500);
}

/// Formats a file with regions between its tokens. It has more than `least` places for one.
fn regions_between(source: &str, least: u32) {
    let source = tree(source).unwrap();
    let tokens: Vec<_> = source.tokens().map(SyntaxToken::text).collect();
    let mut how = 0;
    let mut count = 0;
    for start in 0..tokens.len() {
        for length in [0, 1, 3, 11, 60, tokens.len()] {
            let end = tokens.len().min(start + length);
            how += 1;
            let [off, on] = [how % AROUND.len(), how / AROUND.len() % AROUND.len()];
            let marker = |around: usize, text| [AROUND[around].0, text, AROUND[around].1].concat();
            let mut text = tokens[..start].concat();
            text += &marker(off, "@formatter:off");
            text += &tokens[start..end].concat();
            if length < tokens.len() {
                text += &marker(on, "@formatter:on");
            }
            text += &tokens[end..].concat();
            // A marker after a line comment is a part of that.
            if tree(&text).is_none() {
                continue;
            }
            let settings = FormatterSettings {
                line_width: [100, 100, 30][how % 3],
                ..FormatterSettings::default()
            };
            formatted(&text, &settings);
            count += 1;
        }
    }
    assert!(count > least, "{count}");
}

#[test]
fn only_the_line_endings_of_a_region_change() {
    for (text, line_ending, result) in [
        (
            "class A{//@formatter:off\r\n int  a ;\t\n\r//@formatter:on\nint  b;}",
            LineEnding::Lf,
            "class A { //@formatter:off\n int  a ;\t\n\n//@formatter:on\n  int b;\n}\n",
        ),
        (
            "class A{//@formatter:off\n int  a ;\r//@formatter:on\nint  b;}",
            LineEnding::CrLf,
            "class A { //@formatter:off\r\n int  a ;\r\n//@formatter:on\r\n  int b;\r\n}\r\n",
        ),
        // The two would be one line terminator without the space.
        (
            "class A{/*@formatter:off*/ int  a\n§000a;/*@formatter:on*/}",
            LineEnding::Cr,
            "class A {\r  /*@formatter:off*/ int  a\r §000a;/*@formatter:on*/\r}\r",
        ),
        // The end of the file is a part of the region.
        (
            "class  A {} // @formatter:off",
            LineEnding::Lf,
            "class A {} // @formatter:off",
        ),
        (
            "//@formatter:off\r\r\t",
            LineEnding::Lf,
            "//@formatter:off\n\n\t",
        ),
        (
            "/*@formatter:off*/ class  A {}  \u{1A}",
            LineEnding::Lf,
            "/*@formatter:off*/ class  A {}  \u{1A}",
        ),
        (
            "/*@formatter:off*/ class  A {} \n §000a \n",
            LineEnding::CrLf,
            "/*@formatter:off*/ class  A {} \r\n §000a \r\n",
        ),
    ] {
        let settings = FormatterSettings {
            line_ending,
            ..FormatterSettings::default()
        };
        assert_eq!(formatted(text, &settings), result, "{text:?}");
    }
}

#[test]
fn an_escape_beside_a_region_stays_there() {
    for (text, result) in [
        (
            "class A{ §0020/*@formatter:off*/int  a;/*@formatter:on*/§0020 int  b; }",
            "class A {§0020\n  /*@formatter:off*/int  a;/*@formatter:on*/§0020\n  int b;\n}\n",
        ),
        (
            "class A{ int a= /*@formatter:off*/1  +/*@formatter:on*/§000a§0009 2; }",
            "class A {\n  int a = /*@formatter:off*/1  +/*@formatter:on*/§000a§0009 2;\n}\n",
        ),
    ] {
        assert_eq!(
            formatted(text, &FormatterSettings::default()),
            result,
            "{text:?}"
        );
    }
}

#[test]
fn a_project_can_set_its_own_markers() {
    let settings = FormatterSettings {
        off_marker: "as is".to_owned(),
        on_marker: "as is no more".to_owned(),
        ..FormatterSettings::default()
    };
    let text = "class A {\n  //as is\n  int  a;\n  /* as is no more */\n  // @formatter:off\n  int  b;\n}\n";
    assert_eq!(formatted(text, &settings), text.replace("int  b", "int b"));
}

/// The comment that ends a region counts as any other after the code before it, as do those beside it.
#[test]
fn what_follows_a_region_is_laid_out_as_after_its_last_comment() {
    for (text, result) in [
        (
            "class A { /*@formatter:off*/void x(/*@formatter:on*//* a */\nint b){} }",
            "class A {\n  /*@formatter:off*/void x(/*@formatter:on*/ /* a */ int b) {}\n}\n",
        ),
        (
            "class A { int a=/*@formatter:off*/b( c(/*@formatter:on*/d)); }",
            "class A {\n  int a = /*@formatter:off*/b( c(/*@formatter:on*/ d));\n}\n",
        ),
        (
            "class A { int[] a\n/*@formatter:off*//* b */\n/*@formatter:on*//* c\n */={}; }",
            "class A {\n  int[] a\n      /*@formatter:off*//* b */\n/*@formatter:on*/\n      /* c\n       */ = {};\n}\n",
        ),
        (
            "class A { int a=b(c->\n/* d *//*@formatter:off*/\n{e/*@formatter:on*/();}); }",
            "class A {\n  int a =\n      b(c ->\n      /* d */\n      /*@formatter:off*/\n{e/*@formatter:on*/();\n      });\n}\n",
        ),
        (
            "class A { int[] a=/*@formatter:off*/{/** b *//*@formatter:on*/// c\n3,4}; }",
            "class A {\n  int[] a = /*@formatter:off*/{/** b *//*@formatter:on*/ // c\n    3, 4\n  };\n}\n",
        ),
        (
            "class A { int[] a=/*@formatter:off*/{/* b *//*@formatter:on*/\n/* c\nd */4}; }",
            "class A {\n  int[] a = /*@formatter:off*/{/* b *//*@formatter:on*/ /* c\nd */ 4};\n}\n",
        ),
        // The escape is after the containers that end in the region.
        (
            "class A { void a(){synchronized(b\n/*@formatter:off*/){//@formatter:on\n§0009}} }",
            "class A {\n  void a() {\n    synchronized (b /*@formatter:off*/){//@formatter:on\n    §0009}\n  }\n}\n",
        ),
    ] {
        assert_eq!(
            formatted(text, &FormatterSettings::default()),
            result,
            "{text:?}"
        );
    }
}

/// What comes after a region on its last line, or in a group that it started in, is laid out as if the
/// region were as wide as its first line.
#[test]
fn a_region_breaks_no_lines_around_it() {
    for (text, result) in [
        (
            "class A { int a=b(c, /* @formatter:off */d,\n e/* @formatter:on */,f); }",
            "class A {\n  int a = b(c, /* @formatter:off */d,\n e/* @formatter:on */, f);\n}\n",
        ),
        (
            "class A { int a=b(c, // @formatter:off\nd,e// @formatter:on\n,f); }",
            "class A {\n  int a =\n      b(\n          c, // @formatter:off\nd,e// @formatter:on\n          , f);\n}\n",
        ),
    ] {
        assert_eq!(
            formatted(text, &FormatterSettings::default()),
            result,
            "{text:?}"
        );
    }
}

/// A region with no code in it, after the arrow of a lambda, counts for the line of the arrow as any
/// comment there does.
#[test]
fn a_region_without_code_after_an_arrow_is_laid_out_as_a_comment() {
    let settings = FormatterSettings {
        line_width: 50,
        ..FormatterSettings::default()
    };
    for comment in [
        "/* @formatter:off */ /* @formatter:on */",
        "/* @formatter:off */ /* a */ /* @formatter:on */",
        "/* a */ /* @formatter:off */ /* @formatter:on */",
        "/* aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa */",
    ] {
        let text = format!("class A {{ int a = b(c -> {comment} d()); }}");
        let result = format!(
            "class A {{\n  int a =\n      b(\n          c -> {comment}\n              d());\n}}\n"
        );
        assert_eq!(formatted(&text, &settings), result);
    }
}

/// A text block at the left margin starts a line there. After a region that keeps the line break after
/// it, that break is one of the file, also when the file does not have it yet.
#[test]
fn a_text_block_at_the_margin_after_a_region_is_on_a_line_of_its_own() {
    let block = "\"\"\"\n\"\"\"";
    for (line_width, text, result) in [
        (
            60,
            "class A { void b() { String local = /* @formatter:off */(/* @formatter:on */ BLOCK); } }",
            "class A {\n  void b() {\n    String local = /* @formatter:off */(/* @formatter:on */\nBLOCK);\n  }\n}\n",
        ),
        (
            50,
            "class A { int a = b(c -> /* @formatter:off */\n/* @formatter:on */ BLOCK); }",
            "class A {\n  int a =\n      b(\n          c -> /* @formatter:off */\n/* @formatter:on */\nBLOCK);\n}\n",
        ),
    ] {
        let settings = FormatterSettings {
            line_width,
            ..FormatterSettings::default()
        };
        let [text, result] = [text, result].map(|text| text.replace("BLOCK", block));
        assert_eq!(formatted(&text, &settings), result);
    }
}

/// A comment of `///` lines in a region is copied, with its block tags where they are. One right before a
/// region is laid out, as it documents what the region has.
#[test]
fn a_markdown_comment_in_a_region_is_copied() {
    let import = "import a.B;\nimport a.C;\n";
    for (text, result) in [
        (
            "class A {\n // @formatter:off\n /// a  b\n ///   c\n /// @return d\n /// @param e [B]\n int f(int e) {}\n // @formatter:on\n /// a  b\n ///   c\n /// @return d\n /// @param e f\n int f(int e) {} }",
            "import a.B;\n\nclass A {\n  // @formatter:off\n /// a  b\n ///   c\n /// @return d\n /// @param e [B]\n int f(int e) {}\n // @formatter:on\n\n  /// a b c\n  ///\n  /// @param e f\n  /// @return d\n  int f(int e) {}\n}\n",
        ),
        (
            "/// a  b\n/// c\n// @formatter:off\nclass  A {}\n// @formatter:on\n/// [B]\n/// d\nclass  D {}",
            "import a.B;\n\n/// a b c\n// @formatter:off\nclass  A {}\n// @formatter:on\n\n/// [B] d\nclass D {}\n",
        ),
        (
            "/// a  b\n/// c\n/* @formatter:off */ /// a  [B]\n/// c\n/* @formatter:on */ /// d\n/// e\nclass  D {}",
            "import a.B;\n\n/// a  b\n/// c\n/* @formatter:off */ /// a  [B]\n/// c\n/* @formatter:on */\n/// d e\nclass D {}\n",
        ),
    ] {
        assert_eq!(
            formatted(&[import, text].concat(), &FormatterSettings::default()),
            result,
            "{text:?}"
        );
    }
}
