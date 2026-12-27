//! The script that runs `ferr` on the fixed set of a release, `tools/release-run/run.sh`, with the
//! built `ferr`. It needs a POSIX shell, which on Windows is the one of Git Bash.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "a test starts the script and reads what it kept, and anything that fails there fails the test"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The files below a folder by their paths in it, with `/` between the names.
fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![(String::new(), folder.to_owned())];
    while let Some((shown, folder)) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path: PathBuf = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if path.is_dir() {
                folders.push((format!("{shown}{name}/"), path));
            } else {
                files.insert(format!("{shown}{name}"), fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// Runs the script on the set, below a folder whose `.gitignore` leaves out every Java file, and gives
/// what it kept.
fn run(name: &str, ferr: &str) -> BTreeMap<String, Vec<u8>> {
    let above = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("release-run-{name}-{}", std::process::id()));
    fs::create_dir(&above).unwrap();
    fs::write(above.join(".gitignore"), "*.java\n").unwrap();
    let folder = above.join("run");
    // The shell of Git Bash takes a path of Windows with `/` in it.
    let shown = folder.to_str().unwrap().replace('\\', "/");
    let output = Command::new("sh")
        .args(["tools/release-run/run.sh", ferr, &shown])
        .current_dir(ROOT)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(
        output.stdout.is_empty() && output.stderr.is_empty(),
        "{output:?}"
    );
    let kept = files(&folder);
    fs::remove_dir_all(above).unwrap();
    kept
}

#[test]
fn a_run_keeps_what_each_command_says_and_what_it_leaves() {
    let kept = run("built", &env!("CARGO_BIN_EXE_ferr").replace('\\', "/"));
    let text = |name: &str| str::from_utf8(&kept[name]).unwrap();
    let set = files(&Path::new(ROOT).join("tools/release-run/project"));

    let mut names: Vec<String> = [
        "version",
        "help",
        "licenses",
        "config",
        "config-left-out",
        "check",
        "format",
        "check-formatted",
    ]
    .map(str::to_owned)
    .to_vec();
    let java = |path: &&String| {
        Path::new(path)
            .extension()
            .is_some_and(|name| name == "java")
    };
    names.extend(set.keys().filter(java).map(|path| format!("alone/{path}")));
    let mut expected: Vec<String> = names
        .iter()
        .flat_map(|name| ["out", "err", "code"].map(|part| format!("{name}.{part}")))
        .chain(set.keys().map(|path| format!("files/{path}")))
        .collect();
    expected.sort_unstable();
    assert_eq!(kept.keys().cloned().collect::<Vec<_>>(), expected);

    for name in &names {
        let reported = ["SyntaxError", "ByteOrderMark"];
        let has_a_problem = reported.iter().any(|file| name.contains(file))
            || ["check", "format", "check-formatted"].contains(&&**name);
        let code = if has_a_problem { "3\n" } else { "0\n" };
        assert_eq!(text(&format!("{name}.code")), code, "{name}");
        assert_eq!(
            text(&format!("{name}.err")).is_empty(),
            !has_a_problem,
            "{name}"
        );
    }
    assert_eq!(
        text("version.out"),
        concat!("ferr ", env!("CARGO_PKG_VERSION"), "\n")
    );
    assert!(text("help.out").starts_with("Ferrocup formats and lints Java code.\n"));
    assert!(text("licenses.out").contains("\n--- LICENSE-APACHE\n"));
    assert!(text("config.out").contains("left-out = false"));
    assert!(text("config-left-out.out").contains("left-out = true"));

    // The run in place did what the files alone came to, and left the others as they were.
    for (path, before) in &set {
        let after = &kept[&format!("files/{path}")];
        match kept.get(&format!("alone/{path}.out")) {
            Some(alone) if kept[&format!("alone/{path}.code")] == b"0\n" => {
                assert_eq!(after, alone, "{path}");
            }
            _ => assert_eq!(after, before, "{path}"),
        }
    }
    let mut changed: Vec<&String> = set
        .iter()
        .filter(|(path, before)| kept[&format!("files/{path}")] != **before)
        .map(|(path, _)| path)
        .collect();
    changed.sort_unstable();
    let mut listed: Vec<&str> = text("check.out").lines().collect();
    listed.sort_unstable();
    assert_eq!(listed, changed);
    for (name, summary) in [
        (
            "check",
            "6 files would change, 1 already formatted, 2 reported",
        ),
        ("format", "6 files written, 1 already formatted, 2 reported"),
        (
            "check-formatted",
            "0 files would change, 7 already formatted, 2 reported",
        ),
    ] {
        assert_eq!(
            text(&format!("{name}.err")).lines().last(),
            Some(summary),
            "{name}"
        );
    }
    assert_ne!(
        kept["files/java-8/Inventory.java"],
        set["java-8/Inventory.java"]
    );
    assert_eq!(
        kept["files/java-25/Generated.java"],
        set["java-25/Generated.java"]
    );
    assert_eq!(text("check-formatted.out"), "");
}

/// Formatted files would show less of what `ferr` does, and with the same results everywhere.
#[test]
fn each_file_alone_is_one_that_no_command_has_formatted() {
    let script = include_str!("../../../tools/release-run/run.sh");
    let alone = script.find("record \"alone/$file\" ").unwrap();
    assert!(alone < script.find("\nrecord format fmt ").unwrap());
}

/// It is for whoever compares the runs to say that something is wrong.
#[test]
fn a_program_that_fails_is_kept_and_does_not_stop_the_run() {
    let kept = run("missing", "tools/release-run/there-is-no-ferr");
    // Shells do not agree on the code of a program that is not there.
    assert_ne!(kept["version.code"], b"0\n");
    assert_ne!(kept["check-formatted.code"], b"0\n");
}

/// Without its folder the path of `ferr` is not known, and the script would run another program.
#[test]
fn a_run_does_not_start_when_the_folder_of_the_program_is_not_there() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("release-run-no-folder-{}", std::process::id()));
    let output = Command::new("sh")
        .args(["tools/release-run/run.sh", "./no/such/ferr"])
        .arg(folder.to_str().unwrap().replace('\\', "/"))
        .current_dir(ROOT)
        .output()
        .unwrap();
    let made = folder.exists();
    if made {
        fs::remove_dir_all(&folder).unwrap();
    }
    assert!(!output.status.success() && !made, "{output:?}");
}
