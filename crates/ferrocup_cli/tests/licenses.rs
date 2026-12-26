//! `ferr licenses`, run as a person runs it.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::needless_raw_string_hashes,
    reason = "a test starts the binary, a file or a binary that can't be read or run fails the test, and expect-test writes every snapshot with hashes"
)]

use std::env::consts::{ARCH, OS};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use expect_test::{Expect, expect};

/// Runs `ferr licenses` in `folder`, and gives its exit code and what it wrote to each stream.
fn licenses(folder: &Path, arguments: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ferr"))
        .arg("licenses")
        .args(arguments)
        .current_dir(folder)
        .env_remove("NO_COLOR")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        output.status.code().unwrap(),
        text(output.stdout),
        text(output.stderr),
    )
}

#[track_caller]
fn check(arguments: &[&str], expected: &Expect) {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (exit, stdout, stderr) = licenses(package, arguments);
    expected.assert_eq(&format!(
        "exit code: {exit}\n--- standard output\n{stdout}--- standard error\n{stderr}"
    ));
}

/// The target of this build, from what the compiler says of it.
fn target() -> String {
    let (vendor, system) = match OS {
        "macos" => ("apple", "darwin"),
        "windows" => ("pc", "windows-msvc"),
        _ if cfg!(target_env = "musl") => ("unknown", "linux-musl"),
        _ => ("unknown", "linux-gnu"),
    };
    format!("{ARCH}-{vendor}-{system}")
}

#[test]
fn it_prints_the_two_licenses_and_then_the_list_of_its_own_target() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();
    let target = target();
    let expected = [
        "Ferrocup\nlicense: MIT OR Apache-2.0, at your choice\n\n\n--- LICENSE-MIT\n",
        &read("LICENSE-MIT"),
        "\n--- LICENSE-APACHE\n",
        &read("LICENSE-APACHE"),
        "\n\n",
        &read(&format!("crates/ferrocup_cli/notices/{target}.txt")),
    ]
    .concat();
    assert!(expected.contains(&format!("\nNotices for ferr on {target}\n")));
    let printed = licenses(&root, &[]);
    assert!(printed == (0, expected, String::new()), "{printed:?}");
    // It is the same from any folder.
    assert_eq!(
        licenses(Path::new(env!("CARGO_TARGET_TMPDIR")), &[]),
        printed
    );
}

#[test]
fn help() {
    check(
        &["--help"],
        &expect![[r#"
        exit code: 0
        --- standard output
        Prints the licenses Ferrocup is offered under, and the license notices of the other projects that
        this build of `ferr` is built from.

        Usage: ferr licenses

        Options:
          -h, --help  Print this help
        --- standard error
    "#]],
    );
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(licenses(package, &["-h"]), licenses(package, &["--help"]));
}

#[test]
fn any_other_argument_is_a_mistake() {
    check(
        &["x"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: unexpected argument `x`
          = help: run `ferr licenses --help` to see the options
    "#]],
    );
    check(
        &["--json"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: unknown option `--json`
          = help: run `ferr licenses --help` to see the options
    "#]],
    );
    check(
        &["--help", "x"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: unexpected argument `x`
          = help: run `ferr licenses --help` to see the options
    "#]],
    );
    check(
        &["--"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: nothing follows `--`
          = help: remove the `--`
    "#]],
    );
    check(
        &["--help=x"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: option `--help` takes no value
          = help: run `ferr licenses --help` to see the options
    "#]],
    );
    // After a `--` it is not the option.
    check(
        &["--", "--help"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: unexpected argument `--help`
          = help: run `ferr licenses --help` to see the options
    "#]],
    );
}
