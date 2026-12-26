//! `ferr fmt --check`.

use std::fs;

use expect_test::expect;

use crate::project::{CRLF, FORMATTED, NOT_FORMATTED, Project};

const BROKEN: &str = "class A {\n  int a = 1\n}\n";

#[test]
fn each_file_that_would_change_is_listed_and_none_is_written() {
    let project = Project::new(&[
        ("Formatted.java", FORMATTED),
        ("src/Crlf.java", CRLF),
        ("src/NotFormatted.java", NOT_FORMATTED),
        ("src/notes.txt", CRLF),
        ("build/A.java", NOT_FORMATTED),
        (".gitignore", "build/\n"),
    ]);
    // A walk has no order, and one thread takes named paths in theirs.
    let named = ["src/Crlf.java", "src/NotFormatted.java", "."];
    project.check(
        &[&["--check", "--threads", "1"], &named[..]].concat(),
        &expect![[r#"
        exit code: 2
        --- standard output
        src/Crlf.java
        src/NotFormatted.java
        --- standard error
        2 files would change (1 only for line endings), 1 already formatted, 0 reported
        --- files
        .gitignore = "build/\n"
        Formatted.java = "class A {}\n"
        build/A.java = "\nclass A {}\n"
        src/Crlf.java = "class A {}\r\n"
        src/NotFormatted.java = "\nclass A {}\n"
        src/notes.txt = "class A {}\r\n"
    "#]],
    );
    let walked = project.run(&["--check"]).stdout;
    let mut walked: Vec<_> = walked.lines().collect();
    walked.sort_unstable();
    assert_eq!(walked, named[..2]);
}

#[test]
fn a_check_of_formatted_files_passes_and_so_does_one_after_a_run_that_writes() {
    let project = Project::new(&[("A.java", CRLF), ("B.java", NOT_FORMATTED)]);
    assert_eq!(project.run(&["--check"]).exit, 2);
    assert_eq!(project.run(&[]).exit, 0);
    project.check(
        &["--check"],
        &expect![[r#"
        exit code: 0
        --- standard output
        --- standard error
        0 files would change, 2 already formatted, 0 reported
        --- files
        A.java = "class A {}\n"
        B.java = "class A {}\n"
    "#]],
    );
}

#[test]
fn a_file_that_would_change_is_listed_beside_one_that_is_reported() {
    // The one that would change comes last, and the exit code is still that of the report.
    let project = Project::new(&[("A.java", BROKEN), ("B.java", NOT_FORMATTED)]);
    project.check(
        &["--check", "--threads", "1", "A.java", "B.java"],
        &expect![[r#"
        exit code: 3
        --- standard output
        B.java
        --- standard error
        A.java:2:12: error: expected `;`
          |
        2 |   int a = 1
          |            ^

        1 file would change, 0 already formatted, 1 reported
        --- files
        A.java = "class A {\n  int a = 1\n}\n"
        B.java = "\nclass A {}\n"
    "#]],
    );
}

#[test]
fn nothing_to_check() {
    let project = Project::new(&[("notes.txt", CRLF)]);
    project.check(
        &["--check"],
        &expect![[r#"
        exit code: 0
        --- standard output
        --- standard error
        warning: there was nothing to format
          = help: run `ferr config <PATH>` to see what leaves a path out
        --- files
        notes.txt = "class A {}\r\n"
    "#]],
    );
}

/// A check needs no permission to write.
#[test]
fn a_file_that_cannot_be_written_is_checked() {
    let project = Project::new(&[("A.java", NOT_FORMATTED)]);
    let path = project.folder.join("A.java");
    let before = fs::metadata(&path).unwrap().permissions();
    let mut read_only = before.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&path, read_only).unwrap();
    let ran = project.run(&["--check"]);
    assert_eq!((ran.exit, ran.stdout.as_str()), (2, "A.java\n"));
    // Windows removes no file that is read-only.
    fs::set_permissions(&path, before).unwrap();
}

/// A listed path is one line, whatever is in it, and has the form it has in a diagnostic.
#[test]
#[cfg(unix)]
fn a_path_with_a_line_ending_is_listed_on_one_line() {
    let project = Project::new(&[("a\nb.java", NOT_FORMATTED), ("a\nc.java", BROKEN)]);
    project.check(
        &["--check"],
        &expect![[r#"
        exit code: 3
        --- standard output
        a<U+000A>b.java
        --- standard error
        a<U+000A>c.java:2:12: error: expected `;`
          |
        2 |   int a = 1
          |            ^

        1 file would change, 0 already formatted, 1 reported
        --- files
        a
        b.java = "\nclass A {}\n"
        a
        c.java = "class A {\n  int a = 1\n}\n"
    "#]],
    );
}
