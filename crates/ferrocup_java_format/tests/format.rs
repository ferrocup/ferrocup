//! What the formatter gives for a whole file.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose files can always be read"
)]

use std::sync::Arc;

use ferrocup_config::{FormatterSettings, LineEnding};
use ferrocup_java_format::{FormatError, format, print_tree};
use ferrocup_java_format_check::kept;
use ferrocup_java_parser::parse;
use ferrocup_java_syntax::SyntaxTree;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, apply_edits};

/// The tree of a file. `§` stands for a backslash and a `u`, so that no Unicode escape is written
/// here. Up to Java 26, a Ctrl-Z that ends a file may be an escape.
fn tree(text: &str) -> SyntaxTree {
    let text = SourceText::from_string(text.replace('§', "\\u")).unwrap();
    let parsed = parse(&Arc::new(text), JavaVersion::JAVA_26).unwrap();
    assert_eq!(parsed.errors, []);
    parsed.tree
}

/// A file as the edits lay it out, once it is known to be the same program and to stay as it is.
fn formatted(text: &str, line_ending: LineEnding) -> String {
    let settings = FormatterSettings {
        line_ending,
        ..FormatterSettings::default()
    };
    formatted_with(text, &settings)
}

fn formatted_with(text: &str, settings: &FormatterSettings) -> String {
    let before = tree(text);
    let edits = format(&before, settings).unwrap();
    let result = apply_edits(before.text().as_str(), &edits).unwrap();
    let printed = print_tree(&before, settings).unwrap();
    assert_eq!(result, printed.text());
    let after = tree(&result);
    assert_eq!(kept(&before, &after, settings), Ok(()), "{text:?}");
    assert_eq!(format(&after, settings), Ok(Vec::new()), "{text:?}");
    result.replace("\\u", "§")
}

#[test]
fn a_file_starts_with_its_first_text_and_ends_after_its_last() {
    for (text, result) in [
        ("", ""),
        (" \n\t\n", "\n"),
        ("\n", "\n"),
        ("\u{1A}", "\n"),
        ("class  A{ }", "class A {}\n"),
        ("\n\n  class A { }  \n\n", "class A {}\n"),
        ("class A {\n\n\n  int a ;}\n", "class A {\n\n  int a;\n}\n"),
        ("//a", "// a\n"),
        (
            " /* a */ package b; /* c\n*/ ",
            "/* a */ package b; /* c\n                    */\n",
        ),
        ("class A { }\u{1A}", "class A {}\n"),
        ("class A { }§001a", "class A {}\n"),
    ] {
        assert_eq!(formatted(text, LineEnding::Lf), result, "{text:?}");
    }
}

#[test]
fn a_comment_stays_between_the_tokens_it_is_between() {
    for (text, result) in [
        (
            "package/*a*/ b/*c*/./*d*/ e;",
            "package /*a*/ b /*c*/./*d*/ e;\n",
        ),
        (
            "package // a\n b // c\n . // d\n\n e; /* f */ // g",
            "package // a\n    b // c\n    . // d\n    e; /* f */ // g\n",
        ),
        (
            "/* a */ import b.c; /* c */ /** d */ class E extends c { }",
            "/* a */ import b.c; /* c */\n\n/** d */\nclass E extends c {}\n",
        ),
        (
            "//a\n\n\n//b\nclass A { }//c",
            "// a\n\n// b\nclass A {} // c\n",
        ),
    ] {
        assert_eq!(formatted(text, LineEnding::Lf), result, "{text:?}");
    }
}

#[test]
fn a_comment_that_starts_a_line_after_one_of_several_lines_stays_on_its_own() {
    // On the line of the value, it would count for the width of the name the next time.
    let name = "a".repeat(72);
    let text = format!("class A {{\n  int {name} = /* b\n c */ /* d */\n/* e */ 1;\n}}\n");
    let first = formatted(&text, LineEnding::Lf);
    let expected =
        format!("class A {{\n  int {name} = /* b\n c */ /* d */\n      /* e */ 1;\n}}\n");
    assert_eq!(first, expected);
    assert_eq!(formatted(&first, LineEnding::Lf), first);
}

/// Its width is that of its first line, also for what comes after it on its last line.
#[test]
fn what_follows_a_comment_of_several_lines_breaks_as_if_that_were_one_line() {
    for length in 55..75 {
        let name = "n".repeat(length);
        let text = format!("class A {{ int /* c1 long long long\n*/ {name} =\n/* d */ 1; }}");
        formatted(&text, LineEnding::Lf);
    }
}

#[test]
fn a_comment_before_the_modifiers_does_not_keep_their_line_from_breaking() {
    for text in [
        "class A { void a() { /* b */ final @C TYPE d; } }",
        "class A { /* b */ final @C TYPE d; }",
        "class A { /* b */ final @C TYPE d() {} }",
    ] {
        let text = text.replace("TYPE", &"T".repeat(90));
        let result = formatted(&text, LineEnding::Lf);
        assert!(result.contains("final @C\n"), "{result}");
    }
}

