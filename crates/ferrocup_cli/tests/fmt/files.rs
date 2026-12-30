//! Files and folders formatted in place.

use std::fs;

use expect_test::expect;

use crate::project::{CRLF, FORMATTED, NOT_FORMATTED, Project, toml};

/// A file with a syntax error.
const BROKEN: &str = "class A {\n  int a = 1\n}\n";

#[test]
fn a_folder_with_each_kind_of_file() {
    let project = Project::new(&[
        ("Formatted.java", FORMATTED),
        ("src/Crlf.java", CRLF),
        ("src/NotFormatted.java", NOT_FORMATTED),
        ("src/notes.txt", CRLF),
        ("build/A.java", NOT_FORMATTED),
        (".gitignore", "build/\n"),
    ]);
    project.check(
        &[],
        &expect![[r#"
            exit code: 0
            --- standard output
            --- standard error
            2 files written (1 only for line endings), 1 already formatted, 0 reported
            --- files
            .gitignore = "build/\n"
            Formatted.java = "class A {}\n"
            build/A.java = "\nclass A {}\n"
            src/Crlf.java = "class A {}\n"
            src/NotFormatted.java = "class A {}\n"
            src/notes.txt = "class A {}\r\n"
        "#]],
    );
    // A second run changes nothing.
    project.check(
        &["."],
        &expect![[r#"
            exit code: 0
            --- standard output
            --- standard error
            0 files written, 3 already formatted, 0 reported
            --- files
            .gitignore = "build/\n"
            Formatted.java = "class A {}\n"
            build/A.java = "\nclass A {}\n"
            src/Crlf.java = "class A {}\n"
            src/NotFormatted.java = "class A {}\n"
            src/notes.txt = "class A {}\r\n"
        "#]],
    );
}

#[test]
fn a_file_that_is_not_written_is_not_touched() {
    let files = [("A.java", FORMATTED), ("B.java", BROKEN), ("c.txt", CRLF)];
    let project = Project::new(&files);
    let modified = |path| {
        let metadata = fs::metadata(project.folder.join(path)).unwrap();
        metadata.modified().unwrap()
    };
    let before = files.map(|(path, _)| modified(path));
    let ran = project.run(&["A.java", "B.java", "c.txt"]);
    assert_eq!(ran.exit, 3);
    assert_eq!(files.map(|(path, _)| modified(path)), before);
}

#[test]
fn a_file_with_a_syntax_error_is_reported_and_the_others_are_written() {
    let project = Project::new(&[("A.java", BROKEN), ("B.java", NOT_FORMATTED)]);
    project.check(
        &[],
        &expect![[r#"
            exit code: 3
            --- standard output
            --- standard error
            A.java:2:12: error: expected `;`
              |
            2 |   int a = 1
              |            ^

            1 file written, 0 already formatted, 1 reported
            --- files
            A.java = "class A {\n  int a = 1\n}\n"
            B.java = "class A {}\n"
        "#]],
    );
}

#[test]
fn a_file_with_many_syntax_errors_shows_the_first() {
    for (errors, last) in [
        (100, "1 reported"),
        (101, "A.java: error: 1 more syntax error is not shown"),
        (250, "A.java: error: 150 more syntax errors are not shown"),
    ] {
        let text = format!("class A {{\n{}}}\n", "  int a = #;\n".repeat(errors));
        let ran = Project::new(&[("A.java", &text)]).run(&["A.java"]);
        assert_eq!(ran.exit, 3);
        assert_eq!(
            ran.stderr.matches(": error: ").count(),
            errors.min(100) + usize::from(errors > 100)
        );
        assert!(ran.stderr.contains(last), "{}", ran.stderr);
    }
}

#[test]
fn a_ferrocup_toml_with_very_many_problems_shows_the_first() {
    let project = Project::new(&[("A.java", "class A {}\n")]);
    project.file(
        "ferrocup.toml",
        toml(&format!("exclude = [{}]\n", "'', ".repeat(250))),
    );
    for args in [&["A.java"][..], &["--check", "A.java"]] {
        let ran = project.run(args);
        assert_eq!((ran.exit, ran.stdout.as_str()), (3, ""));
        assert_eq!(ran.stderr.matches(": error: ").count(), 101);
        let more = "\n\nferrocup.toml: error: 150 more problems are not shown\n\n";
        assert!(ran.stderr.contains(more), "{}", ran.stderr);
    }
}

#[test]
fn a_file_that_is_refused_as_text_is_reported() {
    let project = Project::new(&[("Mark.java", "\u{FEFF}class A {}\r\n")]);
    project.check(
        &["Mark.java"],
        &expect![[r#"
            exit code: 3
            --- standard output
            --- standard error
            Mark.java: error: this file starts with a byte-order mark
              = help: save it as UTF-8 without a byte-order mark

            0 files written, 0 already formatted, 1 reported
            --- files
            Mark.java = "\xef\xbb\xbfclass A {}\r\n"
        "#]],
    );
    project.file("Latin.java", b"class A {} // caf\xE9\r\n");
    project.check(
        &["Latin.java"],
        &expect![[r#"
            exit code: 3
            --- standard output
            --- standard error
            Latin.java: error: this file is not UTF-8: byte 18 of line 1 is not part of a character
              = help: save it as UTF-8

            0 files written, 0 already formatted, 1 reported
            --- files
            Latin.java = "class A {} // caf\xe9\r\n"
            Mark.java = "\xef\xbb\xbfclass A {}\r\n"
        "#]],
    );
}

#[test]
fn a_construct_that_is_newer_than_the_java_version_is_reported() {
    let project = Project::new(&[("A.java", "record A() {}\r\n")]);
    project.file("ferrocup.toml", toml("").replace("17", "11"));
    project.check(
        &[],
        &expect![[r#"
            exit code: 3
            --- standard output
            --- standard error
            A.java:1:1: error: a record needs Java 16
              |
            1 | record A() {}
              | ^^^^^^

            0 files written, 0 already formatted, 1 reported
            --- files
            A.java = "record A() {}\r\n"
        "#]],
    );
}

#[test]
fn the_line_ending_is_the_one_of_the_settings() {
    for (name, ending) in [("lf", "\n"), ("crlf", "\r\n"), ("cr", "\r")] {
        let project = Project::new(&[("A.java", "// a\nclass A {}\r\n// b\r")]);
        let options = format!("[formatter]\nline-ending = \"{name}\"\n");
        project.file("ferrocup.toml", toml(&options));
        let ran = project.run(&[]);
        assert_eq!((ran.exit, ran.stdout.as_str()), (0, ""));
        assert_eq!(
            ran.stderr,
            "1 file written (1 only for line endings), 0 already formatted, 0 reported\n"
        );
        assert_eq!(
            project.text("A.java"),
            ["// a", "class A {}", "// b", ""].join(ending)
        );
    }
}

#[test]
fn no_configuration() {
    let project = Project::without_settings();
    project.file("A.java", NOT_FORMATTED);
    project.file("notes.txt", "");
    project.check(&[], &expect![[r#"
        exit code: 3
        --- standard output
        --- standard error
        A.java: error: no `ferrocup.toml` is at or above this path
          = help: create one in the top folder of the project, with the lines `java-version = 17` and `ferrocup-version = "VERSION"`

        0 files written, 0 already formatted, 1 reported
        --- files
        A.java = "\nclass A {}\n"
        notes.txt = ""
    "#]]);
    // Nothing is said of a file that is not Java.
    project.check(
        &["notes.txt"],
        &expect![[r#"
            exit code: 0
            --- standard output
            --- standard error
            warning: there was nothing to format
              = help: run `ferr config <PATH>` to see what leaves a path out
            --- files
            A.java = "\nclass A {}\n"
            notes.txt = ""
        "#]],
    );
}

#[test]
fn a_configuration_with_an_error_stops_its_files_and_is_shown_once() {
    let project = Project::new(&[
        ("A.java", NOT_FORMATTED),
        ("bad/B.java", NOT_FORMATTED),
        ("bad/C.java", NOT_FORMATTED),
        ("bad/good/D.java", NOT_FORMATTED),
    ]);
    project.file("bad/ferrocup.toml", toml("exclud = []\n"));
    project.file("bad/good/ferrocup.toml", toml(""));
    project.check(
        &[],
        &expect![[r#"
            exit code: 3
            --- standard output
            --- standard error
            bad/ferrocup.toml:3:1: error: unknown key `exclud`
              |
            3 | exclud = []
              | ^^^^^^
              = help: the closest known key is `exclude`

            2 files written, 0 already formatted, 2 reported
            --- files
            A.java = "class A {}\n"
            bad/B.java = "\nclass A {}\n"
            bad/C.java = "\nclass A {}\n"
            bad/good/D.java = "class A {}\n"
        "#]],
    );
}

#[test]
fn a_configuration_that_cannot_be_read_is_shown_once() {
    let project = Project::new(&[
        ("A.java", NOT_FORMATTED),
        ("bad/B.java", NOT_FORMATTED),
        ("bad/notes.txt", ""),
        ("bad/ferrocup.toml/x", ""),
    ]);
    project.check(
        &[],
        &expect![[r#"
            exit code: 3
            --- standard output
            --- standard error
            bad/ferrocup.toml: error: cannot read this `ferrocup.toml`: it is not a file

            1 file written, 0 already formatted, 1 reported
            --- files
            A.java = "class A {}\n"
            bad/B.java = "\nclass A {}\n"
            bad/ferrocup.toml/x = ""
            bad/notes.txt = ""
        "#]],
    );
}

#[test]
fn a_path_that_cannot_be_used_and_one_that_can() {
    let project = Project::new(&[("A.java", NOT_FORMATTED)]);
    project.check(
        &["B.java", "A.java"],
        &expect![[r#"
            exit code: 3
            --- standard output
            --- standard error
            B.java: error: nothing is at this path

            1 file written, 0 already formatted, 1 reported
            --- files
            A.java = "class A {}\n"
        "#]],
    );
}

#[test]
fn a_file_is_formatted_once_however_often_it_is_named() {
    let project = Project::new(&[("src/A.java", NOT_FORMATTED)]);
    project.check(
        &["src", "src/A.java", "./src/../src/A.java", "."],
        &expect![[r#"
            exit code: 0
            --- standard output
            --- standard error
            1 file written, 0 already formatted, 0 reported
            --- files
            src/A.java = "class A {}\n"
        "#]],
    );
}

#[test]
fn an_ignored_file_is_left_out_by_a_walk_and_by_name_unless_an_option_says_otherwise() {
    let files = [("gen/A.java", NOT_FORMATTED), (".gitignore", "gen/\n")];
    let project = Project::new(&files);
    project.check(
        &["gen/A.java"],
        &expect![[r#"
            exit code: 0
            --- standard output
            --- standard error
            warning: there was nothing to format
              = help: run `ferr config <PATH>` to see what leaves a path out
            --- files
            .gitignore = "gen/\n"
            gen/A.java = "\nclass A {}\n"
        "#]],
    );
    for arguments in [&[][..], &["gen"]] {
        assert_eq!(project.run(arguments), project.run(&["gen/A.java"]));
    }
    assert_eq!(project.text("gen/A.java"), NOT_FORMATTED);
    for path in [&[][..], &["gen"], &["gen/A.java"]] {
        let project = Project::new(&files);
        let ran = project.run(&[&["--no-gitignore"], path].concat());
        assert_eq!(
            ran.stderr,
            "1 file written, 0 already formatted, 0 reported\n"
        );
        assert_eq!(project.text("gen/A.java"), FORMATTED);
    }
}

#[test]
fn the_configuration_leaves_files_out_even_without_gitignore() {
    let project = Project::new(&[("gen/A.java", NOT_FORMATTED)]);
    project.file("ferrocup.toml", toml("exclude = [\"/gen/\"]\n"));
    for path in [&[][..], &["gen"], &["gen/A.java"]] {
        let ran = project.run(&[&["--no-gitignore"], path].concat());
        assert_eq!(ran.exit, 0);
        assert!(
            ran.stderr
                .starts_with("warning: there was nothing to format")
        );
    }
    assert_eq!(project.text("gen/A.java"), NOT_FORMATTED);
}

#[test]
fn a_link_is_passed_over_by_a_walk_and_written_through_by_name() {
    let project = Project::new(&[("other/a.txt", NOT_FORMATTED), ("src/b.txt", "")]);
    project.link("src/A.java", "../other/a.txt");
    project.check(
        &["src"],
        &expect![[r#"
            exit code: 0
            --- standard output
            --- standard error
            warning: there was nothing to format
              = help: run `ferr config <PATH>` to see what leaves a path out
            --- files
            other/a.txt = "\nclass A {}\n"
            src/b.txt = ""
        "#]],
    );
    project.check(
        &["src/A.java"],
        &expect![[r#"
            exit code: 0
            --- standard output
            --- standard error
            1 file written, 0 already formatted, 0 reported
            --- files
            other/a.txt = "class A {}\n"
            src/b.txt = ""
        "#]],
    );
    assert!(project.folder.join("src/A.java").is_symlink());
}

#[test]
fn a_gitignore_that_is_a_link_is_a_warning() {
    let project = Project::new(&[("A.java", FORMATTED), ("ignored", "A.java\n")]);
    project.link(".gitignore", "ignored");
    project.check(
        &[],
        &expect![[r#"
            exit code: 0
            --- standard output
            --- standard error
            .gitignore: warning: this `.gitignore` is a symbolic link, so it is not read
              = note: Git does not read one that is a link either
              = help: put a file in its place

            0 files written, 1 already formatted, 0 reported
            --- files
            A.java = "class A {}\n"
            ignored = "A.java\n"
        "#]],
    );
}

/// A file that nobody may write. The superuser may, so there is then nothing to test.
#[test]
#[expect(
    clippy::print_stderr,
    reason = "whoever reads the output of the tests must see that one did nothing"
)]
fn a_file_that_cannot_be_written_is_reported_and_the_others_are_written() {
    let project = Project::new(&[("A.java", NOT_FORMATTED), ("B.java", NOT_FORMATTED)]);
    let path = project.folder.join("A.java");
    let before = fs::metadata(&path).unwrap().permissions();
    let mut read_only = before.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&path, read_only).unwrap();
    if project.run(&["A.java"]).exit == 0 {
        eprintln!("not tested: this user may write everything");
        return;
    }
    let expected = expect![[r#"
        exit code: 3
        --- standard output
        --- standard error
        A.java: error: cannot write this file: permission is denied
          = note: the file is as it was

        1 file written, 0 already formatted, 1 reported
        --- files
        A.java = "\nclass A {}\n"
        B.java = "class A {}\n"
    "#]];
    project.check(&[], &expected);
    // Windows removes no file that is read-only.
    fs::set_permissions(&path, before).unwrap();
}

/// A shell removes the folder that `ferr` runs in, because Windows removes no folder in use.
#[test]
#[cfg(unix)]
#[expect(
    clippy::needless_raw_string_hashes,
    reason = "expect-test writes every snapshot with hashes"
)]
fn a_current_folder_that_is_gone() {
    let project = Project::new(&[("A.java", NOT_FORMATTED), ("gone/x", "")]);
    fs::remove_file(project.folder.join("gone/x")).unwrap();
    let output = std::process::Command::new("sh")
        .args(["-c", "rmdir ../gone && exec \"$0\" fmt A.java"])
        .arg(env!("CARGO_BIN_EXE_ferr"))
        .current_dir(project.folder.join("gone"))
        .output()
        .unwrap();
    expect![[r#"
        exit code: 3
        --- standard output
        --- standard error
        error: cannot use the current folder: it is no longer there
          = help: write the path in full, or run `ferr` in another folder
    "#]]
    .assert_eq(&project.ran(output).to_string());
}
