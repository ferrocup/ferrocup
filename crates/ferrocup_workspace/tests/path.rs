//! Paths as text. Nothing here touches the file system but the test of the current folder.
#![expect(
    clippy::unwrap_used,
    reason = "a helper that can't build its input fails the test"
)]

use std::path::{Path, PathBuf};

use ferrocup_config::TextPath;
use ferrocup_workspace::{FilePath, PathError, current_folder};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::select;
use proptest::test_runner::Config;

/// The top of the file system, as each platform writes it.
const TOP: &str = if cfg!(windows) { r"C:\" } else { "/" };

/// The path of `names`, which have a `/` between them, from the top down.
fn at(names: &str) -> FilePath {
    let path = names
        .split('/')
        .filter(|name| !name.is_empty())
        .fold(PathBuf::from(TOP), |path, name| path.join(name));
    FilePath::new(&path, None).unwrap()
}

#[track_caller]
fn check(given: &str, current: &str, expected: &str) {
    let path = FilePath::new(Path::new(given), Some(&at(current))).unwrap();
    assert_eq!(path, at(expected), "{given} from {current}");
}

#[test]
fn a_relative_path_starts_from_the_current_folder() {
    check("a", "work", "work/a");
    check("a/b.java", "work/one", "work/one/a/b.java");
    check(".", "work", "work");
    check("a//b/", "work", "work/a/b");
    check("ünï/日本.java", "é", "é/ünï/日本.java");
}

#[test]
fn a_full_path_does_not() {
    let given = at("other/a");
    assert_eq!(FilePath::new(given.as_path(), Some(&at("work"))), Ok(given));
}

#[test]
fn dots_are_removed_as_text() {
    check("./a/./b/../c", "work", "work/a/c");
    check("..", "work/one", "work");
    check("../two/a", "work/one", "work/two/a");
    check("a/...", "work", "work/a/...");
}

#[test]
fn no_path_goes_above_the_top() {
    check("../../../a", "work", "a");
    check("..", "", "");
}

#[test]
fn a_backslash_separates_names_only_on_windows() {
    let path = FilePath::new(Path::new(r"a\b"), Some(&at("work"))).unwrap();
    let names = path.matched();
    assert_eq!(
        names.as_str(),
        if cfg!(windows) {
            "work/a/b"
        } else {
            r"work/a\b"
        }
    );
}

#[test]
fn a_text_that_is_no_path_is_refused() {
    let current = at("work");
    assert_eq!(
        FilePath::new(Path::new(""), Some(&current)),
        Err(PathError::Empty)
    );
    for given in ["a", ".", ".."] {
        assert_eq!(
            FilePath::new(Path::new(given), None),
            Err(PathError::Relative),
            "{given}"
        );
    }
}

#[test]
fn a_path_is_shown_from_the_current_folder_when_it_is_in_it() {
    let current = at("work/one");
    let shown = |path: &str| at(path).shown(Some(&current));
    assert_eq!(shown("work/one/src/A.java"), "src/A.java");
    assert_eq!(shown("work/one"), ".");
    let top = TOP.replace('\\', "/");
    assert_eq!(shown("work/two/A.java"), format!("{top}work/two/A.java"));
    assert_eq!(shown("work"), format!("{top}work"));
    // The text of its name starts the same, and it is beside the folder.
    assert_eq!(shown("work/ones/A.java"), format!("{top}work/ones/A.java"));
}

#[test]
fn with_no_current_folder_a_path_is_shown_in_full() {
    let top = TOP.replace('\\', "/");
    assert_eq!(at("a/B.java").shown(None), format!("{top}a/B.java"));
    assert_eq!(at("").shown(None), top);
}

#[test]
fn a_path_is_matched_by_its_names() {
    assert_eq!(at("a/b c/D.java").matched().as_str(), "a/b c/D.java");
    assert_eq!(at("").matched(), TextPath::TOP);
}

#[test]
fn a_folder_is_found_again_from_its_matched_form() {
    let path = at("a/b/a/C.java");
    let find = |folder: &str| path.at_or_above(&TextPath::new(folder).unwrap());
    assert_eq!(find(""), Some(at("")));
    assert_eq!(find("a"), Some(at("a")));
    assert_eq!(find("a/b/a"), Some(at("a/b/a")));
    assert_eq!(find("a/b/a/C.java"), Some(path.clone()));
    for folder in ["b", "a/c", "a/b/a/C.java/d"] {
        assert_eq!(find(folder), None, "{folder}");
    }
}

#[cfg(unix)]
#[test]
fn a_name_that_is_not_unicode_is_shown_with_a_replacement_and_keeps_its_bytes() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let name = OsStr::from_bytes(b"a\xFFb");
    check_not_unicode(name);
}