#[test]
fn modifiers_stay_as_written_where_a_region_touches_their_list() {
    for (text, result) in [
        (
            "class A { static /* @formatter:off */ public int a; /* @formatter:on */ }",
            "static /* @formatter:off */ public int a;",
        ),
        (
            "class A { @B /* @formatter:off */ /* @formatter:on */ static public int a; }",
            "/* @formatter:off */ /* @formatter:on */ static public int a;",
        ),
        // The list ends before the region, or starts after it.
        (
            "class A { static public /* @formatter:off */ int a; /* @formatter:on */ }",
            "public static /* @formatter:off */ int a;",
        ),
        (
            "class A { /* @formatter:off */ int a; /* @formatter:on */ static public int b; }",
            "public static int b;",
        ),
        // It is in no region.
        (
            "class A { static /* @formatter:on */ public int a; }",
            "public /* @formatter:on */ static int a;",
        ),
        (
            "class A { static§0020public int a; }",
            "public§0020static int a;",
        ),
    ] {
        let formatted = formatted(text, LineEnding::Lf);
        // An escape is written right after the text before it, with the layout's space after it.
        let formatted = formatted.replace("§0020 ", "§0020");
        assert!(formatted.contains(result), "{formatted}");
    }
}

/// The parser takes the words of each only in some orders. The first compiles from Java 16 on, though
/// section 14.3 of the JLS forbids it, and no longer once it is sorted. The others never compile.
#[test]
fn modifiers_that_a_declaration_cannot_have_stay_as_written() {
    for declaration in [
        "{\n    final static class B {}\n  }",
        "{\n    final volatile transient int a = 1;\n  }",
        "sealed public int a;",
        "sealed static enum B {}",
        "volatile sealed class B {}",
        "synchronized non-sealed class B {}",
    ] {
        let text = format!("class A {{\n  {declaration}\n}}\n");
        assert_eq!(formatted(&text, LineEnding::Lf), text);
    }
}

#[test]
fn a_token_that_adds_nothing_stays_where_the_style_says() {
    for text in [
        // It is in a region, or an escape is beside it.
        "class A {\n  int a;\n  /* @formatter:off */ ; /* @formatter:on */\n}\n",
        "class A {\n  int a;§0020\n  ;\n}\n",
        "class A {\n  int a;\n  ;§0020\n}\n",
        "@A(§0020)\nclass B {}\n",
        // It is the body of a statement, or parts a pattern from the next label.
        "class A {\n  void a() {\n    b:\n    ;\n  }\n}\n",
        "class A {\n  void a() {\n    switch (b) {\n      case C c:\n        ;\n      default:\n        ;\n    }\n  }\n}\n",
        // A documentation comment would be of what is after it.
        "/** a */\n;\n\nclass A {}\n",
        "class A {\n  /** a */\n  ; // b\n  int c;\n}\n",
        "class A {\n  void a() {\n    /** b */\n    ;\n    record C() {}\n  }\n}\n",
    ] {
        assert_eq!(formatted(text, LineEnding::Lf), text);
    }
}

/// The layout can put an escape on another side of a line break, and its width is not known. So values with
/// one between them are in no rows.
#[test]
fn an_escape_between_values_leaves_no_rows() {
    let array = |values: &str| format!("class A {{\n  int[] a = {{{values}}};\n}}\n");
    for (values, result) in [
        ("\n1, 2,\n3, §0009\n 4", "1, 2, 3,§0009 4"),
        ("\n1, 2,\n3, §0009 4", "1, 2, 3,§0009 4"),
        ("\n1, 2,\n§0009 3, 4", "1, 2,§0009 3, 4"),
        ("\n1, 2,§0009\n§0009\n3, 4", "1, 2,§0009\n    §00093, 4"),
        ("§0009\n§0009\n1, 2,\n3, 4", "§0009\n  §00091, 2, 3, 4"),
        ("\n1, 2,\n3§0009, 4", "1, 2, 3§0009, 4"),
        ("\n1, 2,\n3, 4§0009,\n", "\n    1, 2, 3, 4§0009,\n  "),
        (
            "1 // b\n§000a, 2, // c\n3, 4",
            "\n    1 // b\n    §000a, 2, // c\n    3, 4\n  ",
        ),
    ] {
        let text = formatted(&array(values), LineEnding::Lf);
        assert_eq!(text, array(result), "{values:?}");
    }
}

/// Filled arguments with a line comment before a comma can look like rows, which the next run would lay out in
/// another way where the line is narrow.
#[test]
fn a_line_comment_before_a_comma_leaves_no_rows_in_a_call() {
    let call = |arguments: &str| format!("class A {{\n  {{\n    f({arguments});\n  }}\n}}\n");
    let result = call("\n        a, b,\n        this // a\n        , c");
    let settings = FormatterSettings {
        line_width: 16,
        ..FormatterSettings::default()
    };
    for arguments in ["a, b, this // a\n, c", "\na, b,\nthis // a\n, c"] {
        let text = formatted_with(&call(arguments), &settings);
        assert_eq!(text, result, "{arguments:?}");
    }
}

