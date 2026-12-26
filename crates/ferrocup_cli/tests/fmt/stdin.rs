//! `ferr fmt --stdin-filepath`.

use std::io::Write;
use std::process::{Output, Stdio};

use expect_test::{Expect, expect};

use crate::project::{CRLF, FORMATTED, NOT_FORMATTED, Project, toml};

/// Runs `ferr fmt` with `input` as its standard input.
pub(crate) fn run(project: &Project, arguments: &[&str], input: &[u8]) -> Output {
    let mut command = project.command(arguments);
    command.stdin(Stdio::piped());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut ferr = command.spawn().unwrap();
    // It reads everything before it writes anything. This end of the pipe is then closed.
    ferr.stdin.take().unwrap().write_all(input).unwrap();
    ferr.wait_with_output().unwrap()
}

/// Compares what a run gives, with standard output on one line, and that no file was touched.
#[track_caller]
fn check(project: &Project, arguments: &[&str], input: &[u8], expected: &Expect) {
    let files = project.files();
    let output = run(project, arguments, input);
    let stdout = output.stdout.escape_ascii().to_string();
    let ran = project.ran(Output {
        stdout: Vec::new(),
        ..output
    });
    expected.assert_eq(&format!(
        "exit code: {}\nstandard output: \"{stdout}\"\n--- standard error\n{}",
        ran.exit, ran.stderr
    ));
    assert_eq!(project.files(), files);
}

