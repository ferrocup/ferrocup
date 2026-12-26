//! The built `ferr` with a reader that has already gone.
//!
//! It is the only test in this file, so that no other test starts a program while the pipe is open.
//! On some systems that program could be given the reading end, and the reader would not be gone.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::needless_raw_string_hashes,
    reason = "a test makes the file that `ferr` reads and starts it, and expect-test writes every snapshot with hashes"
)]

use std::path::Path;
use std::process::{Command, Stdio};
use std::{fs, io};

use expect_test::expect;
use ferrocup_config::FERROCUP_VERSION;

#[test]
fn a_reader_that_has_already_gone_is_reported() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("gone-reader");
    fs::create_dir_all(folder.join(".git")).unwrap();
    let settings = format!("ferrocup-version = \"{FERROCUP_VERSION}\"\njava-version = 21\n");
    fs::write(folder.join("ferrocup.toml"), settings).unwrap();
    check(&folder, &["--help"], 2);
    check(&folder, &["licenses"], 2);
    check(&folder, &["config", "A.java"], 3);
}

fn check(folder: &Path, arguments: &[&str], exit: i32) {
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);
    let output = Command::new(env!("CARGO_BIN_EXE_ferr"))
        .args(arguments)
        .current_dir(folder)
        // So that a color that should not be there is seen on every machine.
        .env_remove("NO_COLOR")
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(exit), "{arguments:?}");
    expect![[r#"
        error: Ferrocup could not write its output to standard output
          = note: the program reading it stopped before the end
    "#]]
    .assert_eq(&String::from_utf8(output.stderr).unwrap());
}