/// The same for the values of an array.
#[test]
fn a_line_comment_before_a_comma_leaves_no_rows_in_an_array() {
    let settings = FormatterSettings {
        line_width: 12,
        ..FormatterSettings::default()
    };
    for (start, end) in [("int[] a = ", ";"), ("@A(", ")\n  int a;")] {
        let array = |values: &str| format!("class A {{\n  {start}{{{values}}}{end}\n}}\n");
        let result = "\n    xx // ccc\n    , xxxx,\n    x, xx,\n    x, xxx\n  ";
        for values in ["xx // ccc\n,\nxxxx,\nx, xx, x, xxx", result] {
            let text = formatted_with(&array(values), &settings);
            assert!(
                text.contains(&format!("{{{result}}}")),
                "{values:?}: {text}"
            );
        }
    }
}

/// Beside the end of an array of several lines, a value would look like a part of a row, whose values go to
/// lines of their own the next time. The results are those of the reference formatter.
#[test]
fn a_value_after_an_array_of_several_lines_starts_a_line() {
    let settings = FormatterSettings {
        line_width: 12,
        ..FormatterSettings::default()
    };
    let array = |values: &str| format!("class A {{\n  int[][]\n      a = {{{values}}};\n}}\n");
    for (values, result) in [
        (
            "{xx, xx}, c, {xx, xx}, aa",
            "\n    {\n      xx, xx\n    },\n    c,\n    {\n      xx, xx\n    },\n    aa\n  ",
        ),
        (
            "c, d, {xx, xx}, d, e, f",
            "\n    c, d,\n    {\n      xx, xx\n    },\n    d, e, f\n  ",
        ),
        // A comma that starts a line has the next value beside it.
        (
            "c, {aa} // d\n, e, {}",
            "\n    c,\n    {\n      aa\n    } // d\n    , e, {}\n  ",
        ),
        // Nothing breaks an empty one, however wide the comment is.
        (
            "{}, c, {} // ddd\n, e, f",
            "\n    {}, c,\n    {} // ddd\n    , e, f\n  ",
        ),
    ] {
        assert_eq!(formatted_with(&array(values), &settings), array(result));
    }

    // The array of an annotation is another kind of node.
    let settings = FormatterSettings {
        line_width: 9,
        ..FormatterSettings::default()
    };
    let result = formatted_with("@B({{xx,a},b,{xx,a},c}) class A { }", &settings);
    let lines: Vec<&str> = result.lines().map(str::trim).collect();
    assert!(lines.contains(&"b,") && lines.contains(&"c"), "{result}");
}

/// A comment of several lines beside an item splits rows of arrays. With another comment right after it, it
/// comes to be on a line of its own, where it is beside none.
#[test]
fn a_comment_that_goes_to_a_line_of_its_own_splits_no_rows() {
    let array = |start: &str| {
        format!(
            "class A {{\n  int[][] a = {{\n    {start}{{1}}, {{2}},\n    {{3}}, {{4}}\n  }};\n}}\n"
        )
    };
    for (before, after) in [
        (
            "/* b\n     * c */ /* d */ ",
            "/* b\n     * c */\n    /* d */ ",
        ),
        (
            "/* b\n     * c */ // d\n    ",
            "/* b\n     * c */\n    // d\n    ",
        ),
    ] {
        assert_eq!(formatted(&array(before), LineEnding::Lf), array(after));
    }
}

/// A `.` beside a comment that starts a line stays there. On a line of its own, the links would have more
/// room the next time.
#[test]
fn links_that_do_not_fit_beside_a_comment_break_after_the_first() {
    let settings = FormatterSettings {
        line_width: 24,
        ..FormatterSettings::default()
    };
    let chain = |links: &str| format!("class A {{\n  {{\n    ((A) b) // c\n{links};\n  }}\n}}\n");
    for slashes in ["//", "///"] {
        for (links, result) in [
            (
                "// b\n/* c */ .d().stream()",
                "        // b\n        /* c */ .d()\n            .stream()",
            ),
            (
                "/* c */ .cccccccc.d(a)",
                "        /* c */ .cccccccc\n            .d(a)",
            ),
            (
                "/* c */\n.d().stream()",
                "        /* c */\n        .d().stream()",
            ),
        ] {
            let [text, result] = [links, result].map(|links| chain(links).replace("//", slashes));
            assert_eq!(formatted_with(&text, &settings), result);
        }
    }
}

