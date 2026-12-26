//! What `ferr` does when a stream fails, tested through the library with streams made here.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::needless_raw_string_hashes,
    reason = "output that is not UTF-8 fails the test, one test makes the files that `ferr` checks, and expect-test writes every snapshot with hashes"
)]

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Cursor, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use expect_test::{Expect, expect};
use ferrocup_cli::{Failures, Output, run};
use ferrocup_lsp::write_message;

/// A stream that fails each write, or only the flush, and counts what was tried.
struct Failing {
    kind: ErrorKind,
    only_the_flush: bool,
    writes: usize,
}

impl Failing {
    fn each_write(kind: ErrorKind) -> Self {
        Self {
            kind,
            only_the_flush: false,
            writes: 0,
        }
    }

    fn only_the_flush(kind: ErrorKind) -> Self {
        Self {
            only_the_flush: true,
            ..Self::each_write(kind)
        }
    }
}

impl Write for Failing {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        if self.only_the_flush {
            Ok(bytes.len())
        } else {
            Err(self.kind.into())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(self.kind.into())
    }
}

/// An input that nothing more comes from, and that does not end.
struct Waits;

impl Read for Waits {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        loop {
            thread::park();
        }
    }
}

/// Makes a project with these files, and gives its folder, which the test removes.
fn project(files: &[(&str, &str)]) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("streams-{}-{number}", std::process::id());
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::create_dir_all(folder.join(".git")).unwrap();
    let toml = format!(
        "java-version = 17\nferrocup-version = \"{}\"\n",
        env!("CARGO_PKG_VERSION")
    );
    fs::write(folder.join("ferrocup.toml"), toml).unwrap();
    for (name, text) in files {
        fs::write(folder.join(name), text).unwrap();
    }
    folder
}

/// Runs `ferr` with one argument, and gives its exit code.
fn ferr(argument: &str, stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    run(
        [OsString::from(argument)],
        io::empty(),
        &mut Output::new(stdout, stderr),
        &Failures::default(),
    )
    .number()
}

/// Runs `ferr` with a standard output that fails, and compares what is reported.
#[track_caller]
fn check(argument: &str, mut stdout: Failing, expected: &Expect) {
    let mut stderr = Vec::new();
    assert_eq!(ferr(argument, &mut stdout, &mut stderr), 2);
    // It stops at the failure, and does not try again.
    assert_eq!(stdout.writes, 1);
    expected.assert_eq(&String::from_utf8(stderr).unwrap());
}

