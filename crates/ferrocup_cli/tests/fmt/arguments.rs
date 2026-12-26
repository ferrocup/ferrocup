//! The arguments of `ferr fmt`.

use std::fmt::Write;

use expect_test::expect;

use crate::project::{FORMATTED, NOT_FORMATTED, Project};

#[test]
fn the_help() {
    let project = Project::new(&[("A.java", NOT_FORMATTED)]);
    project.check(&["--help"], &expect![[r#"
        exit code: 0
        --- standard output
        Formats Java files in place.

        Usage: ferr fmt [--check] [--no-gitignore] [--threads <N>] [PATH]...

        Arguments:
          [PATH]...  Files, and folders to look for Java files in [default: the current folder]

        Options:
              --check         Write no file, and list each file that would change
              --no-gitignore  Also format files that a `.gitignore` file ignores
              --threads <N>   Use this many threads, or as many as the system can run at once with `0`
                              [default: 0]
          -h, --help          Print this help
        --- standard error
        --- files
        A.java = "\nclass A {}\n"
    "#]]);
    assert_eq!(project.run(&["-h"]), project.run(&["--help"]));
}

/// What each mistake is told. No file is touched.
#[test]
fn mistakes() {
    let project = Project::new(&[("A.java", NOT_FORMATTED)]);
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
    let mut shown = String::new();
    for arguments in cases {
        let ran = project.run(arguments);
        assert_eq!((ran.exit, ran.stdout.as_str()), (1, ""), "{arguments:?}");
        writeln!(shown, "{arguments:?}\n{}", ran.stderr.trim_end()).unwrap();
    }
    expect![[r#"
        ["--fast", "A.java"]
        error: unknown option `--fast`
          = help: run `ferr fmt --help` to see the options
        ["A.java", "--fast"]
        error: unknown option `--fast`
          = help: run `ferr fmt --help` to see the options
        ["A.java", "-"]
        error: `-` is not a path
          = help: write `./-` for a file of that name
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
    "#]]
    .assert_eq(&shown);
    assert_eq!(project.text("A.java"), NOT_FORMATTED);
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
