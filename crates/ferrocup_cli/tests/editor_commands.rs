//! The command lines that the VS Code extension runs. One extension runs every version of `ferr` that
//! a project may name, so what these give is a contract, as the extension's design document says.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "tests start the binary and make the files that it reads"
)]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use ferrocup_config::FERROCUP_VERSION;
use toml::de::DeTable;

/// Where the extension has its command lines.
const SOURCE: &str = include_str!("../../../editors/vscode/src/command-lines.ts");

/// Checks that the extension runs `ferr` with these arguments under `name`, and gives them.
fn line(name: &str, args: &'static [&'static str]) -> &'static [&'static str] {
    let list = args
        .iter()
        .map(|arg| format!("\"{arg}\""))
        .collect::<Vec<_>>();
    let text = format!("  {name}: [{}],\n", list.join(", "));
    assert!(SOURCE.contains(&text), "{SOURCE}\nhas no line\n{text}");
    args
}

/// An empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("editor-commands-{name}-{}", std::process::id()));
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    // A `.gitignore` file above a repository is not read.
    fs::create_dir_all(folder.join(".git")).unwrap();
    folder
}

fn settings() -> String {
    format!("ferrocup-version = \"{FERROCUP_VERSION}\"\njava-version = 21\n")
}

fn ferr(folder: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ferr"))
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap()
}

#[test]
fn every_command_line_of_the_extension_is_held_here() {
    let lines = SOURCE.lines().filter(|line| line.contains(": [")).count();
    assert_eq!(lines, 2, "{SOURCE}");
}

#[test]
fn the_version_is_printed_after_the_name() {
    let folder = folder("version");
    let output = ferr(&folder, line("version", &["--version"]));
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        output.stdout,
        format!("ferr {FERROCUP_VERSION}\n").as_bytes()
    );
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_settings_for_an_absolute_path_are_printed_as_toml() {
    let folder = folder("settings");
    fs::write(folder.join("ferrocup.toml"), settings()).unwrap();
    // Nothing has to be at the path.
    let file = folder.join("src").join("X.java");
    let mut args = line("settings", &["config"]).to_vec();
    args.push(file.to_str().unwrap());
    let output = ferr(&folder, &args);
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.starts_with("# path = \"src/X.java\"\n"), "{text}");
    DeTable::parse(&text).unwrap();

    // The first line on standard error says what is wrong.
    fs::write(folder.join("ferrocup.toml"), "java-version = 21\n").unwrap();
    let output = ferr(&folder, &args);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"");
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.lines().next().unwrap().contains("error: "), "{text}");
    fs::remove_dir_all(folder).unwrap();
}