#[test]
fn the_empty_lines_around_a_body_are_those_around_its_braces() {
    for (text, result) in [
        ("while (b)\n\n;\nc();", "while (b) {}\n    c();"),
        ("while (b);\n\nc();", "while (b) {}\n\n    c();"),
        (
            "while (b) // c\n\n;\nd();",
            "while (b) { // c\n    }\n    d();",
        ),
        (
            "while (b)\n; // c\nd();",
            "while (b) { // c\n    }\n    d();",
        ),
        (
            "if (b)\n\nc();\nd();",
            "if (b) {\n      c();\n    }\n    d();",
        ),
        (
            "if (b)\n// c\n\nd();",
            "if (b) {\n      // c\n\n      d();\n    }",
        ),
    ] {
        let method = |body: &str| format!("class A {{\n  void a() {{\n    {body}\n  }}\n}}\n");
        assert_eq!(formatted(&method(text), LineEnding::Lf), method(result));
    }
}

/// javac lets a pattern variable out of the body of a `do` that is no block (JLS 6.3.2 does not).
#[test]
fn a_body_of_a_do_that_introduces_a_variable_stays_without_braces() {
    for (text, result) in [
        (
            "do if (!(b instanceof C d)) return; while (e(d));",
            "do\n      if (!(b instanceof C d)) {\n        return;\n      }\n    while (e(d));",
        ),
        (
            "do e(b instanceof C d); while (f);",
            "do {\n      e(b instanceof C d);\n    } while (f);",
        ),
    ] {
        let method = |body: &str| format!("class A {{\n  void a() {{\n    {body}\n  }}\n}}\n");
        assert_eq!(formatted(&method(text), LineEnding::Lf), method(result));
    }
}

/// An escape goes with what is before it, and the braces of a second run are in the same place. A space
/// keeps an escaped carriage return and the line feed after it apart, which would be one line ending.
#[test]
fn braces_are_added_beside_escapes() {
    for (text, result) in [
        ("if (b) c();§0020", "if (b) {\n      c();\n    }§0020"),
        ("if (b)§0020c();", "if (b)§0020 {\n      c();\n    }"),
        (
            "if (b) c(); //d §000dc();",
            "if (b) {\n      c();\n    } // d §000d \n    c();",
        ),
        (
            "if (b) //d §000dc();",
            "if (b) { // d §000d \n      c();\n    }",
        ),
        // As after a brace of the file, the escape is before what the block has.
        (
            "if (b) // d\n§0009  c();",
            "if (b) { // d\n    §0009c();\n    }",
        ),
        (
            "if (b) /// d\n§0009  c();",
            "if (b) {\n      /// d\n      §0009c();\n    }",
        ),
        ("while (b) // d\n§0020;", "while (b) { // d\n      §0020}"),
        (
            "if (b) // d §000d// e\n\n    c();",
            "if (b) { // d §000d \n      // e\n\n      c();\n    }",
        ),
        (
            "while (b)§0020;§0020/* c */",
            "while (b)§0020 {§0020\n      /* c */\n    }",
        ),
    ] {
        let method =
            |statement: &str| format!("class A {{\n  void a() {{\n    {statement}\n  }}\n}}\n");
        assert_eq!(formatted(&method(text), LineEnding::Lf), method(result));
    }
}

#[test]
fn a_semicolon_is_no_longer_there_for_what_is_beside_it() {
    for (text, result) in [
        (";", "\n"),
        (";;class A{};;", "class A {}\n"),
        (
            "class A{enum B{/* c */;}}",
            "class A {\n  enum B {\n    /* c */\n  }\n}\n",
        ),
        (
            "class A{int a;\n;\nint b;\n\n;\nint c;}",
            "class A {\n  int a;\n  int b;\n\n  int c;\n}\n",
        ),
        (
            "class A{/** b */;;/** c */;}",
            "class A {\n  /** b */\n  /** c */\n}\n",
        ),
        (
            "class A{void a(){/** b */;;c();switch(d){case 1:e();/* f */;/* g */}}}",
            "class A {\n  void a() {\n    /** b */\n    c();\n    switch (d) {\n      case 1:\n        e(); /* f */ /* g */\n    }\n  }\n}\n",
        ),
    ] {
        assert_eq!(formatted(text, LineEnding::Lf), result, "{text}");
        assert_eq!(formatted(result, LineEnding::Lf), result, "{text}");
    }
}

#[test]
fn a_space_is_after_the_last_of_the_comments_after_an_opening() {
    // google-java-format has no space between the two comments.
    let text = "class A {\n  int a = (/* b */ /* c */ d);\n}\n";
    assert_eq!(formatted(text, LineEnding::Lf), text);
}

#[test]
fn brackets_after_a_name_in_a_catch_stay_with_it() {
    // google-java-format fails on this input.
    let text = "class A {\n  {\n    try {\n    } catch (E | F e[]) {\n    }\n  }\n}\n";
    assert_eq!(formatted(text, LineEnding::Lf), text);
}

