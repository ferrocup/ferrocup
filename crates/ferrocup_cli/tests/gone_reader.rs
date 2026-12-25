//! The built `ferr` with a reader that has already gone.
//!
//! It is the only test in this file, so that no other test starts a program while the pipe is open.
//! On some systems that program could be given the reading end, and the reader would not be gone.
#![expect(
    clippy::needless_raw_string_hashes,
    reason = "expect-test writes every snapshot with hashes"
)]

use std::io;
use std::process::{Command, Stdio};

use expect_test::expect;

#[test]
fn a_reader_that_has_already_gone_is_reported() {
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);
    let output = Command::new(env!("CARGO_BIN_EXE_ferr"))
        .arg("--help")
        // So that a color that should not be there is seen on every machine.
        .env_remove("NO_COLOR")
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    expect![[r#"
        error: Ferrocup could not write its output to standard output
          = note: the program reading it stopped before the end
    "#]]
    .assert_eq(&String::from_utf8(output.stderr).unwrap());
}