#[test]
fn a_reader_that_has_gone_is_reported_with_a_note() {
    check(
        "--help",
        Failing::each_write(ErrorKind::BrokenPipe),
        &expect![[r#"
            error: Ferrocup could not write its output to standard output
              = note: the program reading it stopped before the end
        "#]],
    );
}

#[test]
fn an_output_that_is_full_is_reported_without_the_note() {
    // The notices are more than what is held back.
    for argument in ["--version", "licenses"] {
        check(
            argument,
            Failing::each_write(ErrorKind::StorageFull),
            &expect![[r#"
                error: Ferrocup could not write its output to standard output
            "#]],
        );
    }
}

#[test]
fn a_flush_that_fails_is_reported_as_a_write_is() {
    check(
        "--help",
        Failing::only_the_flush(ErrorKind::BrokenPipe),
        &expect![[r#"
            error: Ferrocup could not write its output to standard output
              = note: the program reading it stopped before the end
        "#]],
    );
    check(
        "--help",
        Failing::only_the_flush(ErrorKind::Other),
        &expect![[r#"
            error: Ferrocup could not write its output to standard output
        "#]],
    );
}

#[test]
fn a_report_that_could_not_be_written_changes_no_exit_code() {
    let mut stdout = Failing::each_write(ErrorKind::BrokenPipe);
    let mut stderr = Failing::each_write(ErrorKind::BrokenPipe);
    assert_eq!(ferr("--help", &mut stdout, &mut stderr), 2);
    assert_eq!((stdout.writes, stderr.writes), (1, 1));
}

#[test]
fn a_standard_error_that_fails_changes_no_exit_code() {
    let mut stderr = Failing::each_write(ErrorKind::BrokenPipe);
    assert_eq!(ferr("--fast", &mut Vec::new(), &mut stderr), 1);
    assert_eq!(stderr.writes, 1);
}

#[test]
fn a_standard_output_that_keeps_nothing_is_success() {
    let mut stderr = Vec::new();
    assert_eq!(ferr("--help", &mut io::sink(), &mut stderr), 0);
    assert_eq!(stderr, b"");
}

#[test]
fn the_help_of_a_command_that_cannot_be_written_has_the_code_of_the_command() {
    for (command, code) in [("config", 3), ("fmt", 4), ("lsp", 3)] {
        let mut stdout = Failing::each_write(ErrorKind::StorageFull);
        let mut stderr = Vec::new();
        let exit = run(
            [command.into(), "--help".into()],
            io::empty(),
            &mut Output::new(&mut stdout, &mut stderr),
            &Failures::default(),
        );
        assert_eq!(exit.number(), code);
        assert_eq!(
            String::from_utf8(stderr).unwrap(),
            "error: Ferrocup could not write its output to standard output\n"
        );
    }
}

#[test]
fn only_a_terminal_gets_color_and_only_when_no_color_does_not_turn_it_off() {
    let error = |on_a_terminal, no_color: Option<&str>| {
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let mut output = Output::new(&mut stdout, &mut stderr)
            .with_color(on_a_terminal, no_color.map(OsStr::new));
        assert_eq!(
            run(
                ["--fast".into()],
                io::empty(),
                &mut output,
                &Failures::default()
            )
            .number(),
            1
        );
        assert_eq!(stdout, b"");
        String::from_utf8(stderr).unwrap()
    };
    let plain = "error: unknown option `--fast`\n  = help: run `ferr --help` to see the options\n";
    let colored = format!(
        "\x1B[1;31merror\x1B[0m{}",
        plain.strip_prefix("error").unwrap()
    );
    for no_color in [None, Some("")] {
        assert_eq!(error(true, no_color), colored);
    }
    for no_color in ["1", "0", "false", " "] {
        assert_eq!(error(true, Some(no_color)), plain);
    }
    for no_color in [None, Some(""), Some("1")] {
        assert_eq!(error(false, no_color), plain);
    }
}

#[test]
fn a_result_has_no_color_on_a_terminal_either() {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let mut output = Output::new(&mut stdout, &mut stderr).with_color(true, None);
    assert_eq!(
        run(
            ["--help".into()],
            io::empty(),
            &mut output,
            &Failures::default()
        )
        .number(),
        0
    );
    assert!(!stdout.contains(&0x1B));
}

#[test]
fn a_check_whose_list_cannot_be_written_stops_and_says_so_once() {
    let text = "class A {}\r\n";
    let folder = project(&[("A.java", text), ("B.java", text), ("C.java", text)]);
    let mut stdout = Failing::each_write(ErrorKind::BrokenPipe);
    let mut stderr = Vec::new();
    let exit = run(
        ["fmt".into(), "--check".into(), folder.clone().into()],
        io::empty(),
        &mut Output::new(&mut stdout, &mut stderr),
        &Failures::default(),
    );
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!((exit.number(), stdout.writes), (4, 1));
    expect![[r#"
        error: Ferrocup could not write its output to standard output
          = note: the program reading it stopped before the end
    "#]]
    .assert_eq(&String::from_utf8(stderr).unwrap());
}

/// Runs `ferr fmt --stdin-filepath` for `name` in a project, and gives the exit code and the reports.
fn fmt_stdin(
    name: &str,
    stdin: impl Read + Send + 'static,
    stdout: &mut dyn Write,
) -> (u8, String) {
    let folder = project(&[]);
    let mut stderr = Vec::new();
    let path = folder.join(name).into_os_string();
    let exit = run(
        ["fmt".into(), "--stdin-filepath".into(), path],
        stdin,
        &mut Output::new(stdout, &mut stderr),
        &Failures::default(),
    );
    fs::remove_dir_all(&folder).unwrap();
    (exit.number(), String::from_utf8(stderr).unwrap())
}

#[test]
fn a_formatted_text_that_cannot_be_written_gives_the_code_of_output() {
    // The second is left out, and its text would come back as it is.
    for name in ["A.java", "notes.txt"] {
        let mut stdout = Failing::each_write(ErrorKind::StorageFull);
        let (exit, stderr) = fmt_stdin(name, &b"class A {}"[..], &mut stdout);
        assert_eq!((exit, stdout.writes), (4, 1), "{name}");
        assert_eq!(
            stderr,
            "error: Ferrocup could not write its output to standard output\n"
        );
    }
}

#[test]
fn standard_input_that_fails_after_a_part_of_the_text_gives_no_output() {
    struct Fails;
    impl Read for Fails {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(ErrorKind::Other.into())
        }
    }
    let mut stdout = Vec::new();
    let stdin = b"class A {}".chain(Fails);
    let (exit, stderr) = fmt_stdin("A.java", stdin, &mut stdout);
    assert_eq!((exit, stdout.as_slice()), (3, &b""[..]));
    assert_eq!(stderr, "error: Ferrocup could not read standard input\n");
}

#[test]
fn a_language_server_whose_editor_reads_no_more_says_so() {
    let mut input = Vec::new();
    write_message(&mut input, br#"{"id":1,"method":"initialize"}"#).unwrap();
    let mut stdout = Failing::each_write(ErrorKind::BrokenPipe);
    let mut stderr = Vec::new();
    // It would wait for more, so the end of the input is not why it stops.
    let input = Cursor::new(input).chain(Waits);
    let exit = run(
        ["lsp".into()],
        input,
        &mut Output::new(&mut stdout, &mut stderr),
        &Failures::default(),
    );
    assert_eq!((exit.number(), stdout.writes), (3, 1));
    assert_eq!(
        String::from_utf8(stderr).unwrap(),
        "error: a message to the editor could not be written\n"
    );
}

/// Only one handler can be registered in a process, so the second run finds that it can't.
#[test]
fn a_run_that_cannot_catch_an_interrupt_touches_no_file() {
    let old = "class A {}\r\n";
    let folder = project(&[("A.java", old)]);
    let file = folder.join("A.java");
    let fmt = || {
        let mut stderr = Vec::new();
        let exit = run(
            ["fmt".into(), folder.clone().into()],
            io::empty(),
            &mut Output::new(&mut io::sink(), &mut stderr),
            &Failures::default(),
        );
        (exit.number(), String::from_utf8(stderr).unwrap())
    };
    assert_eq!(fmt().0, 0);
    assert_eq!(fs::read_to_string(&file).unwrap(), "class A {}\n");
    fs::write(&file, old).unwrap();
    let (exit, stderr) = fmt();
    let held = fs::read_to_string(&file).unwrap();
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!((exit, held.as_str()), (3, old));
    expect![[r#"
        error: the system lets Ferrocup catch no interrupt, so nothing was done
          = note: an interrupt could then leave a file part written
    "#]]
    .assert_eq(&stderr);
}