#[test]
fn every_line_ends_as_the_option_says() {
    let text = "/*a\nb*/ class A {\r  String b = \"\"\"\r\n    c\n    \"\"\"; //d\n\r}";
    let result = "/*a\nb*/ class A {\n  String b =\n      \"\"\"\n      c\n      \"\"\"; // d\n}\n";
    for ending in [LineEnding::Lf, LineEnding::CrLf, LineEnding::Cr] {
        let result = result.replace('\n', ending.as_str());
        assert_eq!(formatted(text, ending), result);
    }
}

#[test]
fn an_escape_stays() {
    for text in [
        "§0020",
        "§000a",
        "§0020class A { }§0020",
        "§000a§0020/*a*/§0020§000a",
        "//a§000a",
        "§0020 §000a class A { } §0020 \n §0009",
        "package§0020a§000a;",
        "import a§000a.b; §0020 //c§000aclass D { }",
        "//a§000a§0020//b§000d/*c*/§0009\n\n§0020;",
        "/*a*/§0020\n§0020package b;",
        "//a §000apackage b;",
        "class A /* a\n * b */ extends B {}",
        "class A extends B /* a\n * b */ implements C {}",
        "class A implements // h§000a /* x */ B, C {}",
        "class A { int a; /** d */ // b\n §0009\n }",
        "class A { int a;\n /* b */\n §0009\n\n }",
        "//§0020a \n/*b\n   §000a c\n§0020d*/ /*e*/§0020/** f */§000apackage g;",
        "/*a*/ §000aclass A { }",
        "/*a*/§000a class A { }",
        "package /*a*/ §000ap /*b*/§0020;",
        "import a.b; //c§000a/*d*/\nclass A { }",
        "class A { } //b§000a//c\nclass D { }",
        // The line ending would be one terminator with the escape.
        "/*\n§000a*/",
        "/*§000d\r\n*/",
        "class A { String a = \"\"\"\n§000a  \"\"\"; }",
    ] {
        for ending in [LineEnding::Lf, LineEnding::CrLf, LineEnding::Cr] {
            let result = formatted(text, ending);
            assert_eq!(
                result.matches('§').count(),
                text.matches('§').count(),
                "{text:?} and {result:?}"
            );
        }
    }
}

/// The white space that ends the empty line says whether the JDK sees a tag after it, so it stays, and
/// the comment is left as it is.
#[test]
fn a_backslash_before_an_empty_line_leaves_a_markdown_comment_as_it_is() {
    let file = |end: &str| format!("///a\\\n///{end}\n/// @param  b\nclass A {{}}\n");
    // An escape of a line end is written as the line end.
    for (end, kept) in [("", ""), (" ", " "), ("  ", "  "), (" §000d", " ")] {
        assert_eq!(formatted(&file(end), LineEnding::Lf), file(kept), "{end:?}");
    }
}

/// The backslash hides two characters from the JDK. Without the white space it would hide the end of the line,
/// and with it the tag or the empty line that is next. A `{@@` hides one.
#[test]
fn white_space_that_is_hidden_from_the_jdk_leaves_a_markdown_comment_as_it_is() {
    for text in [
        "/// One.\n///\n/// @param a  b \\* \n/// @return c\n",
        "/// One.\n///\n/// @param a  b c:\\n \n/// @throws D e\n",
        "/// One.\n///\n/// @return c  d \\*\t\n/// @since 1\n",
        "/// One  \\* \n///\n///     {@code x} b\n",
        "/// One  \\* \n/// two\n",
        "/// One  \\* \n",
        "/// One  {@@ \n/// two\n",
        "/// One  §005c* \n/// two\n",
        "/// One.\n///\n/// @param a  b §uu005C§002a\t\n/// @return c\n",
        "/// One  §005c \n/// two\n",
        "/// One  é§005c日 \n/// two\n",
        "/// One  {@@\n///  \n/// @return b\n",
        "/// One  {@§0040 \n/// two\n",
        "/// One  §007b@@ \n/// two\n",
        "/// One  { \n",
        "/// One  §007b \n",
    ] {
        let text = format!("{text}class A {{}}\n");
        assert_eq!(formatted(&text, LineEnding::Lf), text);
    }
    // After another backslash a Unicode escape is none (JLS 3.3).
    let text = "/// One  \\§002a \n/// two  is\\§0020\nclass A {}\n";
    let result = "/// One \\§002a two is\\§0020\nclass A {}\n";
    assert_eq!(formatted(text, LineEnding::Lf), result);
    // The import that is removed leaves the two comments beside each other. They document nothing.
    for between in ["\n/// b\n", "/// b\n", "import q.B;\n/// b\n"] {
        let text =
            format!("/// a\nimport q.C;\n/// {{ \n{between}import q.A;\nclass X {{\n  A a;\n}}\n");
        let result = formatted(&text, LineEnding::Lf);
        assert!(result.contains("/// {\n"), "{result}");
    }
    // In a comment that is no documentation it goes.
    let text = "// One \\* \nclass A {}\n";
    assert_eq!(formatted(text, LineEnding::Lf), "// One \\*\nclass A {}\n");
}

