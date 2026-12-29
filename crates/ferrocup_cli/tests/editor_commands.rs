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
    assert_eq!(lines, 4, "{SOURCE}");
    assert!(SOURCE.contains("export const THREADS = \"--threads\";"));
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
fn a_check_prints_a_line_for_each_file_and_a_run_writes_them() {
    let folder = folder("format");
    let check = line("check", &["fmt", "--check"]);
    let format = line("format", &["fmt"]);
    // What stands where a name says how the run goes: the code, and the lines on standard output.
    let run = |args: &[&str]| {
        // The extension names the project's folder, by its absolute path.
        let output = ferr(&folder, &[args, &[folder.to_str().unwrap()]].concat());
        let stdout = String::from_utf8(output.stdout).unwrap();
        let mut names = stdout.lines().map(str::to_owned).collect::<Vec<_>>();
        names.sort_unstable();
        // The last line that does not start with a space says how it went.
        let stderr = String::from_utf8(output.stderr).unwrap();
        let last = stderr
            .lines()
            .rfind(|line| !line.is_empty() && !line.starts_with(' '));
        assert!(last.is_some(), "{stderr}");
        (output.status.code(), names)
    };
    fs::write(folder.join("ferrocup.toml"), settings()).unwrap();
    assert_eq!(
        run(check),
        (Some(0), Vec::new()),
        "a folder with no Java file"
    );

    fs::create_dir(folder.join("a")).unwrap();
    fs::write(folder.join("a").join("X.java"), "class X{}").unwrap();
    fs::write(folder.join("Y.java"), "class Y{}").unwrap();
    let both = vec!["Y.java".to_owned(), "a/X.java".to_owned()];
    assert_eq!(run(check), (Some(2), both.clone()));
    // Any whole number is taken, so that 1 never means the number.
    for threads in ["0", "3", "99999999999999999999999"] {
        assert_eq!(
            run(&[check, &["--threads", threads]].concat()),
            (Some(2), both.clone())
        );
    }

    fs::write(folder.join("Z.java"), "class Z{").unwrap();
    assert_eq!(run(check), (Some(3), both), "one is reported");
    assert_eq!(
        run(&[format, &["--threads", "2"]].concat()),
        (Some(3), Vec::new())
    );
    assert_eq!(
        fs::read_to_string(folder.join("Y.java")).unwrap(),
        "class Y {}\n"
    );
    assert_eq!(
        fs::read_to_string(folder.join("Z.java")).unwrap(),
        "class Z{"
    );
    fs::remove_file(folder.join("Z.java")).unwrap();
    assert_eq!(run(check), (Some(0), Vec::new()));
    assert_eq!(run(format), (Some(0), Vec::new()));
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

/// The extension finds the `ferrocup.toml` that applies from the path as it is written. With no path
/// `ferr` starts from the current folder with its links resolved, where another one may apply.
#[cfg(unix)]
#[test]
fn a_project_that_is_reached_through_a_link_has_the_settings_of_the_path() {
    let folder = folder("link");
    let real = folder.join("real");
    let linked = folder.join("linked");
    fs::create_dir_all(real.join("project")).unwrap();
    fs::create_dir(&linked).unwrap();
    std::os::unix::fs::symlink(real.join("project"), linked.join("project")).unwrap();
    for (parent, width) in [(&real, 8), (&linked, 2)] {
        let text = format!("{}[formatter]\nindent-width = {width}\n", settings());
        fs::write(parent.join("ferrocup.toml"), text).unwrap();
    }
    let file = real.join("project").join("X.java");
    let written = "class X {\n  int a;\n}\n";
    fs::write(&file, "class X{int a;}").unwrap();

    let project = linked.join("project");
    let path = [project.to_str().unwrap()];
    let check = line("check", &["fmt", "--check"]);
    let format = line("format", &["fmt"]);
    let output = ferr(&project, &[check, &path].concat());
    assert_eq!(output.status.code(), Some(2));
    let output = ferr(&project, &[format, &path].concat());
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&file).unwrap(), written);
    let output = ferr(&project, &[check, &path].concat());
    assert_eq!(output.status.code(), Some(0));
    fs::remove_dir_all(folder).unwrap();
}
