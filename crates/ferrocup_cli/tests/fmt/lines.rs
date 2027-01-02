//! `ferr fmt --lines`.

use expect_test::expect;

use crate::project::{NOT_FORMATTED, Project};
use crate::stdin;

/// Three fields and a method, none of them formatted, on lines 2 to 6.
const TEXT: &str = "class  A {\n int  a ;\n int  b ;\n void  c( ) {\n  d( ) ;\n }\n}\n";

#[test]
fn only_what_the_lines_touch_is_formatted() {
    let project = Project::new(&[("A.java", TEXT)]);
    project.check(
        &["--lines", "3:4", "A.java"],
        &expect![[r#"
        exit code: 0
        --- standard output
        --- standard error
        1 file written, 0 already formatted, 0 reported
        --- files
        A.java = "class  A {\n int  a ;\n  int b;\n\n  void c() {\n  d( ) ;\n }\n}\n"
    "#]],
    );
    // It is formatted already, and the rest is not.
    project.check(
        &["A.java", "--lines=3:3"],
        &expect![[r#"
        exit code: 0
        --- standard output
        --- standard error
        0 files written, 1 already formatted, 0 reported
        --- files
        A.java = "class  A {\n int  a ;\n  int b;\n\n  void c() {\n  d( ) ;\n }\n}\n"
    "#]],
    );
    project.check(
        &["--lines", "1:99999999999", "./A.java"],
        &expect![[r#"
        exit code: 0
        --- standard output
        --- standard error
        1 file written, 0 already formatted, 0 reported
        --- files
        A.java = "class A {\n  int a;\n  int b;\n\n  void c() {\n    d();\n  }\n}\n"
    "#]],
    );
}

/// From Java 23 on, `///` lines are a documentation comment.
const SETTINGS: &str = "ferrocup-version = \"0.0.2\"\njava-version = 23\n";

/// The lines of a `///` comment are one, and go with what they document. An import that only such a comment
/// uses stays, whether the lines have the comment or not.
#[test]
fn lines_of_a_markdown_comment_format_what_it_documents() {
    let text = "import  a.B ;\nimport  a.C ;\nclass  A  {\n int  a ;\n /// b\n /// [B]\n int  c ;\n int  d ;\n}\n";
    for (lines, result) in [
        (
            "6:6",
            "import  a.B ;\nimport  a.C ;\nclass  A  {\n int  a ;\n\n  /// b [B]\n  int c;\n\n int  d ;\n}\n",
        ),
        (
            "1:1",
            "import a.B;\n\nclass  A  {\n int  a ;\n /// b\n /// [B]\n int  c ;\n int  d ;\n}\n",
        ),
        (
            "8:8",
            "import  a.B ;\nimport  a.C ;\nclass  A  {\n int  a ;\n /// b\n /// [B]\n int  c ;\n\n  int d;\n}\n",
        ),
    ] {
        let project = Project::new(&[("A.java", text), ("ferrocup.toml", SETTINGS)]);
        assert_eq!(project.run(&["--lines", lines, "A.java"]).exit, 0);
        assert_eq!(project.text("A.java"), result, "{lines}");
    }
}

#[test]
fn a_check_lists_the_file_when_the_lines_would_change() {
    let project = Project::new(&[("A.java", TEXT)]);
    project.check(
        &["--check", "--lines", "5:5", "A.java"],
        &expect![[r#"
        exit code: 2
        --- standard output
        A.java
        --- standard error
        1 file would change, 0 already formatted, 0 reported
        --- files
        A.java = "class  A {\n int  a ;\n int  b ;\n void  c( ) {\n  d( ) ;\n }\n}\n"
    "#]],
    );
    // The brace alone, whose line is right.
    project.check(
        &["--check", "--lines", "7:7", "A.java"],
        &expect![[r#"
        exit code: 0
        --- standard output
        --- standard error
        0 files would change, 1 already formatted, 0 reported
        --- files
        A.java = "class  A {\n int  a ;\n int  b ;\n void  c( ) {\n  d( ) ;\n }\n}\n"
    "#]],
    );
}

#[test]
fn lines_past_the_end_format_nothing_and_are_a_warning() {
    let project = Project::new(&[("A.java", NOT_FORMATTED)]);
    project.check(
        &["--lines", "4:9", "A.java"],
        &expect![[r#"
        exit code: 0
        --- standard output
        --- standard error
        A.java: warning: line 4 is past the end of this file, so nothing was formatted
          = note: its last line is 3

        0 files written, 1 already formatted, 0 reported
        --- files
        A.java = "\nclass A {}\n"
    "#]],
    );
    project.check(
        &["--check", "--lines", "4:4", "A.java"],
        &expect![[r#"
        exit code: 0
        --- standard output
        --- standard error
        A.java: warning: line 4 is past the end of this file, so nothing was formatted
          = note: its last line is 3

        0 files would change, 1 already formatted, 0 reported
        --- files
        A.java = "\nclass A {}\n"
    "#]],
    );
    // No number is too large for that.
    project.check(
        &[
            "--lines",
            "99999999999999999999:99999999999999999999",
            "A.java",
        ],
        &expect![[r#"
        exit code: 0
        --- standard output
        --- standard error
        A.java: warning: line 99999999999999999999 is past the end of this file, so nothing was formatted
          = note: its last line is 3

        0 files written, 1 already formatted, 0 reported
        --- files
        A.java = "\nclass A {}\n"
    "#]],
    );
    // The empty line after the last line ending is one that a message can name.
    project.check(
        &["--lines", "3:3", "A.java"],
        &expect![[r#"
        exit code: 0
        --- standard output
        --- standard error
        0 files written, 1 already formatted, 0 reported
        --- files
        A.java = "\nclass A {}\n"
    "#]],
    );
    let arguments = ["--lines", "4:9", "--stdin-filepath", "A.java"];
    let ran = project.ran(stdin::run(&project, &arguments, NOT_FORMATTED.as_bytes()));
    expect![[r"
        exit code: 0
        --- standard output

        class A {}
        --- standard error
        A.java: warning: line 4 is past the end of this file, so nothing was formatted
          = note: its last line is 3
    "]]
    .assert_eq(&ran.to_string());
}

#[test]
fn a_syntax_error_anywhere_stops_the_lines_too() {
    let project = Project::new(&[("A.java", "class A {\n int  a ;\n int  b\n}\n")]);
    for lines in ["2:2", "9:9"] {
        project.check(
            &["--lines", lines, "A.java"],
            &expect![[r#"
            exit code: 3
            --- standard output
            --- standard error
            A.java:3:8: error: expected `;`
              |
            3 |  int  b
              |        ^

            0 files written, 0 already formatted, 1 reported
            --- files
            A.java = "class A {\n int  a ;\n int  b\n}\n"
        "#]],
        );
    }
}

#[test]
fn a_file_that_is_left_out_or_is_not_there_is_what_it_is_without_lines() {
    let project = Project::new(&[("A.java", TEXT), (".gitignore", "A.java\n")]);
    for path in ["A.java", "B.java"] {
        let with_lines = project.run(&["--lines", "2:2", path]);
        assert_eq!(with_lines, project.run(&[path]), "{path}");
    }
    let ran = project.run(&["--no-gitignore", "--lines", "2:2", "A.java"]);
    assert_eq!((ran.exit, ran.stdout.as_str()), (0, ""));
    assert_eq!(
        project.text("A.java"),
        TEXT.replace(" int  a ;", "  int a;")
    );
}

#[test]
fn the_lines_of_standard_input() {
    let project = Project::new(&[]);
    // Each line ending is one, and the settings say which is written.
    let input = "class  A {\r int  a ;\r\n int  b ;\n}";
    let arguments = ["--lines", "3:3", "--stdin-filepath", "A.java"];
    let output = stdin::run(&project, &arguments, input.as_bytes());
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "class  A {\r int  a ;\n  int b;\n}"
    );
    let arguments = ["--check", "--lines", "3:3", "--stdin-filepath", "A.java"];
    let ran = project.ran(stdin::run(&project, &arguments, input.as_bytes()));
    assert_eq!((ran.exit, ran.stdout.as_str()), (2, "A.java\n"));
}