/// The JDK looks for the two spaces that end a line on the page only where the line ends in text, and else goes
/// by the last one that did. White space after a mark is such text.
#[test]
fn white_space_that_stops_a_line_break_on_the_page_stays() {
    for text in [
        "/// One  \n/// `b` \n/// two\n",
        "/// One  \n/// *b*\t\n/// two\n",
        "/// One  \n/// [b](c)\n/// <b> \n/// two\n",
        "/// One  \n/// b\\\n/// c &amp; \n/// two\n",
        "/// One\n///\n/// - a  \n///   `b` \n///   c\n",
        "/// One  \n/// `b\n/// c` \n/// two\n",
        "/// One  \n/// <b\n/// c> \n/// two\n",
        "/// One  \n/// b \\.\n/// `c` \n/// two\n",
        "/// One  \n/// §0060b§0060 \n/// two\n",
        "/// One§0020 \n/// `b` \n/// two\n",
        "/// One  \n/// b§2014\n/// two  three\n",
        "/// One§005c\\§0020 \n/// two\n",
        "/// One  \n/// §005c\\§0060 \n/// two\n",
        "/// One  \n/// b§d83d§de00\n/// two  three\n",
        "/// One  \n/// b \\.\n/// two\n",
        "/// One  \n/// b \\,\n/// two  three\n",
    ] {
        let text = format!("{text}class A {{}}\n");
        assert_eq!(formatted(&text, LineEnding::Lf), text);
    }
    for text in [
        "/// One\n/// `b`   c `d`# \n/// two\n",
        "/// One  \n/// `b`   {@code c} \n/// two\n",
        "/// One  \n///\n/// `b` \n/// `#c\n",
    ] {
        let text = format!("{text}class A {{}}\n");
        let result = formatted(&text, LineEnding::Lf);
        assert!(!result.replace("  \n", "").contains(" \n"), "{result}");
    }
}

/// The white space before the `///` of a line is layout. In the text of a line a form feed is text.
#[test]
fn a_form_feed_before_a_line_of_a_markdown_comment_is_layout() {
    for space in ["\u{C}", "\u{C}  ", "  \u{C}", "\t\u{C}\t"] {
        for end in ["\n", "\r\n", "\r"] {
            let text = format!("/// a{end}{space}/// b  c{end}{space}class A {{}}\n");
            let result = formatted(&text, LineEnding::Lf);
            assert_eq!(result, "/// a b c\nclass A {}\n", "{space:?} {end:?}");
        }
    }
    for text in [
        "/// a\n///\u{C}/// b  c",
        "/// a\n/// b  c\u{C}",
        "/// a\n/// \u{C} b  c",
    ] {
        let text = format!("{text}\nclass A {{}}\n");
        assert_eq!(formatted(&text, LineEnding::Lf), text);
    }
}

/// The JDK leaves out the marker of an item with white space after it at the end of a description, but for a
/// `-`. Without the white space the marker is on the page.
#[test]
fn white_space_after_a_marker_alone_leaves_a_markdown_comment_as_it_is() {
    for line in [
        "+ ",
        "*\t",
        "10. ",
        "3)  ",
        "- + ",
        "> 1. ",
        ">+ ",
        "1. - * ",
        "@return + ",
        "@param  a 1. ",
        "@see A#b(int,  int) + ",
        "@param\n/// a 1. ",
        "@throws\n/// B\n/// + ",
        "@see A#b(\n/// int\n/// ) + ",
        "10§002e ",
        "§0031. ",
        "§0040return + ",
        "@return §002b\t",
    ] {
        for end in ["", "\n///\n/// @since 1"] {
            let text = format!("/// One  two\n///\n/// {line}{end}\nclass A {{}}\n");
            assert_eq!(formatted(&text, LineEnding::Lf), text);
        }
    }
    for line in ["-", "> -", "a 10.", "@return a b 10."] {
        let text = |space: &str| format!("/// One\n///\n/// {line}{space}\nclass A {{}}\n");
        assert_eq!(formatted(&text(" "), LineEnding::Lf), text(""));
    }
    // A `///` in the text of a line is no part of the frame, so the marker after it is not alone.
    let text = "/// a  b\n/// /// + \nclass A {}\n";
    let result = "/// a b /// +\nclass A {}\n";
    assert_eq!(formatted(text, LineEnding::Lf), result);
}

/// The later lines of a tag go two columns in. A fence that is four in does not end the code to the JDK.
#[test]
fn code_whose_end_would_be_text_leaves_a_markdown_comment_as_it_is() {
    for end in ["  ```", "   ```", "  ``` "] {
        let text =
            format!("/// a\n///\n/// @return b  c\n///\n/// ```\n/// d\n/// {end}\nclass A {{}}\n");
        let result = text.replace("``` ", "```");
        assert_eq!(formatted(&text, LineEnding::Lf), result, "{end:?}");
    }
    let text = "/// a\n///\n/// @return b  c\n///\n/// ```\n/// d\n///  ```\nclass A {}\n";
    let result = "/// a\n///\n/// @return b c\n///\n///   ```\n///   d\n///    ```\nclass A {}\n";
    assert_eq!(formatted(text, LineEnding::Lf), result);
}

