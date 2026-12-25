//! What is reported of a `ferrocup.toml`, held in snapshots. The running version is written as
//! `VERSION` in them.
#![expect(
    clippy::unwrap_used,
    clippy::needless_raw_string_hashes,
    reason = "a helper that can't build its input fails the test, and expect-test writes every snapshot with hashes"
)]

use expect_test::{Expect, expect};
use ferrocup_config::{ConfigFile, FERROCUP_VERSION, Problem, read};
use ferrocup_diagnostics::{Diagnostic, Subject, to_text};
use ferrocup_text::SourceText;

fn read_text(text: &str) -> (SourceText, ConfigFile) {
    let text = text.replace("VERSION", FERROCUP_VERSION);
    let source = SourceText::from_string(text).unwrap();
    let file = read(&source);
    (source, file)
}

/// Checks the codes of a file's problems, in order, and then the problems as a person sees them.
#[track_caller]
fn check(text: &str, expected: &Expect) {
    let (source, file) = read_text(text);
    assert_eq!(file.settings(), None);
    let codes: Vec<_> = file.problems().iter().map(Problem::code).collect();
    let diagnostics: Vec<Diagnostic> = file.problems().iter().map(Problem::to_diagnostic).collect();
    let subject = Subject::Text {
        path: "ferrocup.toml",
        text: &source,
    };
    let shown = to_text(subject, &diagnostics, 0).unwrap().text;
    let shown = shown.replace(FERROCUP_VERSION, "VERSION");
    expected.assert_eq(&format!("{}\n\n{shown}", codes.join(", ")));
}

/// Checks a file whose required keys are right.
#[track_caller]
fn check_with_required(text: &str, expected: &Expect) {
    let text = format!("ferrocup-version = \"VERSION\"\njava-version = 17\n{text}");
    check(&text, expected);
}

#[test]
fn a_file_with_every_key_and_table_has_no_problem() {
    let text = "java-version = 17\ninclude = [\"*.java\"]\nexclude = [\"gen/\"]\n\
                ferrocup-version = \"VERSION\"\n[formatter]\nindent-width = 4\nline-width = 120\n\
                line-ending = \"cr\"\nsort-imports = false\nremove-unused-imports = true\n\
                reorder-modifiers = false\nreflow-long-strings = true\n\
                format-doc-comments = false\nremove-redundant-semicolons = true\n\
                remove-empty-annotation-parentheses = false\n\
                remove-lambda-parameter-parentheses = true\nsort-module-directives = false\n\
                add-braces = true\nuppercase-long-suffix = false\nsort-doc-tags = true\n\
                off-marker = \"off\"\non-marker = \"on\"\n[linter]\n";
    let (_, file) = read_text(text);
    assert_eq!(file.problems(), []);
    assert!(file.settings().is_some());
}