#[test]
fn the_text_is_written_as_formatted() {
    // Another text is at the path, and it is not read.
    let project = Project::new(&[("A.java", "not Java")]);
    let arguments = ["--stdin-filepath", "A.java"];
    let expected = expect![[r#"
        exit code: 0
        standard output: "class A {}\n"
        --- standard error
    "#]];
    check(&project, &arguments, NOT_FORMATTED.as_bytes(), &expected);
    for input in [FORMATTED, CRLF] {
        let output = run(&project, &arguments, input.as_bytes());
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(output.stdout, FORMATTED.as_bytes());
        assert_eq!(output.stderr, b"");
    }
}

#[test]
fn nothing_needs_to_be_at_the_path() {
    let project = Project::new(&[]);
    for path in ["A.java", "no/such/folder/A.java", "x/../A.java"] {
        let output = run(&project, &["--stdin-filepath", path], CRLF.as_bytes());
        assert_eq!(output.status.code(), Some(0), "{path}");
        assert_eq!(output.stdout, FORMATTED.as_bytes(), "{path}");
    }
}

/// Nothing between Ferrocup and the reader changes a line ending, on any platform.
#[test]
fn the_line_ending_is_the_one_of_the_settings_for_the_path() {
    let project = Project::new(&[]);
    for (name, ending) in [("lf", "\n"), ("crlf", "\r\n"), ("cr", "\r")] {
        let options = format!("[formatter]\nline-ending = \"{name}\"\n");
        project.file(&format!("{name}/ferrocup.toml"), toml(&options));
        let path = format!("{name}/A.java");
        let input = b"// a\nclass A {}\r\n// b\r";
        let output = run(&project, &["--stdin-filepath", &path], input);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            ["// a", "class A {}", "// b", ""].join(ending)
        );
    }
}

#[test]
fn a_text_whose_path_is_left_out_comes_back_as_it_was() {
    let project = Project::new(&[(".gitignore", "gen/\n")]);
    // It is no Java and not even UTF-8, and nothing looks at it.
    let input = b"\xEF\xBB\xBF\r\n\xFF\0 class";
    let arguments = ["--stdin-filepath", "gen/A.java"];
    check(
        &project,
        &arguments,
        input,
        &expect![[r#"
        exit code: 0
        standard output: "\xef\xbb\xbf\r\n\xff\x00 class"
        --- standard error
    "#]],
    );
    let not_java = run(&project, &["--stdin-filepath", "notes.txt"], input);
    assert_eq!(not_java, run(&project, &arguments, input));
    let arguments = ["--no-gitignore", "--stdin-filepath", "gen/A.java"];
    let output = run(&project, &arguments, CRLF.as_bytes());
    assert_eq!(output.stdout, FORMATTED.as_bytes());
}

#[test]
fn a_gitignore_that_is_a_link_is_a_warning_for_a_text_too() {
    let project = Project::new(&[("ignored", "A.java\n")]);
    project.link(".gitignore", "ignored");
    // The second is left out because it is no Java file.
    for path in ["A.java", "notes.txt"] {
        check(
            &project,
            &["--stdin-filepath", path],
            FORMATTED.as_bytes(),
            &expect![[r#"
                exit code: 0
                standard output: "class A {}\n"
                --- standard error
                .gitignore: warning: this `.gitignore` is a symbolic link, so it is not read
                  = note: Git does not read one that is a link either
                  = help: put a file in its place
            "#]],
        );
    }
}

#[test]
fn a_text_that_is_reported_gives_no_output() {
    let project = Project::new(&[]);
    let arguments = ["--stdin-filepath", "A.java"];
    let syntax_error = b"class A {\n  int a = 1\n}\n";
    check(
        &project,
        &arguments,
        syntax_error,
        &expect![[r#"
        exit code: 3
        standard output: ""
        --- standard error
        A.java:2:12: error: expected `;`
          |
        2 |   int a = 1
          |            ^
    "#]],
    );
    check(
        &project,
        &arguments,
        b"\xFF",
        &expect![[r#"
        exit code: 3
        standard output: ""
        --- standard error
        A.java: error: this file is not UTF-8: byte 1 of line 1 is not part of a character
          = help: save it as UTF-8
    "#]],
    );
    let without_settings = Project::without_settings();
    check(
        &without_settings,
        &arguments,
        b"",
        &expect![[r#"
        exit code: 3
        standard output: ""
        --- standard error
        A.java: error: no `ferrocup.toml` is at or above this path
          = help: create one in the top folder of the project, with the lines `java-version = 17` and `ferrocup-version = "VERSION"`
    "#]],
    );
    // A folder is there in place of the file, so nobody can say what applies.
    project.file("folder/ferrocup.toml/x", "");
    let in_folder = ["--stdin-filepath", "folder/A.java"];
    check(
        &project,
        &in_folder,
        b"",
        &expect![[r#"
        exit code: 3
        standard output: ""
        --- standard error
        folder/ferrocup.toml: error: cannot read this `ferrocup.toml`: it is not a file
    "#]],
    );
    project.file("ferrocup.toml", toml("exclud = []\n"));
    check(
        &project,
        &arguments,
        b"",
        &expect![[r#"
        exit code: 3
        standard output: ""
        --- standard error
        ferrocup.toml:3:1: error: unknown key `exclud`
          |
        3 | exclud = []
          | ^^^^^^
          = help: the closest known key is `exclude`
    "#]],
    );
}

#[test]
fn a_check_lists_the_path_and_writes_no_text() {
    let project = Project::new(&[(".gitignore", "gen/\n")]);
    let arguments = ["--check", "--stdin-filepath", "./src/A.java"];
    check(
        &project,
        &arguments,
        CRLF.as_bytes(),
        &expect![[r#"
        exit code: 2
        standard output: "src/A.java\n"
        --- standard error
    "#]],
    );
    check(
        &project,
        &arguments,
        FORMATTED.as_bytes(),
        &expect![[r#"
        exit code: 0
        standard output: ""
        --- standard error
    "#]],
    );
    let arguments = ["--stdin-filepath", "gen/A.java", "--check"];
    check(
        &project,
        &arguments,
        CRLF.as_bytes(),
        &expect![[r#"
        exit code: 0
        standard output: ""
        --- standard error
    "#]],
    );
}

#[test]
fn an_empty_text_and_a_large_one() {
    let project = Project::new(&[]);
    let arguments = ["--threads", "4", "--stdin-filepath=A.java"];
    let output = run(&project, &arguments, b"");
    assert_eq!((output.status.code(), output.stdout), (Some(0), Vec::new()));
    // More than a pipe holds.
    let lines = "// a line of a comment\r\n".repeat(100_000);
    let output = run(&project, &arguments, lines.as_bytes());
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout == lines.replace("\r\n", "\n").as_bytes());
}

/// The standard library gives an empty text for one that is not open, and no error.
#[test]
#[cfg(unix)]
fn standard_input_that_is_closed_is_an_empty_text() {
    let project = Project::new(&[]);
    let output = std::process::Command::new("sh")
        .args(["-c", "exec \"$0\" fmt --stdin-filepath A.java <&-"])
        .arg(env!("CARGO_BIN_EXE_ferr"))
        .current_dir(&project.folder)
        .output()
        .unwrap();
    assert_eq!((output.status.code(), output.stdout), (Some(0), Vec::new()));
}