/// White space alone is no code after a table.
#[test]
fn white_space_after_the_last_line_of_a_markdown_comment_changes_no_layout() {
    let text = "/// a  b\n///\n/// | c |\n/// |---|\n///      \nclass A {}\n";
    let result = "/// a b\n///\n/// | c |\n/// |---|\nclass A {}\n";
    assert_eq!(formatted(text, LineEnding::Lf), result);
}

/// A `///` in the text of a line starts no line, so what is before it is not at the end of one.
#[test]
fn a_tab_before_slashes_in_a_line_leaves_a_markdown_comment_as_it_is() {
    for text in [
        "/// Text\t/// more  text.",
        "/// Text.\n///\n///\t/// b();\n/// c",
        "/// a  b\n/// c \t///",
    ] {
        let text = format!("{text}\nclass A {{}}\n");
        assert_eq!(formatted(&text, LineEnding::Lf), text);
    }
    // One at the end of a line goes.
    let result = formatted("/// a\t\n/// b\nclass A {}\n", LineEnding::Lf);
    assert_eq!(result, "/// a b\nclass A {}\n");
}

#[test]
fn a_fence_in_a_markdown_comment_has_its_end_with_any_line_ending() {
    for end in ["\n", "\r\n", "\r"] {
        let text = ["///```", "///  a", "///```", "class A {}", ""].join(end);
        let result = "/// ```\n///   a\n/// ```\nclass A {}\n";
        assert_eq!(formatted(&text, LineEnding::Lf), result, "{end:?}");
    }
}

/// Two spaces that end a line of a `///` comment can end the line on the page, as a `\` there does.
/// What is copied from such a comment has no white space at the ends of its lines, so a comment with
/// one of these in something that is copied stays as it is written.
#[test]
fn a_hard_break_in_what_is_copied_stays() {
    for text in [
        "{@index \"t\" `  \n/// | c}",
        "{@index t \"  \n/// c}",
        "{@index \"a b\" x  \n/// y} z",
        "{@index \"t\" \\\n/// x}\n/// more",
        "> [foo  \n/// > bar][String]",
        "<b title=\"{@index \"t\" x  \n/// y}\">z</b>",
    ] {
        let file = format!("/// x\n/// {text}\nclass A {{}}\n");
        assert_eq!(formatted(&file, LineEnding::Lf), file, "{text:?}");
    }
}

/// To the JDK a block tag can follow the `}` of an inline tag that spans lines. It is no text beside that
/// tag, so it can start a line of its own.
#[test]
fn a_block_tag_after_the_end_of_an_inline_tag_starts_its_own_line() {
    for (before, after) in [("@return y", "@return y"), ("@return", "@return")] {
        let file = format!("/// {{@foo\n/// }}{before}\nclass A {{}}\n");
        let result = format!("/// {{@foo\n/// }}\n///\n/// {after}\nclass A {{}}\n");
        assert_eq!(formatted(&file, LineEnding::Lf), result, "{before:?}");
    }
}

/// A `\` that ends a line of a `///` comment hides what is next from the JDK, so the white space of a
/// line that has nothing else stays. Without it, the JDK stops with an error on a `{@snippet` that
/// has no end, as in the first file.
#[test]
fn white_space_alone_on_the_line_after_a_backslash_stays() {
    for text in [
        "/// - x\n///   {@snippet : two words<br>@z\"- i_e_\\\n///   \nclass A {}\n",
        "/// a\\\n///  \n/// b\nclass A {}\n",
        "///\n/// {@foo  \\\n/// \n/// }\nclass A {}\n",
        "/// ```\n/// a\\\n/// \n/// ```\nclass A {}\n",
        "///     a\\\n///   \n/// b\nclass A {}\n",
        "/// a§005c\n///  \n/// b\nclass A {}\n",
    ] {
        assert_eq!(formatted(text, LineEnding::Lf), text, "{text:?}");
    }
}

/// A line of white space is empty, also with a tab in it, so it starts no block after a tag that ends on
/// the line before. The comment is laid out in one run.
#[test]
fn a_line_of_white_space_after_a_snippet_is_an_empty_line() {
    let tag = "/// {@snippet :\n/// }\n";
    for space in ["", " ", "\t", " \t", "  \t ", "    \t"] {
        let text = format!("/// a\n/// b\n{tag}///{space}\nclass A {{}}\n");
        let result = format!("/// a b\n{tag}class A {{}}\n");
        assert_eq!(formatted(&text, LineEnding::Lf), result, "{space:?}");
    }
    // To Markdown a space that does not break is text, so this line is no line across the page.
    let text = "/// a {@foo a}\n/// --\u{A0}\n/// b\nclass A {}\n";
    let result = "/// a {@foo a}\n/// --\u{A0} b\nclass A {}\n";
    assert_eq!(formatted(text, LineEnding::Lf), result);
}

