//! The fixed set of Java files that `docs/design/release.md` describes: a small project in
//! `tools/release-run/project`.
//!
//! The tests hold the set to what the design document asks of it, because a
//! set that lost a kind of file would show less, and nothing else would say so.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::version;

/// The repository.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");

/// Every file of the set by its path in it, with `/` between the names.
fn files() -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![(
        String::new(),
        Path::new(ROOT).join("tools/release-run/project"),
    )];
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

fn count(bytes: &[u8], part: &[u8]) -> usize {
    bytes
        .windows(part.len())
        .filter(|window| *window == part)
        .count()
}

/// `ferr` takes no `ferrocup.toml` of another version than its own, so the set moves with it.
#[test]
fn each_part_of_the_set_names_the_version_and_a_java_version_of_its_own() {
    let cargo_toml = fs::read_to_string(Path::new(ROOT).join("Cargo.toml")).unwrap();
    let version = version::of_workspace(&cargo_toml).unwrap();
    let mut java = Vec::new();
    for (path, bytes) in files() {
        let Some(folder) = path.strip_suffix("/ferrocup.toml") else {
            continue;
        };
        let text = String::from_utf8(bytes).unwrap();
        let line = |start: &str| text.lines().find_map(|line| line.strip_prefix(start));
        assert_eq!(
            line("ferrocup-version = "),
            Some(&*format!("\"{version}\"")),
            "the version in {path} is a copy of the one in Cargo.toml, and moves with it"
        );
        let number = line("java-version = ").unwrap().to_owned();
        assert_eq!(folder, format!("java-{number}"));
        java.push(number);
    }
    assert_eq!(java, ["17", "25", "8"]);
}

#[test]
fn the_set_holds_a_file_of_each_kind() {
    let files = files();
    let bytes = |path: &str| files[path].as_slice();
    let line_feeds = |path| count(bytes(path), b"\n");
    let carriage_returns = |path| count(bytes(path), b"\r");
    let both = |path| count(bytes(path), b"\r\n");

    // Each line ending, which Git must leave alone.
    let path = "java-8/CarriageReturn.java";
    assert!(carriage_returns(path) > 1 && line_feeds(path) == 0);
    let path = "java-8/CarriageReturnLineFeed.java";
    assert!(
        both(path) > 1 && both(path) == line_feeds(path) && both(path) == carriage_returns(path)
    );
    let path = "java-17/LineFeed.java";
    assert!(line_feeds(path) > 1 && carriage_returns(path) == 0);
    let settings = String::from_utf8(bytes("java-17/ferrocup.toml").to_vec()).unwrap();
    assert!(settings.contains("line-ending = \"crlf\""));

    // Characters of two, three and four bytes.
    let text = String::from_utf8(bytes("java-25/OutsideAscii.java").to_vec()).unwrap();
    for length in 2..=4 {
        assert!(text.chars().any(|character| character.len_utf8() == length));
    }

    // A documentation comment in each form.
    assert!(count(bytes("java-8/Inventory.java"), b"\n/**\n") > 0);
    assert!(count(bytes("java-25/shapes/Shapes.java"), b"\n/// ") > 1);

    // The file that is refused, the one with a syntax error, and the one that is left out.
    let marked = files
        .iter()
        .filter(|(_, bytes)| bytes.starts_with(b"\xef\xbb\xbf"));
    let marked: Vec<&String> = marked.map(|(path, _)| path).collect();
    assert_eq!(marked, ["java-25/ByteOrderMark.java"]);
    assert_eq!(count(bytes("java-25/SyntaxError.java"), b"( {"), 1);
    assert!(files.contains_key("java-25/Generated.java"));
    let ignored = String::from_utf8(bytes("java-25/.gitignore").to_vec()).unwrap();
    assert!(ignored.lines().any(|line| line == "/Generated.java"));
}
