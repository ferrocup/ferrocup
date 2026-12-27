//! The arguments of `ferr fmt`.

use std::fmt::Write;

use expect_test::{Expect, expect};

use crate::project::{FORMATTED, NOT_FORMATTED, Project};

#[test]
fn the_help() {
    let project = Project::new(&[("A.java", NOT_FORMATTED)]);
    project.check(&["--help"], &expect![[r#"
        exit code: 0
        --- standard output
        Formats Java files in place.

        Usage: ferr fmt [--check] [--no-gitignore] [--threads <N>] [PATH]...
               ferr fmt [--check] [--no-gitignore] [--threads <N>] --lines <FIRST>:<LAST> <FILE>
               ferr fmt [--check] [--no-gitignore] [--threads <N>] [--lines <FIRST>:<LAST>]
                        --stdin-filepath <PATH>

        Arguments:
          [PATH]...  Files, and folders to look for Java files in [default: the current folder]

        Options:
              --check         Write no file, and list each file that would change
              --lines <FIRST>:<LAST>
                              Format only these lines of one file, with the rest of each statement or
                              declaration that they touch. The first line of a file is 1
              --no-gitignore  Also format files that a `.gitignore` file ignores
              --threads <N>   Use this many threads, or as many as the system can run at once with `0`
                              [default: 0]
              --stdin-filepath <PATH>
                              Format the text of standard input, and write it to standard output. The path
                              says which settings apply, and nothing needs to be there
          -h, --help          Print this help
        --- standard error
        --- files
        A.java = "\nclass A {}\n"
    "#]]);
    assert_eq!(project.run(&["-h"]), project.run(&["--help"]));
}

/// Checks what each mistake is told, and that no file is touched.
#[track_caller]
fn check_mistakes(cases: &[&[&str]], expected: &Expect) {
    let project = Project::new(&[("A.java", NOT_FORMATTED)]);
    let mut shown = String::new();
    for arguments in cases {
        let ran = project.run(arguments);
        assert_eq!((ran.exit, ran.stdout.as_str()), (1, ""), "{arguments:?}");
        writeln!(shown, "{arguments:?}\n{}", ran.stderr.trim_end()).unwrap();
    }
    expected.assert_eq(&shown);
    assert_eq!(project.text("A.java"), NOT_FORMATTED);
}

#[test]
fn mistakes() {
    let cases: &[&[&str]] = &[
        &["--fast", "A.java"],
        &["A.java", "--fast"],
        &["A.java", "-"],
        &["A.java", ""],
        &["--"],
        &["A.java", "--help"],
        &["--help", "A.java"],
        &["--no-gitignore=yes"],
        &["--no-gitignore", "--no-gitignore"],
        &["--check=yes"],
        &["--check", "--check"],
        &["--threads"],
        &["--threads", "--help"],
        &["--threads", "many"],
        &["--threads="],
        &["--threads=-1"],
        &["--threads=+1"],
        &["--threads=1.5"],
        &["--threads", "1", "--threads", "1"],
    ];
    check_mistakes(
        cases,
        &expect![[r#"
        ["--fast", "A.java"]
        error: unknown option `--fast`
          = help: run `ferr fmt --help` to see the options
        ["A.java", "--fast"]
        error: unknown option `--fast`
          = help: run `ferr fmt --help` to see the options
        ["A.java", "-"]
        error: `-` is not a path
          = help: use `--stdin-filepath <PATH>` for standard input, or write `./-` for a file of that name
        ["A.java", ""]
        error: the path is empty
          = help: write `.` for the current folder
        ["--"]
        error: nothing follows `--`
          = help: remove the `--`
        ["A.java", "--help"]
        error: unexpected argument `--help`
          = help: run `ferr fmt --help` to see the options
        ["--help", "A.java"]
        error: unexpected argument `A.java`
          = help: run `ferr fmt --help` to see the options
        ["--no-gitignore=yes"]
        error: option `--no-gitignore` takes no value
          = help: run `ferr fmt --help` to see the options
        ["--no-gitignore", "--no-gitignore"]
        error: option `--no-gitignore` is given more than once
          = help: run `ferr fmt --help` to see the options
        ["--check=yes"]
        error: option `--check` takes no value
          = help: run `ferr fmt --help` to see the options
        ["--check", "--check"]
        error: option `--check` is given more than once
          = help: run `ferr fmt --help` to see the options
        ["--threads"]
        error: option `--threads` needs a value
          = help: run `ferr fmt --help` to see the options
        ["--threads", "--help"]
        error: option `--threads` takes a whole number, and this is `--help`
          = help: write `0`, or leave the option out, for as many as the system can run at once
        ["--threads", "many"]
        error: option `--threads` takes a whole number, and this is `many`
          = help: write `0`, or leave the option out, for as many as the system can run at once
        ["--threads="]
        error: option `--threads` takes a whole number, and this is ``
          = help: write `0`, or leave the option out, for as many as the system can run at once
        ["--threads=-1"]
        error: option `--threads` takes a whole number, and this is `-1`
          = help: write `0`, or leave the option out, for as many as the system can run at once
        ["--threads=+1"]
        error: option `--threads` takes a whole number, and this is `+1`
          = help: write `0`, or leave the option out, for as many as the system can run at once
        ["--threads=1.5"]
        error: option `--threads` takes a whole number, and this is `1.5`
          = help: write `0`, or leave the option out, for as many as the system can run at once
        ["--threads", "1", "--threads", "1"]
        error: option `--threads` is given more than once
          = help: run `ferr fmt --help` to see the options
    "#]],
    );
}

#[test]
fn mistakes_with_the_lines() {
    let cases: &[&[&str]] = &[
        &["--lines", "A.java"],
        &["--lines", "3", "A.java"],
        &["--lines", "0:3", "A.java"],
        &["--lines", ":3", "A.java"],
        &["--lines", "1:2:3", "A.java"],
        &["--lines", "+1:3", "A.java"],
        &["--lines", "4:3", "A.java"],
        &["--lines", "99999999999:99999999998", "A.java"],
        &["--lines", "1:99999999999999999999", "A.java"],
        &["--lines"],
        &["--lines", "1:1", "--lines", "2:2", "A.java"],
        &["--lines", "1:1"],
        &["--lines", "1:1", "A.java", "B.java"],
        &["--lines", "1:1", "."],
    ];
    check_mistakes(
        cases,
        &expect![[r#"
            ["--lines", "A.java"]
            error: option `--lines` takes two line numbers, and this is `A.java`
              = help: write the first line and the last, such as `3:10`, counted from 1
            ["--lines", "3", "A.java"]
            error: option `--lines` takes two line numbers, and this is `3`
              = help: write the first line and the last, such as `3:10`, counted from 1
            ["--lines", "0:3", "A.java"]
            error: option `--lines` takes two line numbers, and this is `0:3`
              = help: write the first line and the last, such as `3:10`, counted from 1
            ["--lines", ":3", "A.java"]
            error: option `--lines` takes two line numbers, and this is `:3`
              = help: write the first line and the last, such as `3:10`, counted from 1
            ["--lines", "1:2:3", "A.java"]
            error: option `--lines` takes two line numbers, and this is `1:2:3`
              = help: write the first line and the last, such as `3:10`, counted from 1
            ["--lines", "+1:3", "A.java"]
            error: option `--lines` takes two line numbers, and this is `+1:3`
              = help: write the first line and the last, such as `3:10`, counted from 1
            ["--lines", "4:3", "A.java"]
            error: option `--lines` takes the first line and then the last, and this is `4:3`
              = help: write the smaller number first
            ["--lines", "99999999999:99999999998", "A.java"]
            error: option `--lines` takes the first line and then the last, and this is `99999999999:99999999998`
              = help: write the smaller number first
            ["--lines", "1:99999999999999999999", "A.java"]
            error: option `--lines` takes two line numbers, and this is `1:99999999999999999999`
              = help: write the first line and the last, such as `3:10`, counted from 1
            ["--lines"]
            error: option `--lines` needs a value
              = help: run `ferr fmt --help` to see the options
            ["--lines", "1:1", "--lines", "2:2", "A.java"]
            error: option `--lines` is given more than once
              = help: run `ferr fmt --help` to see the options
            ["--lines", "1:1"]
            error: option `--lines` needs exactly one file
              = help: name one file and no folder, or use `--stdin-filepath <PATH>`
            ["--lines", "1:1", "A.java", "B.java"]
            error: option `--lines` needs exactly one file
              = help: name one file and no folder, or use `--stdin-filepath <PATH>`
            ["--lines", "1:1", "."]
            error: option `--lines` needs exactly one file
              = help: name one file and no folder, or use `--stdin-filepath <PATH>`
        "#]],
    );
}

#[test]
fn mistakes_with_the_path_of_standard_input() {
    let cases: &[&[&str]] = &[
        &["--stdin-filepath"],
        &["--stdin-filepath", ""],
        &["--stdin-filepath", "-"],
        &["--stdin-filepath", "A.java", "B.java"],
        &["B.java", "C.java", "--stdin-filepath", "A.java"],
        &["--stdin-filepath", "A.java", "-"],
        &["--stdin-filepath", "A.java", "--stdin-filepath", "A.java"],
    ];
    check_mistakes(
        cases,
        &expect![[r#"
            ["--stdin-filepath"]
            error: option `--stdin-filepath` needs a value
              = help: run `ferr fmt --help` to see the options
            ["--stdin-filepath", ""]
            error: the path is empty
              = help: write the path of the file that the text belongs to
            ["--stdin-filepath", "-"]
            error: `-` is not a path
              = help: use `--stdin-filepath <PATH>` for standard input, or write `./-` for a file of that name
            ["--stdin-filepath", "A.java", "B.java"]
            error: unexpected argument `B.java`
              = help: run `ferr fmt --help` to see the options
            ["B.java", "C.java", "--stdin-filepath", "A.java"]
            error: unexpected argument `B.java`
              = help: run `ferr fmt --help` to see the options
            ["--stdin-filepath", "A.java", "-"]
            error: unexpected argument `-`
              = help: run `ferr fmt --help` to see the options
            ["--stdin-filepath", "A.java", "--stdin-filepath", "A.java"]
            error: option `--stdin-filepath` is given more than once
              = help: run `ferr fmt --help` to see the options
        "#]],
    );
}

#[test]
fn the_number_of_threads() {
    for arguments in [
        &["--threads", "0"][..],
        &["--threads=1"],
        &["--threads", "007"],
        // More than there are files, and more than can be counted.
        &["--threads", "1000000"],
        &["--threads", "99999999999999999999999999"],
    ] {
        let project = Project::new(&[("A.java", NOT_FORMATTED), ("B.java", NOT_FORMATTED)]);
        let ran = project.run(arguments);
        assert_eq!((ran.exit, ran.stdout.as_str()), (0, ""), "{arguments:?}");
        assert_eq!(
            ran.stderr,
            "2 files written, 0 already formatted, 0 reported\n"
        );
        assert_eq!(project.text("A.java"), FORMATTED);
        assert_eq!(project.text("B.java"), FORMATTED);
    }
}

#[test]
fn a_path_after_a_double_dash_may_look_like_an_option() {
    let project = Project::new(&[("--threads", ""), ("--check.java", NOT_FORMATTED)]);
    project.check(
        &["--", "--check.java", "--threads"],
        &expect![[r#"
            exit code: 0
            --- standard output
            --- standard error
            1 file written, 0 already formatted, 0 reported
            --- files
            --check.java = "class A {}\n"
            --threads = ""
        "#]],
    );
}