/// Four spaces after a mark of a quote count where they stay: before another mark, and in front of the two
/// spaces that make a break. Before a tab at the end of a line they go, so the comment is laid out in one run.
#[test]
fn white_space_that_goes_after_the_marks_of_quotes_does_not_count() {
    for space in ["    \t", "     \t"] {
        let text = format!("/// a\n/// b > >{space}\n/// c\nclass A {{}}\n");
        let result = "/// a b > > c\nclass A {}\n";
        assert_eq!(formatted(&text, LineEnding::Lf), result, "{space:?}");
    }
}

/// The JDK leaves out a vertical tab that ends a link definition, which to Markdown is text. A comment that
/// has one is left as it is, like one with a form feed.
#[test]
fn a_markdown_comment_with_a_vertical_tab_is_not_laid_out() {
    for text in [
        "/// [a]: b\u{B}\n/// [a] c\nclass A {}\n",
        "/// [a]: b§000b\n/// [a] c\nclass A {}\n",
        "///@e\n///>a  \n/// {@return\u{B}\n///}\nclass A {}\n",
    ] {
        assert_eq!(formatted(text, LineEnding::Lf), text, "{text:?}");
    }
}

#[test]
fn a_file_with_a_syntax_error_is_refused() {
    let text = Arc::new(SourceText::from_string("class A {".to_owned()).unwrap());
    let tree = parse(&text, JavaVersion::NEWEST).unwrap().tree;
    let settings = FormatterSettings::default();
    assert_eq!(format(&tree, &settings), Err(FormatError::SyntaxError));
    let error = print_tree(&tree, &settings).unwrap_err();
    assert_eq!(error.to_string(), "the file has a syntax error");
}

/// A line end after a comment that names an argument is taken out, so the comment goes with what
/// follows it from the first run on.
#[test]
fn a_line_end_after_a_comment_that_names_an_argument_changes_nothing() {
    for (line_width, file) in [
        (
            40,
            "class X { private static final /* n= */ long x = /* n= */#1L; }",
        ),
        (
            60,
            "public final class /* n= */ X<T extends B & C> extends Y /* n= */#implements Z, W {}",
        ),
    ] {
        let settings = FormatterSettings {
            line_width,
            ..FormatterSettings::default()
        };
        let written = formatted_with(&file.replace('#', " "), &settings);
        let broken = formatted_with(&file.replace('#', "\n"), &settings);
        assert_eq!(broken, written, "width {line_width}");
    }
}

/// A comment that names an argument does not look for what follows it past a marker, which starts or
/// ends a region.
#[test]
fn a_comment_that_names_an_argument_stays_before_a_marker() {
    for off in ["/* @formatter:off */", "// @formatter:off\n"] {
        let file = format!("sealed class A /* n= */ {off}\npermits B {{}}\n");
        let settings = FormatterSettings {
            line_width: 40,
            ..FormatterSettings::default()
        };
        formatted_with(&file, &settings);
    }
    let file = "class A {\n  int d; /* n= */ /* @formatter:off */ /* @formatter:on */\n\n  /* e */ void e() {}\n}\n";
    assert_eq!(formatted(file, LineEnding::Lf), file);
}

/// The layout goes by a comment that names an argument as it is written, so that a file is laid out the
/// same whichever way it has the comment.
#[test]
fn a_comment_that_names_an_argument_is_laid_out_as_it_is_written() {
    let long = "t".repeat(53);
    let name = "v".repeat(43);
    let text = "s".repeat(88);
    for file in [
        format!("class A {{ private {long} # {name}; }}"),
        format!("class A {{ void f({long} # {name}, int b) {{}} }}"),
        format!("class A {{ int z;\n#\n@B int a = \"{text}\";\nint y; }}"),
        format!("class A {{ String a = \"{}\" #; }}", "aaaa ".repeat(17)),
        format!("class A {{ int a = /* c */ # {text}; }}"),
    ] {
        let written = file.replace('#', "/* n= */");
        let written = formatted(&written, LineEnding::Lf);
        for other in ["/*n=*/", "/* n = */", "/*n\n=*/"] {
            let file = file.replace('#', other);
            assert_eq!(formatted(&file, LineEnding::Lf), written, "{file:?}");
        }
    }
}

#[test]
fn a_comment_after_the_angle_of_type_parameters_keeps_the_components_of_a_record_together() {
    // google-java-format 2.0.0 has its items one continuation less far in, as for any such comment.
    let text = "record P< // c\n    A, B>(A a, B b) {}\n";
    assert_eq!(formatted(text, LineEnding::Lf), text);
}