#[cfg(windows)]
#[test]
fn a_name_that_is_not_unicode_is_shown_with_a_replacement_and_keeps_its_bytes() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    let name = OsString::from_wide(&[0x61, 0xD800, 0x62]);
    check_not_unicode(&name);
}

fn check_not_unicode(name: &std::ffi::OsStr) {
    let folder = at("work");
    let path = FilePath::new(Path::new(name), Some(&folder)).unwrap();
    assert_eq!(path.as_path().file_name(), Some(name));
    assert_eq!(path.shown(Some(&folder)), "a\u{FFFD}b");
    assert_eq!(path.matched().as_str(), "work/a\u{FFFD}b");
    assert_eq!(path.at_or_above(&path.matched()), Some(path.clone()));
}

#[cfg(windows)]
#[test]
fn a_drive_has_one_spelling_and_needs_a_root() {
    let new = |given: &str| FilePath::new(Path::new(given), Some(&at("work")));
    assert_eq!(new(r"c:\a/b"), Ok(at("a/b")));
    assert_eq!(new(r"\a"), Ok(at("a")));
    assert_eq!(new(r"c:\a").unwrap().shown(None), "C:/a");
    assert_eq!(
        new(r"\\server\share\a").unwrap().shown(None),
        "//server/share/a"
    );
    for given in ["C:", "C:src", r"d:src\A.java", "C:.."] {
        assert_eq!(new(given), Err(PathError::DriveWithoutRoot), "{given}");
    }
}

#[cfg(windows)]
#[test]
fn a_name_that_looks_like_a_drive_stays_a_name() {
    // Only the start of a path names a drive. Further on, the system decides what such a name is.
    let new = |given: &str| FilePath::new(Path::new(given), Some(&at("work"))).unwrap();
    for (given, expected) in [
        (r".\D:x", r"C:\work\D:x"),
        (r"a\D:", r"C:\work\a\D:"),
        (r"a\D:\..\b", r"C:\work\a\b"),
        (r"C:\a\D:\x\A.java", r"C:\a\D:\x\A.java"),
        (r"\a\c:x", r"C:\a\c:x"),
    ] {
        let path = new(given);
        assert_eq!(path.as_path().as_os_str(), expected, "{given}");
        assert!(path.as_path().is_absolute(), "{given}");
    }
    assert_eq!(new(r"a\D:x").matched().as_str(), "work/a/D:x");
}

/// What is shown can be given to `ferr` again, and names the same path. No drive is anywhere but on Windows.
#[test]
fn a_shown_path_that_starts_with_a_name_like_a_drive_names_none() {
    let current = at("work");
    let dot = if cfg!(windows) { "./" } else { "" };
    for (given, expected) in [
        ("./D:x", format!("{dot}D:x")),
        ("./D:x/A.java", format!("{dot}D:x/A.java")),
        ("./D:", format!("{dot}D:")),
        ("./D:/A.java", format!("{dot}D:/A.java")),
        ("a/D:x", "a/D:x".to_owned()),
        ("./ab:x", "ab:x".to_owned()),
    ] {
        let path = FilePath::new(Path::new(given), Some(&current)).unwrap();
        let shown = path.shown(Some(&current));
        assert_eq!(shown, expected, "{given}");
        assert_eq!(FilePath::new(Path::new(&shown), Some(&current)), Ok(path));
    }
}

#[test]
fn the_current_folder_is_a_full_path() {
    // Cargo runs a test in the folder of its package.
    let folder = current_folder().unwrap();
    assert!(folder.as_path().is_absolute());
    assert_eq!(folder.as_path(), Path::new(env!("CARGO_MANIFEST_DIR")));
}

proptest! {
    #![proptest_config(Config { failure_persistence: None, ..Config::default() })]

    /// However a path is written, its form is made of names, and is the same when it is made again.
    #[test]
    fn every_path_has_one_form(
        given in vec(select(vec!['a', 'b', '.', '/', '\\', 'é', ' ']), 1..12),
        current in vec(select(vec!["a", "b", "ab"]), 0..4),
    ) {
        let given: String = given.into_iter().collect();
        let current = at(&current.join("/"));
        let path = FilePath::new(Path::new(&given), Some(&current)).unwrap();
        prop_assert!(path.as_path().is_absolute());
        prop_assert_eq!(FilePath::new(path.as_path(), None), Ok(path.clone()));
        prop_assert_eq!(path.at_or_above(&path.matched()), Some(path.clone()));
        // The shown form of a path in the current folder names the same path.
        let shown = path.shown(Some(&current));
        prop_assert_eq!(FilePath::new(Path::new(&shown), Some(&current)), Ok(path));
    }
}
