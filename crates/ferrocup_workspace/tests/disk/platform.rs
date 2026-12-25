//! What differs between platforms: a test for each row of the table in
//! `docs/design/workspace.md` that the disk has a part in. Each runs on every platform, and what it
//! expects may differ.

use std::fs;
use std::path::Path;

use ferrocup_config::{Kind, PathFacts, ReadFailure};
use ferrocup_workspace::{FilePath, PathError, ReadError, WalkErrorKind, Workspace, Written};

use crate::temp::{Temp, toml};

/// The paths of the files that a walk of the whole folder gives, as they are shown, in order.
#[track_caller]
fn walk(workspace: &Workspace, temp: &Temp) -> Vec<String> {
    let mut found: Vec<_> = workspace
        .walk(&[temp.path("")])
        .map(|found| workspace.shown(&found.unwrap().path))
        .collect();
    found.sort();
    found
}

fn is_excluded(facts: &PathFacts<'_>) -> bool {
    facts.left_out.by_configuration.is_some()
}

/// Reads the file at `path`, and writes `after` in its place.
#[track_caller]
fn read_and_write(workspace: &Workspace, path: &FilePath, before: &str, after: &str) {
    let text = workspace.read(path).unwrap();
    assert_eq!(text.as_str(), before);
    assert_eq!(workspace.write(path, &text, after), Ok(Written::Changed));
    assert_eq!(workspace.read(path).unwrap().as_str(), after);
}

#[test]
fn a_backslash_leads_into_a_folder_only_on_windows() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17) + "exclude = [\"/a/\"]\n");
    temp.file("a/A.java", "in a folder");
    if !cfg!(windows) {
        temp.file(r"a\A.java", "a name");
    }
    let workspace = temp.workspace();
    let path = workspace.path(Path::new(r"a\A.java")).unwrap();
    let text = workspace.read(&path).unwrap();
    let facts = workspace.facts(&path, Kind::File).unwrap();
    if cfg!(windows) {
        assert_eq!(text.as_str(), "in a folder");
        assert_eq!(workspace.shown(&path), "a/A.java");
        assert!(is_excluded(&facts));
        assert_eq!(walk(&workspace, &temp), [""; 0]);
    } else {
        assert_eq!(text.as_str(), "a name");
        assert_eq!(workspace.shown(&path), r"a\A.java");
        assert!(!is_excluded(&facts));
        assert_eq!(walk(&workspace, &temp), [r"a\A.java"]);
    }
}

#[test]
fn a_drive_is_one_drive_in_either_case_and_only_on_windows() {
    let temp = Temp::new();
    let file = temp.file("A.java", "");
    let workspace = temp.workspace();
    let full = file.as_path().to_str().unwrap();
    if cfg!(windows) {
        for full in [full.to_lowercase(), full.to_uppercase()] {
            let drive = full.get(..2).unwrap();
            let other = drive.to_owned() + file.as_path().to_str().unwrap().get(2..).unwrap();
            assert_eq!(workspace.path(Path::new(&other)), Ok(file.clone()));
        }
        assert_eq!(
            workspace.path(Path::new("C:A.java")),
            Err(PathError::DriveWithoutRoot)
        );
    } else {
        let file = temp.file("C:A.java", "a name");
        assert_eq!(workspace.path(Path::new("C:A.java")), Ok(file.clone()));
        assert_eq!(workspace.read(&file).unwrap().as_str(), "a name");
    }
}

/// `A`, what is not Unicode, and `.java`: a byte that is not UTF-8.
#[cfg(unix)]
fn not_unicode() -> std::ffi::OsString {
    std::os::unix::ffi::OsStringExt::from_vec(b"A\xFF.java".to_vec())
}

/// `A`, what is not Unicode, and `.java`: half of a surrogate pair.
#[cfg(windows)]
fn not_unicode() -> std::ffi::OsString {
    let units: Vec<u16> = "A"
        .encode_utf16()
        .chain([0xD800])
        .chain(".java".encode_utf16())
        .collect();
    std::os::windows::ffi::OsStringExt::from_wide(&units)
}

#[test]
fn a_name_that_is_not_unicode_is_opened_by_its_real_name() {
    let temp = Temp::new();
    temp.file(
        "ferrocup.toml",
        toml(17) + "exclude = [\"/b/A\u{FFFD}.java\"]\n",
    );
    temp.folder("a");
    temp.folder("b");
    let workspace = temp.workspace();
    let [path, excluded] = ["a", "b"].map(|folder| {
        let path = temp.path(folder).as_path().join(not_unicode());
        FilePath::new(&path, None).unwrap()
    });
    assert_eq!(workspace.shown(&path), "a/A\u{FFFD}.java");
    assert!(is_excluded(
        &workspace.facts(&excluded, Kind::File).unwrap()
    ));
    if fs::write(path.as_path(), "before").is_err() {
        // The disk of a Mac holds no such name, so there is no file to find.
        assert_eq!(std::env::consts::OS, "macos");
        assert!(matches!(workspace.read(&path), Err(ReadError::Failed(_))));
        return;
    }
    fs::write(excluded.as_path(), "").unwrap();
    let found: Vec<_> = workspace
        .walk(&[temp.path("")])
        .map(|found| found.unwrap().path)
        .collect();
    assert_eq!(found, std::slice::from_ref(&path));
    read_and_write(&workspace, &path, "before", "after");
}