#[test]
fn each_mistake_in_the_toml_is_reported_and_nothing_else() {
    check(
        "jav-version = 1 2\ninclude = \nexclude = [\"a\"\n",
        &expect![[r#"
            invalid-toml, invalid-toml, invalid-toml

            ferrocup.toml:1:15: error: this is not valid TOML: string values must be quoted, expected literal string
              |
            1 | jav-version = 1 2
              |               ^^^

            ferrocup.toml:2:11: error: this is not valid TOML: string values must be quoted, expected literal string
              |
            2 | include =
              |           ^

            ferrocup.toml:3:15: error: this is not valid TOML: unclosed array, expected `]`
              |
            3 | exclude = ["a"
              |               ^
        "#]],
    );
}

#[test]
fn a_mistake_at_the_end_of_a_line_that_ends_in_a_carriage_return() {
    check(
        "java-version =\r\ninclude = []\r\n",
        &expect![[r#"
        invalid-toml

        ferrocup.toml:1:15: error: this is not valid TOML: string values must be quoted, expected literal string
          |
        1 | java-version =
          |               ^
    "#]],
    );
}

/// The parser reports a string that is not closed at the line feed. That is inside the line ending.
#[test]
fn a_mistake_inside_a_line_ending() {
    check(
        "a = \"x\r\ninclude = []\r\n",
        &expect![[r#"
        invalid-toml, invalid-toml

        ferrocup.toml:1:7: error: this is not valid TOML: invalid basic string, expected `"`
          |
        1 | a = "x
          |       ^

        ferrocup.toml:1:7: error: this is not valid TOML: invalid basic string, expected non-double-quote visible characters, `\`
          |
        1 | a = "x
          |       ^
    "#]],
    );
}

#[test]
fn what_the_parser_takes_for_a_number_and_is_none() {
    check(
        "ferrocup-version = \"VERSION\"\njava-version = 0x\nexclude = [0o, { a = 0b }]\n\
         include = [1_7x, -9_b]\n",
        &expect![[r#"
            invalid-toml, invalid-toml, invalid-toml, invalid-toml, invalid-toml

            ferrocup.toml:2:16: error: this is not valid TOML: `0x` is not a number
              |
            2 | java-version = 0x
              |                ^^

            ferrocup.toml:3:12: error: this is not valid TOML: `0o` is not a number
              |
            3 | exclude = [0o, { a = 0b }]
              |            ^^

            ferrocup.toml:3:22: error: this is not valid TOML: `0b` is not a number
              |
            3 | exclude = [0o, { a = 0b }]
              |                      ^^

            ferrocup.toml:4:12: error: this is not valid TOML: `1_7x` is not a number
              |
            4 | include = [1_7x, -9_b]
              |            ^^^^

            ferrocup.toml:4:18: error: this is not valid TOML: `-9_b` is not a number
              |
            4 | include = [1_7x, -9_b]
              |                  ^^^^
        "#]],
    );
}

#[test]
fn a_key_that_is_set_twice() {
    check_with_required(
        "java-version = 21\n",
        &expect![[r#"
        invalid-toml

        ferrocup.toml:3:1: error: this is not valid TOML: duplicate key
          |
        3 | java-version = 21
          | ^^^^^^^^^^^^
    "#]],
    );
}

#[test]
fn a_required_key_that_is_missing() {
    check(
        "",
        &expect![[r#"
        missing-key, missing-key

        ferrocup.toml: error: `ferrocup-version` is missing
          = help: add it above the first table, such as `ferrocup-version = "VERSION"`

        ferrocup.toml: error: `java-version` is missing
          = help: add it above the first table, such as `java-version = 17`
    "#]],
    );
}

#[test]
fn a_key_that_is_not_known() {
    check_with_required(
        "exlude = []\n[format]\n",
        &expect![[r#"
        unknown-key, unknown-key

        ferrocup.toml:3:1: error: unknown key `exlude`
          |
        3 | exlude = []
          | ^^^^^^
          = help: the closest known key is `exclude`

        ferrocup.toml:4:2: error: unknown key `format`
          |
        4 | [format]
          |  ^^^^^^
          = help: the closest known key is `formatter`
    "#]],
    );
}

#[test]
fn a_key_in_a_table_that_has_none() {
    check_with_required(
        "[linter]\nline-length = 100\n[linter.rules]\n",
        &expect![[r#"
            unknown-key, unknown-key

            ferrocup.toml:4:1: error: unknown key `line-length` in the table `linter`
              |
            4 | line-length = 100
              | ^^^^^^^^^^^
              = help: this version of Ferrocup has no settings in that table

            ferrocup.toml:5:9: error: unknown key `rules` in the table `linter`
              |
            5 | [linter.rules]
              |         ^^^^^
              = help: this version of Ferrocup has no settings in that table
        "#]],
    );
}

#[test]
fn a_key_that_the_formatter_does_not_have() {
    check_with_required(
        "line-width = 100\n[formatter]\nline-length = 100\nindent = 4\nsort-import = 1\nmarker = 1\n\
         [linter]\nadd-braces = true\n",
        &expect![[r#"
            unknown-key, unknown-key, unknown-key, unknown-key, unknown-key, unknown-key

            ferrocup.toml:3:1: error: unknown key `line-width`
              |
            3 | line-width = 100
              | ^^^^^^^^^^
              = help: write it in the table `formatter`

            ferrocup.toml:5:1: error: unknown key `line-length` in the table `formatter`
              |
            5 | line-length = 100
              | ^^^^^^^^^^^
              = help: the closest known key is `line-width`

            ferrocup.toml:6:1: error: unknown key `indent` in the table `formatter`
              |
            6 | indent = 4
              | ^^^^^^
              = help: the closest known key is `indent-width`

            ferrocup.toml:7:1: error: unknown key `sort-import` in the table `formatter`
              |
            7 | sort-import = 1
              | ^^^^^^^^^^^
              = help: the closest known key is `sort-imports`

            ferrocup.toml:8:1: error: unknown key `marker` in the table `formatter`
              |
            8 | marker = 1
              | ^^^^^^
              = help: the closest known key is `on-marker`

            ferrocup.toml:10:1: error: unknown key `add-braces` in the table `linter`
               |
            10 | add-braces = true
               | ^^^^^^^^^^
               = help: write it in the table `formatter`
        "#]],
    );
}

#[test]
fn an_option_of_the_wrong_type() {
    check_with_required(
        "[formatter]\nindent-width = \"4\"\nline-width = 80.0\nline-ending = 1\n\
         sort-imports = \"false\"\nadd-braces = 0\noff-marker = false\non-marker = [\"on\"]\n",
        &expect![[r#"
            wrong-type, wrong-type, wrong-type, wrong-type, wrong-type, wrong-type, wrong-type

            ferrocup.toml:4:16: error: `indent-width` must be a whole number, and this is a string
              |
            4 | indent-width = "4"
              |                ^^^
              = help: write it as in `indent-width = 2`

            ferrocup.toml:5:14: error: `line-width` must be a whole number, and this is a floating-point number
              |
            5 | line-width = 80.0
              |              ^^^^
              = help: write it as in `line-width = 100`

            ferrocup.toml:6:15: error: `line-ending` must be a string, and this is a whole number
              |
            6 | line-ending = 1
              |               ^
              = help: write it as in `line-ending = "lf"`

            ferrocup.toml:7:16: error: `sort-imports` must be `true` or `false`, and this is a string
              |
            7 | sort-imports = "false"
              |                ^^^^^^^
              = help: write it as in `sort-imports = false`

            ferrocup.toml:8:14: error: `add-braces` must be `true` or `false`, and this is a whole number
              |
            8 | add-braces = 0
              |              ^
              = help: write it as in `add-braces = false`

            ferrocup.toml:9:14: error: `off-marker` must be a string, and this is a boolean
              |
            9 | off-marker = false
              |              ^^^^^
              = help: write it as in `off-marker = "@formatter:off"`

            ferrocup.toml:10:13: error: `on-marker` must be a string, and this is a list
               |
            10 | on-marker = ["on"]
               |             ^^^^^^
               = help: write it as in `on-marker = "@formatter:on"`
        "#]],
    );
}

#[test]
fn an_option_with_a_value_that_it_does_not_take() {
    check_with_required(
        "[formatter]\nindent-width = 0\nline-width = 0x3E9\nline-ending = \"LF\"\n",
        &expect![[r#"
            invalid-value, invalid-value, invalid-value

            ferrocup.toml:4:16: error: `indent-width` must be from 1 to 16, and this is `0`
              |
            4 | indent-width = 0
              |                ^
              = help: write it as in `indent-width = 2`

            ferrocup.toml:5:14: error: `line-width` must be from 1 to 1000, and this is `0x3E9`
              |
            5 | line-width = 0x3E9
              |              ^^^^^
              = help: write it as in `line-width = 100`

            ferrocup.toml:6:15: error: `line-ending` must be `"lf"`, `"crlf"` or `"cr"`, and this is `"LF"`
              |
            6 | line-ending = "LF"
              |               ^^^^
              = help: `"lf"` is a line feed, `"crlf"` a carriage return and a line feed, and `"cr"` a carriage return
        "#]],
    );
    check_with_required(
        "[formatter]\nindent-width = -99999999999999999999\nline-ending = \"\\r\\n\"\n",
        &expect![[r#"
            invalid-value, invalid-value

            ferrocup.toml:4:16: error: `indent-width` must be from 1 to 16, and this is `-99999999999999999999`
              |
            4 | indent-width = -99999999999999999999
              |                ^^^^^^^^^^^^^^^^^^^^^
              = help: write it as in `indent-width = 2`

            ferrocup.toml:5:15: error: `line-ending` must be `"lf"`, `"crlf"` or `"cr"`, and this is `"\u000D\u000A"`
              |
            5 | line-ending = "\r\n"
              |               ^^^^^^
              = help: `"lf"` is a line feed, `"crlf"` a carriage return and a line feed, and `"cr"` a carriage return
        "#]],
    );
}

#[test]
fn a_marker_that_no_comment_can_be() {
    check_with_required(
        "[formatter]\noff-marker = \"\"\non-marker = \" on\"\n",
        &expect![[r#"
            invalid-value, invalid-value

            ferrocup.toml:4:14: error: `off-marker` is empty
              |
            4 | off-marker = ""
              |              ^^
              = help: write the text of the comment, or remove the line for the default

            ferrocup.toml:5:13: error: `on-marker` is ` on`, which starts or ends with whitespace
              |
            5 | on-marker = " on"
              |             ^^^^^
              = help: remove it: the whitespace around the text of a comment does not count
        "#]],
    );
    check_with_required(
        "[formatter]\noff-marker = \"a\\nb\"\non-marker = \"/* on */\"\n",
        &expect![[r#"
            invalid-value, invalid-value

            ferrocup.toml:4:14: error: `off-marker` is `a<U+000A>b`, which holds a line break
              |
            4 | off-marker = "a\nb"
              |              ^^^^^^
              = help: leave it out, because a marker is a comment on one line

            ferrocup.toml:5:13: error: `on-marker` is `/* on */`, which holds `*/`
              |
            5 | on-marker = "/* on */"
              |             ^^^^^^^^^^
              = help: leave it out, because it ends a comment
        "#]],
    );
    // A marker that is wrong is not compared with the other, and its default is not either.
    check_with_required(
        "[formatter]\noff-marker = 3\non-marker = \"@formatter:off\"\n",
        &expect![[r#"
            wrong-type

            ferrocup.toml:4:14: error: `off-marker` must be a string, and this is a whole number
              |
            4 | off-marker = 3
              |              ^
              = help: write it as in `off-marker = "@formatter:off"`
        "#]],
    );
    check_with_required(
        "[formatter]\noff-marker = \"@formatter:on\"\non-marker = \"\"\n",
        &expect![[r#"
            invalid-value

            ferrocup.toml:5:13: error: `on-marker` is empty
              |
            5 | on-marker = ""
              |             ^^
              = help: write the text of the comment, or remove the line for the default
        "#]],
    );
    check_with_required(
        "[formatter]\noff-marker = \"*/\\n\"\non-marker = \"*/\\n\"\n",
        &expect![[r#"
            invalid-value, invalid-value, invalid-value, invalid-value, invalid-value, invalid-value

            ferrocup.toml:4:14: error: `off-marker` is `*/<U+000A>`, which holds `*/`
              |
            4 | off-marker = "*/\n"
              |              ^^^^^^
              = help: leave it out, because it ends a comment

            ferrocup.toml:4:14: error: `off-marker` is `*/<U+000A>`, which holds a line break
              |
            4 | off-marker = "*/\n"
              |              ^^^^^^
              = help: leave it out, because a marker is a comment on one line

            ferrocup.toml:4:14: error: `off-marker` is `*/<U+000A>`, which starts or ends with whitespace
              |
            4 | off-marker = "*/\n"
              |              ^^^^^^
              = help: remove it: the whitespace around the text of a comment does not count

            ferrocup.toml:5:13: error: `on-marker` is `*/<U+000A>`, which holds `*/`
              |
            5 | on-marker = "*/\n"
              |             ^^^^^^
              = help: leave it out, because it ends a comment

            ferrocup.toml:5:13: error: `on-marker` is `*/<U+000A>`, which holds a line break
              |
            5 | on-marker = "*/\n"
              |             ^^^^^^
              = help: leave it out, because a marker is a comment on one line

            ferrocup.toml:5:13: error: `on-marker` is `*/<U+000A>`, which starts or ends with whitespace
              |
            5 | on-marker = "*/\n"
              |             ^^^^^^
              = help: remove it: the whitespace around the text of a comment does not count
        "#]],
    );
}

#[test]
fn a_marker_with_an_escape_that_no_comment_can_hold() {
    check_with_required(
        "[formatter]\noff-marker = 'a\\u000ab'\non-marker = '*\\u002f'\n",
        &expect![[r#"
            invalid-value, invalid-value

            ferrocup.toml:4:14: error: `off-marker` is `a\u000ab`, which holds a Unicode escape for a line break
              |
            4 | off-marker = 'a\u000ab'
              |              ^^^^^^^^^^
              = help: leave it out, because a marker is a comment on one line

            ferrocup.toml:5:13: error: `on-marker` is `*\u002f`, which holds `*/`, written with a Unicode escape
              |
            5 | on-marker = '*\u002f'
              |             ^^^^^^^^^
              = help: leave it out, because it ends a comment
        "#]],
    );
}

#[test]
fn two_markers_that_are_the_same() {
    check_with_required(
        "[formatter]\non-marker = \"stop\"\noff-marker = \"stop\"\n",
        &expect![[r#"
            invalid-value

            ferrocup.toml:5:14: error: `off-marker` is `stop`, the same as `on-marker`
              |
            5 | off-marker = "stop"
              |              ^^^^^^
              = help: one turns formatting off and the other turns it on, so give each its own text
        "#]],
    );
    check_with_required(
        "[formatter]\noff-marker = \"stop\"\non-marker = \"stop\"\n",
        &expect![[r#"
            invalid-value

            ferrocup.toml:5:13: error: `on-marker` is `stop`, the same as `off-marker`
              |
            5 | on-marker = "stop"
              |             ^^^^^^
              = help: one turns formatting off and the other turns it on, so give each its own text
        "#]],
    );
    check_with_required(
        "[formatter]\noff-marker = \"@formatter:on\"\n",
        &expect![[r#"
            invalid-value

            ferrocup.toml:4:14: error: `off-marker` is `@formatter:on`, the same as the default of `on-marker`
              |
            4 | off-marker = "@formatter:on"
              |              ^^^^^^^^^^^^^^^
              = help: one turns formatting off and the other turns it on, so give each its own text
        "#]],
    );
}

#[test]
fn a_key_in_the_wrong_table() {
    check(
        "java-version = 17\n[linter]\nferrocup-version = \"VERSION\"\n[linter.formatter]\n",
        &expect![[r#"
            missing-key, unknown-key, unknown-key

            ferrocup.toml: error: `ferrocup-version` is missing
              = help: add it above the first table, such as `ferrocup-version = "VERSION"`

            ferrocup.toml:3:1: error: unknown key `ferrocup-version` in the table `linter`
              |
            3 | ferrocup-version = "VERSION"
              | ^^^^^^^^^^^^^^^^
              = help: write it above the first table

            ferrocup.toml:4:9: error: unknown key `formatter` in the table `linter`
              |
            4 | [linter.formatter]
              |         ^^^^^^^^^
              = help: it is a table of its own, which starts with `[formatter]`
        "#]],
    );
}

#[test]
fn a_value_of_the_wrong_type() {
    check(
        "java-version = \"17\"\ninclude = \"*.java\"\nexclude = [\"a\", 1.5, [\"b\"]]\n\
         ferrocup-version = 1\n",
        &expect![[r#"
            wrong-type, wrong-type, wrong-type, wrong-type, wrong-type

            ferrocup.toml:1:16: error: `java-version` must be a whole number, and this is a string
              |
            1 | java-version = "17"
              |                ^^^^
              = help: write it as in `java-version = 17`

            ferrocup.toml:2:11: error: `include` must be a list of strings, and this is a string
              |
            2 | include = "*.java"
              |           ^^^^^^^^
              = help: write it as in `include = ["*.java"]`

            ferrocup.toml:3:17: error: an entry of `exclude` must be a string, and this is a floating-point number
              |
            3 | exclude = ["a", 1.5, ["b"]]
              |                 ^^^
              = help: write it as in `exclude = ["src/generated/"]`

            ferrocup.toml:3:22: error: an entry of `exclude` must be a string, and this is a list
              |
            3 | exclude = ["a", 1.5, ["b"]]
              |                      ^^^^^
              = help: write it as in `exclude = ["src/generated/"]`

            ferrocup.toml:4:20: error: `ferrocup-version` must be a string, and this is a whole number
              |
            4 | ferrocup-version = 1
              |                    ^
              = help: write it as in `ferrocup-version = "VERSION"`
        "#]],
    );
    check(
        "ferrocup-version = \"VERSION\"\njava-version = 1.8\ninclude = true\nexclude = 07:30:00\n",
        &expect![[r#"
            wrong-type, wrong-type, wrong-type

            ferrocup.toml:2:16: error: `java-version` must be a whole number, and this is a floating-point number
              |
            2 | java-version = 1.8
              |                ^^^
              = help: write it as in `java-version = 17`

            ferrocup.toml:3:11: error: `include` must be a list of strings, and this is a boolean
              |
            3 | include = true
              |           ^^^^
              = help: write it as in `include = ["*.java"]`

            ferrocup.toml:4:11: error: `exclude` must be a list of strings, and this is a date or a time
              |
            4 | exclude = 07:30:00
              |           ^^^^^^^^
              = help: write it as in `exclude = ["src/generated/"]`
        "#]],
    );
}

#[test]
fn a_table_that_is_not_one() {
    check_with_required(
        "formatter = 1\n[[linter]]\n",
        &expect![[r#"
        wrong-type, wrong-type

        ferrocup.toml:3:13: error: `formatter` must be a table, and this is a whole number
          |
        3 | formatter = 1
          |             ^
          = help: write it as in `[formatter]`

        ferrocup.toml:4:1: error: `linter` must be a table, and this is a list
          |
        4 | [[linter]]
          | ^^^^^^^^^^
          = help: write it as in `[linter]`
    "#]],
    );
}

#[test]
fn a_java_version_that_is_not_supported() {
    for (written, expected) in [
        (
            "7",
            expect![[r#"
                unsupported-java-version

                ferrocup.toml:2:16: error: `java-version` is `7`, and Java 8 is the oldest version that Ferrocup reads
                  |
                2 | java-version = 7
                  |                ^
                  = help: the versions are 8 to 27, such as `java-version = 17`
            "#]],
        ),
        (
            "-99999999999999999999",
            expect![[r#"
                unsupported-java-version

                ferrocup.toml:2:16: error: `java-version` is `-99999999999999999999`, and Java 8 is the oldest version that Ferrocup reads
                  |
                2 | java-version = -99999999999999999999
                  |                ^^^^^^^^^^^^^^^^^^^^^
                  = help: the versions are 8 to 27, such as `java-version = 17`
            "#]],
        ),
        (
            "28",
            expect![[r#"
                unsupported-java-version

                ferrocup.toml:2:16: error: `java-version` is `28`, and Java 27 is the newest version that this Ferrocup knows
                  |
                2 | java-version = 28
                  |                ^^
                  = help: use a newer Ferrocup, or set a version it knows, such as `java-version = 27`
            "#]],
        ),
        // 17 and 256.
        (
            "273",
            expect![[r#"
            unsupported-java-version

            ferrocup.toml:2:16: error: `java-version` is `273`, and Java 27 is the newest version that this Ferrocup knows
              |
            2 | java-version = 273
              |                ^^^
              = help: use a newer Ferrocup, or set a version it knows, such as `java-version = 27`
        "#]],
        ),
        (
            "0xffff_ffff_ffff",
            expect![[r#"
                unsupported-java-version

                ferrocup.toml:2:16: error: `java-version` is `0xffff_ffff_ffff`, and Java 27 is the newest version that this Ferrocup knows
                  |
                2 | java-version = 0xffff_ffff_ffff
                  |                ^^^^^^^^^^^^^^^^
                  = help: use a newer Ferrocup, or set a version it knows, such as `java-version = 27`
            "#]],
        ),
    ] {
        check(
            &format!("ferrocup-version = \"VERSION\"\njava-version = {written}\n"),
            &expected,
        );
    }
}

#[test]
fn another_version_of_ferrocup_is_reported_alone() {
    check(
        "ferrocup-version = \"999.0.0\"\nunknown = 1\n",
        &expect![[r#"
            wrong-ferrocup-version

            ferrocup.toml:1:20: error: this file is for Ferrocup `999.0.0`, and this is Ferrocup VERSION
              |
            1 | ferrocup-version = "999.0.0"
              |                    ^^^^^^^^^
              = help: run Ferrocup `999.0.0`, or change the line to `ferrocup-version = "VERSION"`
        "#]],
    );
    check(
        "unknown = 1\n'ferrocup-version' = '999.0.0'\n",
        &expect![[r#"
            wrong-ferrocup-version

            ferrocup.toml:2:22: error: this file is for Ferrocup `999.0.0`, and this is Ferrocup VERSION
              |
            2 | 'ferrocup-version' = '999.0.0'
              |                      ^^^^^^^^^
              = help: run Ferrocup `999.0.0`, or change the line to `ferrocup-version = "VERSION"`
        "#]],
    );
}

#[test]
fn a_version_of_ferrocup_that_is_not_exact_is_reported_with_the_rest() {
    check(
        "ferrocup-version = \"0.3\"\nunknown = 1\n",
        &expect![[r#"
            missing-key, invalid-ferrocup-version, unknown-key

            ferrocup.toml: error: `java-version` is missing
              = help: add it above the first table, such as `java-version = 17`

            ferrocup.toml:1:20: error: `ferrocup-version` must be one exact version, and `0.3` is not one
              |
            1 | ferrocup-version = "0.3"
              |                    ^^^^^
              = help: write it as in `ferrocup-version = "VERSION"`

            ferrocup.toml:2:1: error: unknown key `unknown`
              |
            2 | unknown = 1
              | ^^^^^^^
              = help: the closest known key is `include`
        "#]],
    );
}

#[test]
fn a_version_of_ferrocup_that_another_reader_does_not_find() {
    check(
        "java-version = 17\nferrocup-version = 'VERSION'\n",
        &expect![[r#"
            misplaced-ferrocup-version

            ferrocup.toml:2:1: error: `ferrocup-version` is not written in the one form that every tool can read
              |
            2 | ferrocup-version = 'VERSION'
              | ^^^^^^^^^^^^^^^^
              = help: write it on a line of its own, as `ferrocup-version = "VERSION"`
        "#]],
    );
    // A line of the form that is after the key changes nothing.
    check(
        "java-version = 17\n\"ferrocup-version\" = \"VERSION\"\nexclude = [\"\"\"\n\
         ferrocup-version = \"999.0.0\"\n\"\"\"]\n",
        &expect![[r#"
            misplaced-ferrocup-version, invalid-pattern

            ferrocup.toml:2:1: error: `ferrocup-version` is not written in the one form that every tool can read
              |
            2 | "ferrocup-version" = "VERSION"
              | ^^^^^^^^^^^^^^^^^^
              = help: write it on a line of its own, as `ferrocup-version = "VERSION"`

            ferrocup.toml:3:12: error: the entry `ferrocup-version = "999.0.0"<U+000A>` of `exclude` holds a line break
              |
            3 | exclude = ["""
              |            ^^^
              = help: write each pattern as an entry of its own
        "#]],
    );
}

#[test]
fn a_version_of_ferrocup_after_a_line_that_another_reader_takes_for_it() {
    check(
        "java-version = 17\nexclude = [\"\"\"\nferrocup-version = \"999.0.0\"\n\"\"\"]\n\
         ferrocup-version = \"VERSION\"\n",
        &expect![[r#"
            invalid-pattern, misplaced-ferrocup-version

            ferrocup.toml:2:12: error: the entry `ferrocup-version = "999.0.0"<U+000A>` of `exclude` holds a line break
              |
            2 | exclude = ["""
              |            ^^^
              = help: write each pattern as an entry of its own

            ferrocup.toml:5:1: error: an editor's extension or a build tool reads line 3 in place of this `ferrocup-version`
              |
            5 | ferrocup-version = "VERSION"
              | ^^^^^^^^^^^^^^^^
              = help: make `ferrocup-version = "VERSION"` the first line of the file
        "#]],
    );
}

#[test]
fn several_mistakes_are_reported_in_one_reading() {
    check(
        "# A comment.\njava-version = 6\ninclud = [\"*.java\"]\nexclude = [1]\n\n\
         [formatter]\nindent = 2\n[linter]\njava-version = 17\n",
        &expect![[r#"
            missing-key, unsupported-java-version, unknown-key, wrong-type, unknown-key, unknown-key

            ferrocup.toml: error: `ferrocup-version` is missing
              = help: add it above the first table, such as `ferrocup-version = "VERSION"`

            ferrocup.toml:2:16: error: `java-version` is `6`, and Java 8 is the oldest version that Ferrocup reads
              |
            2 | java-version = 6
              |                ^
              = help: the versions are 8 to 27, such as `java-version = 17`

            ferrocup.toml:3:1: error: unknown key `includ`
              |
            3 | includ = ["*.java"]
              | ^^^^^^
              = help: the closest known key is `include`

            ferrocup.toml:4:12: error: an entry of `exclude` must be a string, and this is a whole number
              |
            4 | exclude = [1]
              |            ^
              = help: write it as in `exclude = ["src/generated/"]`

            ferrocup.toml:7:1: error: unknown key `indent` in the table `formatter`
              |
            7 | indent = 2
              | ^^^^^^
              = help: the closest known key is `indent-width`

            ferrocup.toml:9:1: error: unknown key `java-version` in the table `linter`
              |
            9 | java-version = 17
              | ^^^^^^^^^^^^
              = help: the file sets it where it belongs too, so remove it here
        "#]],
    );
}

#[test]
fn a_mistake_that_the_parser_reports_twice_is_reported_once() {
    check(
        "a = { b = 1 c = 2 }\n",
        &expect![[r#"
        invalid-toml, invalid-toml, invalid-toml, invalid-toml

        ferrocup.toml:1:11: error: this is not valid TOML: string values must be quoted, expected literal string
          |
        1 | a = { b = 1 c = 2 }
          |           ^^^

        ferrocup.toml:1:15: error: this is not valid TOML: extra assignment between key-value pairs, expected `,`
          |
        1 | a = { b = 1 c = 2 }
          |               ^

        ferrocup.toml:1:17: error: this is not valid TOML: missing comma between key-value pairs, expected `,`
          |
        1 | a = { b = 1 c = 2 }
          |                 ^

        ferrocup.toml:1:19: error: this is not valid TOML: invalid literal string, expected `'`
          |
        1 | a = { b = 1 c = 2 }
          |                   ^
    "#]],
    );
}

#[test]
fn a_key_in_the_wrong_table_that_is_also_in_the_right_one() {
    check_with_required(
        "[formatter]\n[linter]\njava-version = 17\nformatter = 1\n",
        &expect![[r#"
            unknown-key, unknown-key

            ferrocup.toml:5:1: error: unknown key `java-version` in the table `linter`
              |
            5 | java-version = 17
              | ^^^^^^^^^^^^
              = help: the file sets it where it belongs too, so remove it here

            ferrocup.toml:6:1: error: unknown key `formatter` in the table `linter`
              |
            6 | formatter = 1
              | ^^^^^^^^^
              = help: the file sets it where it belongs too, so remove it here
        "#]],
    );
}

#[test]
fn a_wrong_version_of_ferrocup_after_a_line_that_another_reader_takes_for_it() {
    for (value, expected) in [
        (
            "\"0.3\"",
            expect![[r#"
                invalid-pattern, misplaced-ferrocup-version, invalid-ferrocup-version

                ferrocup.toml:2:12: error: the entry `ferrocup-version = "999.0.0"<U+000A>` of `exclude` holds a line break
                  |
                2 | exclude = ["""
                  |            ^^^
                  = help: write each pattern as an entry of its own

                ferrocup.toml:5:1: error: an editor's extension or a build tool reads line 3 in place of this `ferrocup-version`
                  |
                5 | ferrocup-version = "0.3"
                  | ^^^^^^^^^^^^^^^^
                  = help: make `ferrocup-version = "VERSION"` the first line of the file

                ferrocup.toml:5:20: error: `ferrocup-version` must be one exact version, and `0.3` is not one
                  |
                5 | ferrocup-version = "0.3"
                  |                    ^^^^^
                  = help: write it as in `ferrocup-version = "VERSION"`
            "#]],
        ),
        (
            "3",
            expect![[r#"
                invalid-pattern, misplaced-ferrocup-version, wrong-type

                ferrocup.toml:2:12: error: the entry `ferrocup-version = "999.0.0"<U+000A>` of `exclude` holds a line break
                  |
                2 | exclude = ["""
                  |            ^^^
                  = help: write each pattern as an entry of its own

                ferrocup.toml:5:1: error: an editor's extension or a build tool reads line 3 in place of this `ferrocup-version`
                  |
                5 | ferrocup-version = 3
                  | ^^^^^^^^^^^^^^^^
                  = help: make `ferrocup-version = "VERSION"` the first line of the file

                ferrocup.toml:5:20: error: `ferrocup-version` must be a string, and this is a whole number
                  |
                5 | ferrocup-version = 3
                  |                    ^
                  = help: write it as in `ferrocup-version = "VERSION"`
            "#]],
        ),
    ] {
        check(
            &format!(
                "java-version = 17\nexclude = [\"\"\"\nferrocup-version = \"999.0.0\"\n\"\"\"]\n\
                 ferrocup-version = {value}\n"
            ),
            &expected,
        );
    }
}

#[test]
fn a_key_with_odd_characters() {
    check_with_required(
        "\"\" = 1\n\"a.b\" = 1\r\n\"é\\n`\u{202e}\" = 1\n",
        &expect![[r#"
            unknown-key, unknown-key, unknown-key

            ferrocup.toml:3:1: error: unknown key ``
              |
            3 | "" = 1
              | ^^
              = help: the closest known key is `linter`

            ferrocup.toml:4:1: error: unknown key `a.b`
              |
            4 | "a.b" = 1
              | ^^^^^
              = help: the closest known key is `linter`

            ferrocup.toml:5:1: error: unknown key `é<U+000A>`<U+202E>`
              |
            5 | "é\n`<U+202E>" = 1
              | ^^^^^^^^^^^^^^
              = help: the closest known key is `linter`
        "#]],
    );
}

#[test]
fn a_table_in_place_of_a_value() {
    check(
        "java-version.x = 1\nferrocup-version = {}\n[include]\n[[exclude]]\n",
        &expect![[r#"
            wrong-type, wrong-type, wrong-type, wrong-type

            ferrocup.toml:1:1: error: `java-version` must be a whole number, and this is a table
              |
            1 | java-version.x = 1
              | ^^^^^^^^^^^^
              = help: write it as in `java-version = 17`

            ferrocup.toml:2:20: error: `ferrocup-version` must be a string, and this is a table
              |
            2 | ferrocup-version = {}
              |                    ^^
              = help: write it as in `ferrocup-version = "VERSION"`

            ferrocup.toml:3:1: error: `include` must be a list of strings, and this is a table
              |
            3 | [include]
              | ^^^^^^^^^
              = help: write it as in `include = ["*.java"]`

            ferrocup.toml:4:1: error: an entry of `exclude` must be a string, and this is a table
              |
            4 | [[exclude]]
              | ^^^^^^^^^^^
              = help: write it as in `exclude = ["src/generated/"]`
        "#]],
    );
}

#[test]
fn a_pattern_that_matches_nothing() {
    check_with_required(
        r##"include = ["", "  ", "#a", "!", "/"]
exclude = ['a//b', 'src\', '[ab', '[[:letter:]]', '[/]', "a\nb", "c\r"]
"##,
        &expect![[r##"
            invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern

            ferrocup.toml:3:12: error: an entry of `include` is blank, so it matches nothing
              |
            3 | include = ["", "  ", "#a", "!", "/"]
              |            ^^
              = help: remove it

            ferrocup.toml:3:16: error: an entry of `include` is blank, so it matches nothing
              |
            3 | include = ["", "  ", "#a", "!", "/"]
              |                ^^^^
              = help: remove it

            ferrocup.toml:3:22: error: the entry `#a` of `include` can never match: it starts with `#`, which makes it a comment
              |
            3 | include = ["", "  ", "#a", "!", "/"]
              |                      ^^^^
              = help: for a name that starts with `#`, write a backslash first, as in `'\#name'`

            ferrocup.toml:3:28: error: the entry `!` of `include` can never match: it names nothing
              |
            3 | include = ["", "  ", "#a", "!", "/"]
              |                            ^^^
              = help: write a name, as in `/build/`

            ferrocup.toml:3:33: error: the entry `/` of `include` can never match: it names nothing
              |
            3 | include = ["", "  ", "#a", "!", "/"]
              |                                 ^^^
              = help: write a name, as in `/build/`

            ferrocup.toml:4:12: error: the entry `a//b` of `exclude` can never match: it has a `/` with no name beside it
              |
            4 | exclude = ['a//b', 'src\', '[ab', '[[:letter:]]', '[/]', "a\nb", "c\r"]
              |            ^^^^^^
              = help: write one `/` between two names

            ferrocup.toml:4:20: error: the entry `src\` of `exclude` can never match: its last name ends with a backslash
              |
            4 | exclude = ['a//b', 'src\', '[ab', '[[:letter:]]', '[/]', "a\nb", "c\r"]
              |                    ^^^^^^
              = help: a separator is `/`, as in `src/generated/`, and `'\\'` is a backslash in a name

            ferrocup.toml:4:28: error: the entry `[ab` of `exclude` can never match: it has a `[` that no `]` closes
              |
            4 | exclude = ['a//b', 'src\', '[ab', '[[:letter:]]', '[/]', "a\nb", "c\r"]
              |                            ^^^^^
              = help: close the set, as in `[ab]`, or write `'\['` for a bracket in a name

            ferrocup.toml:4:35: error: the entry `[[:letter:]]` of `exclude` can never match: `[:letter:]` is not a class of characters
              |
            4 | exclude = ['a//b', 'src\', '[ab', '[[:letter:]]', '[/]', "a\nb", "c\r"]
              |                                   ^^^^^^^^^^^^^^
              = help: the classes are `alnum`, `alpha`, `blank`, `cntrl`, `digit`, `graph`, `lower`, `print`, `punct`, `space`, `upper` and `xdigit`

            ferrocup.toml:4:51: error: the entry `[/]` of `exclude` can never match: `[/]` matches nothing, not even a `/`
              |
            4 | exclude = ['a//b', 'src\', '[ab', '[[:letter:]]', '[/]', "a\nb", "c\r"]
              |                                                   ^^^^^
              = help: write the `/` without brackets

            ferrocup.toml:4:58: error: the entry `a<U+000A>b` of `exclude` holds a line break
              |
            4 | exclude = ['a//b', 'src\', '[ab', '[[:letter:]]', '[/]', "a\nb", "c\r"]
              |                                                          ^^^^^^
              = help: write each pattern as an entry of its own

            ferrocup.toml:4:66: error: the entry `c<U+000D>` of `exclude` holds a line break
              |
            4 | exclude = ['a//b', 'src\', '[ab', '[[:letter:]]', '[/]', "a\nb", "c\r"]
              |                                                                  ^^^^^
              = help: write each pattern as an entry of its own
        "##]],
    );
}

#[test]
fn a_pattern_that_a_person_may_take_for_right() {
    check_with_required(
        r##"exclude = ['./src/gen/', '../a', 'src\/', '[]', 'a[b\]', "a\u0000"]
"##,
        &expect![[r#"
            invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern, invalid-pattern

            ferrocup.toml:3:12: error: the entry `./src/gen/` of `exclude` can never match: it has a name that is `.` or `..`
              |
            3 | exclude = ['./src/gen/', '../a', 'src\/', '[]', 'a[b\]', "a\u0000"]
              |            ^^^^^^^^^^^^
              = help: leave the `.` out, as in `/src/generated/`: a pattern starts at the folder of this file

            ferrocup.toml:3:26: error: the entry `../a` of `exclude` can never match: it has a name that is `.` or `..`
              |
            3 | exclude = ['./src/gen/', '../a', 'src\/', '[]', 'a[b\]', "a\u0000"]
              |                          ^^^^^^
              = help: leave the `.` out, as in `/src/generated/`: a pattern starts at the folder of this file

            ferrocup.toml:3:34: error: the entry `src\/` of `exclude` can never match: its last name ends with a backslash
              |
            3 | exclude = ['./src/gen/', '../a', 'src\/', '[]', 'a[b\]', "a\u0000"]
              |                                  ^^^^^^^
              = help: a separator is `/`, as in `src/generated/`, and `'\\'` is a backslash in a name

            ferrocup.toml:3:43: error: the entry `[]` of `exclude` can never match: it has a `[` that no `]` closes
              |
            3 | exclude = ['./src/gen/', '../a', 'src\/', '[]', 'a[b\]', "a\u0000"]
              |                                           ^^^^
              = help: close the set, as in `[ab]`, or write `'\['` for a bracket in a name

            ferrocup.toml:3:49: error: the entry `a[b\]` of `exclude` can never match: it has a `[` that no `]` closes
              |
            3 | exclude = ['./src/gen/', '../a', 'src\/', '[]', 'a[b\]', "a\u0000"]
              |                                                 ^^^^^^^
              = help: close the set, as in `[ab]`, or write `'\['` for a bracket in a name

            ferrocup.toml:3:58: error: the entry `a<U+0000>` of `exclude` can never match: it holds a zero byte
              |
            3 | exclude = ['./src/gen/', '../a', 'src\/', '[]', 'a[b\]', "a\u0000"]
              |                                                          ^^^^^^^^^
              = help: remove the zero byte
        "#]],
    );
}
