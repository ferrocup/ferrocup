//! The number of threads changes nothing but the order of the reports.

use std::collections::BTreeSet;

use crate::project::{CRLF, FORMATTED, NOT_FORMATTED, Project, toml};

/// A project with many files of each kind of result, and with paths that lead to one file.
fn project() -> Project {
    let project = Project::new(&[
        (".gitignore", "ignored/\n"),
        ("ignored/A.java", NOT_FORMATTED),
        ("notes.txt", CRLF),
        ("other/Linked.txt", NOT_FORMATTED),
    ]);
    project.file("bad/ferrocup.toml", toml("exclud = []\n"));
    project.file("unreadable/ferrocup.toml/x", "");
    let crlf = toml("[formatter]\nline-ending = \"crlf\"\n");
    project.file("crlf/ferrocup.toml", crlf);
    let broken = "class A {\n  int a = #;\n  int b = 1\n}\n";
    for number in 0..40 {
        for folder in ["src", "src/deep/er", "bad", "unreadable", "crlf"] {
            project.file(&format!("{folder}/Formatted{number}.java"), FORMATTED);
            project.file(&format!("{folder}/Crlf{number}.java"), CRLF);
            project.file(&format!("{folder}/New{number}.java"), NOT_FORMATTED);
        }
        project.file(&format!("src/Broken{number}.java"), broken);
        project.file(&format!("src/Latin{number}.java"), b"// \xE9\r\n");
        project.link(&format!("src/Link{number}.java"), "../other/Linked.txt");
    }
    project
}

/// What a run gives, with its reports and the lines of standard output in no order.
fn ran(threads: &str, options: &[&str]) -> (i32, BTreeSet<String>, BTreeSet<String>, String) {
    let project = project();
    let mut arguments: Vec<_> = (0..40).map(|n| format!("src/Link{n}.java")).collect();
    arguments.extend([".", "no/such/File.java", "--threads", threads].map(str::to_owned));
    arguments.extend(options.iter().map(|&option| option.to_owned()));
    let ran = project.run(&arguments.iter().map(String::as_str).collect::<Vec<_>>());
    let pieces: Vec<_> = ran.stderr.split("\n\n").map(str::to_owned).collect();
    let lines: Vec<_> = ran.stdout.lines().map(str::to_owned).collect();
    // The two reports of one file stay together.
    for (piece, next) in pieces.iter().zip(pieces.iter().skip(1)) {
        if let Some((file, _)) = piece.split_once(":2:11: ") {
            assert!(next.starts_with(&format!("{file}:3:12: ")), "{piece}{next}");
        }
    }
    let count = (pieces.len(), lines.len());
    let (pieces, lines) = (BTreeSet::from_iter(pieces), BTreeSet::from_iter(lines));
    assert_eq!((pieces.len(), lines.len()), count, "one was written twice");
    (ran.exit, pieces, lines, project.files())
}

#[test]
fn every_number_of_threads_gives_the_same_files_reports_and_exit_code() {
    for options in [&[][..], &["--check"]] {
        let expected = ran("1", options);
        assert_eq!(expected.0, 3);
        // Two reports for the folders whose settings can't be used, one for the path where nothing is,
        // three for each two files in `src`, and the last line.
        assert_eq!(expected.1.len(), 2 + 1 + 40 * 3 + 1);
        for threads in ["1", "2", "3", "8", "64", "0"] {
            assert!(ran(threads, options) == expected, "{threads} {options:?}");
        }
    }
}