#[test]
fn a_walk_compares_a_name_as_the_disk_gives_it() {
    let temp = Temp::new();
    let (composed, decomposed) = ("\u{E9}.java", "e\u{301}.java");
    temp.file(
        "a/ferrocup.toml",
        toml(17) + "exclude = [\"\u{E9}.java\"]\n",
    );
    temp.file(
        "b/ferrocup.toml",
        toml(17) + "exclude = [\"e\u{301}.java\"]\n",
    );
    for folder in ["a", "b"] {
        temp.file(&format!("{folder}/{decomposed}"), "");
    }
    let on_disk = |folder: &str| {
        let names = fs::read_dir(temp.path(folder).as_path()).unwrap();
        names
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .find(|name| name != "ferrocup.toml")
            .unwrap()
    };
    // A disk may store the name in the other way.
    let expected = if on_disk("a") == decomposed {
        format!("a/{decomposed}")
    } else {
        format!("b/{composed}")
    };
    assert_eq!(walk(&temp.workspace(), &temp), [expected]);
}

/// Makes `link` a link to a folder that needs no permission to be made: on Windows a junction.
fn link_to_folder(temp: &Temp, link: &str, target: &str) {
    if !cfg!(windows) {
        temp.link(link, target);
        return;
    }
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(temp.path(link).as_path())
        .arg(temp.path(target).as_path())
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
}

#[test]
fn a_link_to_a_folder_or_a_junction_is_a_link() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("a/A.java", "before");
    link_to_folder(&temp, "junction", "a");
    temp.link("link", "a");
    let workspace = temp.workspace();
    // A walk passes over both, and goes into one that is named.
    assert_eq!(walk(&workspace, &temp), ["a/A.java"]);
    for link in ["junction", "link"] {
        let found: Vec<_> = workspace
            .walk(&[temp.path(link)])
            .map(|found| workspace.shown(&found.unwrap().path))
            .collect();
        assert_eq!(found, [format!("{link}/A.java")]);
    }
    read_and_write(&workspace, &temp.path("junction/A.java"), "before", "after");
    assert_eq!(fs::read(temp.path("a/A.java").as_path()).unwrap(), b"after");
    // A `.gitignore` that is a junction is not read either.
    temp.folder("b");
    link_to_folder(&temp, "b/.gitignore", "a");
    let path = temp.path("b/B.java");
    assert!(workspace.facts(&path, Kind::File).is_ok());
    assert_eq!(workspace.take_warnings().len(), 1);
}

#[test]
fn a_path_of_more_than_260_characters_works() {
    let temp = Temp::new();
    let folder = ["a_name_of_forty_characters_that_is_long_"; 8].join("/");
    temp.file("ferrocup.toml", toml(8));
    temp.file(&format!("{folder}/ferrocup.toml"), toml(17));
    let path = temp.file(&format!("{folder}/A.java"), "before");
    assert!(path.as_path().as_os_str().len() > 300);
    let workspace = temp.workspace();
    assert_eq!(walk(&workspace, &temp), [format!("{folder}/A.java")]);
    let facts = workspace.facts(&path, Kind::File).unwrap();
    let version = facts.settings.unwrap().java_version().value().number();
    assert_eq!(version, 17);
    read_and_write(&workspace, &path, "before", "after");
}

/// On Windows a program can hold a file so that no other opens it. The tests of reading and of
/// writing have that. Here the file is open, and others are let in.
#[test]
fn a_file_that_is_open_elsewhere_is_read_and_written() {
    let temp = Temp::new();
    let path = temp.file("A.java", "before");
    let _open = fs::File::options()
        .read(true)
        .write(true)
        .open(path.as_path())
        .unwrap();
    read_and_write(&temp.workspace(), &path, "before", "after");
}

#[test]
fn line_endings_come_back_as_they_were() {
    let temp = Temp::new();
    let text = "a\nb\r\nc\rd\r\n\r\r\n\n";
    let path = temp.file("A.java", text);
    let workspace = temp.workspace();
    let read = workspace.read(&path).unwrap();
    assert_eq!(read.as_str(), text);
    assert_eq!(workspace.write(&path, &read, text), Ok(Written::Unchanged));
    let after = format!("{text}more\r\n");
    read_and_write(&workspace, &path, text, &after);
    assert_eq!(fs::read(path.as_path()).unwrap(), after.as_bytes());
}

#[test]
fn a_name_that_windows_keeps_is_no_file_there() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17) + "include = [\"NUL\"]\n");
    let workspace = temp.workspace();
    let path = temp.path("NUL");
    let first = |workspace: &Workspace| {
        let found = workspace.walk(std::slice::from_ref(&path)).next().unwrap();
        found.map(|found| found.path).map_err(|error| error.kind)
    };
    if cfg!(windows) {
        // Which failure it is differs by version.
        assert!(matches!(first(&workspace), Err(WalkErrorKind::Named(_))));
        assert!(matches!(workspace.read(&path), Err(ReadError::Failed(_))));
    } else {
        let nothing = WalkErrorKind::Named(ReadFailure::NotFound);
        assert_eq!(first(&workspace), Err(nothing));
        temp.file("NUL", "before");
        assert_eq!(first(&workspace), Ok(path.clone()));
        read_and_write(&workspace, &path, "before", "after");
    }
}
