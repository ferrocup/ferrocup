//! The root of a path, and the `.gitignore` files that apply to it.

use std::fs;

use ferrocup_config::{
    ConfigurationHit, FactsError, FactsErrorKind, FactsWarning, Kind, ReadFailure,
};
use ferrocup_workspace::{GITIGNORE, Workspace};

use crate::temp::{Temp, toml};

/// The `.gitignore` file, the line and the pattern that ignore `path`.
#[track_caller]
fn ignored_by(temp: &Temp, workspace: &Workspace, path: &str, kind: Kind) -> Option<String> {
    let path = temp.path(path);
    let hit = workspace
        .facts(&path, kind)
        .unwrap()
        .left_out
        .by_gitignore?;
    let file = path.at_or_above(&hit.folder).unwrap().join(GITIGNORE);
    Some(format!(
        "{}:{}:{}",
        workspace.shown(&file),
        hit.line,
        hit.pattern
    ))
}

#[track_caller]
fn check(temp: &Temp, path: &str, expected: Option<&str>) {
    let found = ignored_by(temp, &temp.workspace(), path, Kind::File);
    assert_eq!(found.as_deref(), expected, "{path}");
}

#[test]
fn every_file_from_the_folder_of_a_path_up_to_its_root_applies() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file(".gitignore", "# build output\nTop.java\nDeep.java\n");
    temp.file("a/.gitignore", "Middle.java\n");
    temp.file("a/b/.gitignore", "Own.java\n!Deep.java\n");
    check(&temp, "a/b/Top.java", Some(".gitignore:2:Top.java"));
    check(&temp, "a/b/Middle.java", Some("a/.gitignore:1:Middle.java"));
    check(&temp, "a/b/Own.java", Some("a/b/.gitignore:1:Own.java"));
    // The deepest file has the last word.
    check(&temp, "a/b/Deep.java", None);
    check(&temp, "a/Deep.java", Some(".gitignore:3:Deep.java"));
    // A file deeper than the path, or beside it, has no say.
    check(&temp, "a/Own.java", None);
    check(&temp, "c/Middle.java", None);
}

#[test]
fn a_file_above_the_root_does_not_apply() {
    // A submodule or another working tree has a file named `.git`, and not a folder.
    for is_folder in [true, false] {
        let temp = Temp::new();
        temp.folder(".git");
        temp.file(".gitignore", "*.java\n");
        temp.file("a/ferrocup.toml", toml(17));
        temp.file("a/.gitignore", "A.java\n");
        if is_folder {
            temp.folder("a/b/.git");
        } else {
            temp.file("a/b/.git", "gitdir: elsewhere\n");
        }
        temp.file("a/b/.gitignore", "B.java\n");
        check(&temp, "a/b/B.java", Some("a/b/.gitignore:1:B.java"));
        check(&temp, "a/b/A.java", None);
        check(&temp, "a/b/c/A.java", None);
        check(&temp, "a/A.java", Some("a/.gitignore:1:A.java"));
        check(&temp, "a/C.java", Some(".gitignore:1:*.java"));
        // The settings are still looked for above the root.
        let workspace = temp.workspace();
        let facts = workspace.facts(&temp.path("a/b/B.java"), Kind::File);
        assert!(facts.unwrap().settings.is_ok());
    }
}

#[test]
fn a_link_named_git_makes_a_root_too() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file(".gitignore", "*.java\n");
    temp.folder("a");
    temp.link("a/.git", ".git");
    check(&temp, "a/A.java", None);
}

#[test]
fn without_a_repository_the_root_is_the_folder_of_the_settings() {
    let temp = Temp::new();
    temp.file(".gitignore", "*.java\n");
    temp.file("a/ferrocup.toml", toml(17));
    temp.file("a/.gitignore", "A.java\n");
    // One that gives no settings is still the one that applies.
    temp.file("a/b/ferrocup.toml", "");
    check(&temp, "a/c/A.java", Some("a/.gitignore:1:A.java"));
    check(&temp, "a/B.java", None);
    check(&temp, "a/b/A.java", None);
    // With neither, the path has no root and nothing ignores it.
    check(&temp, "B.java", None);
}

#[test]
fn a_folder_is_not_asked_about_by_its_own_file() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file(".gitignore", "out/\nnested/\n");
    temp.file("a/.gitignore", "*\n");
    temp.folder("nested/.git");
    let workspace = temp.workspace();
    let folder = |path: &str| ignored_by(&temp, &workspace, path, Kind::Folder);
    assert_eq!(folder("a"), None);
    assert_eq!(folder("a/b").as_deref(), Some("a/.gitignore:1:*"));
    assert_eq!(folder("out").as_deref(), Some(".gitignore:1:out/"));
    // A folder's own repository is its root, and nothing above that is read.
    assert_eq!(folder("nested"), None);
    assert_eq!(folder(""), None);
    // The pattern is for folders only.
    check(&temp, "out", None);
}

#[test]
fn the_file_in_a_folder_is_not_read_for_the_folder_itself() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.folder("a/.gitignore");
    let workspace = temp.workspace();
    let folder = temp.path("a");
    assert!(workspace.facts(&folder, Kind::Folder).is_ok());
    assert!(workspace.facts(&folder.join("b"), Kind::Folder).is_err());
}

#[test]
fn no_file_inside_a_git_folder_is_read() {
    let temp = Temp::new();
    temp.file(".gitignore", "A.java\n");
    temp.file(".git/.gitignore", "*.java\n");
    temp.folder(".git/hooks/.gitignore");
    check(&temp, ".git/hooks/B.java", None);
    check(&temp, ".git/hooks/A.java", Some(".gitignore:1:A.java"));
    // A repository inside one is a root of its own.
    temp.file(".git/other/.git", "");
    temp.file(".git/other/.gitignore", "B.java\n");
    check(
        &temp,
        ".git/other/B.java",
        Some(".git/other/.gitignore:1:B.java"),
    );
}

#[test]
fn a_gitignore_file_and_the_configuration_can_both_leave_a_path_out() {
    let temp = Temp::new();
    let exclude = "exclude = [\"A.java\"]\n";
    temp.file("ferrocup.toml", toml(17) + exclude);
    temp.file(".gitignore", "A.java\n");
    let workspace = temp.workspace();
    let facts = workspace.facts(&temp.path("A.java"), Kind::File).unwrap();
    assert!(facts.left_out.by_gitignore.is_some());
    assert!(matches!(
        facts.left_out.by_configuration,
        Some(ConfigurationHit::Exclude(_))
    ));
}

#[test]
fn the_switch_turns_every_gitignore_file_off_and_nothing_else() {
    let temp = Temp::new();
    temp.folder(".git");
    let exclude = "exclude = [\"B.java\"]\n";
    temp.file("ferrocup.toml", toml(17) + exclude);
    temp.file(".gitignore", "*.java\n");
    // It is not read, so it is no error that it can't be.
    temp.folder("a/.gitignore");
    let workspace = temp.workspace().without_gitignore();
    let left_out = |path: &str| {
        let facts = workspace.facts(&temp.path(path), Kind::File).unwrap();
        facts.left_out
    };
    assert_eq!(left_out("a/A.java").by_gitignore, None);
    assert_eq!(left_out("a/A.java").by_configuration, None);
    assert!(left_out("a/B.java").by_configuration.is_some());
}

#[test]
fn a_file_that_is_a_link_is_not_read_and_gives_one_warning() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("lines", "*.java\n");
    temp.folder("a");
    temp.link("a/.gitignore", "lines");
    let workspace = temp.workspace();
    for path in ["a/A.java", "a/B.java", "a/b/C.java"] {
        assert_eq!(ignored_by(&temp, &workspace, path, Kind::File), None);
    }
    let warning = FactsWarning::LinkedGitignore {
        path: "a/.gitignore".to_owned(),
    };
    assert_eq!(workspace.take_warnings(), [warning]);
    assert_eq!(workspace.take_warnings(), []);
}

#[test]
fn a_name_in_another_case_is_another_name() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file(".gitignore", "A.java\n");
    temp.file("a/.GITIGNORE", "B.java\n");
    temp.folder("a/.GIT");
    check(&temp, "a/A.java", Some(".gitignore:1:A.java"));
    check(&temp, "a/B.java", None);
}

#[test]
fn a_file_is_read_as_bytes_and_once() {
    let temp = Temp::new();
    temp.folder(".git");
    let file = temp.file(".gitignore", b"\xEF\xBB\xBFA.java\r\n\xFF\n");
    let workspace = temp.workspace();
    let find = |path: &str| ignored_by(&temp, &workspace, path, Kind::File);
    assert_eq!(find("A.java").as_deref(), Some(".gitignore:1:A.java"));
    fs::write(file.as_path(), "B.java\n").unwrap();
    assert_eq!(find("a/A.java").as_deref(), Some(".gitignore:1:A.java"));
    assert_eq!(find("B.java"), None);
}

#[track_caller]
fn check_fails(temp: &Temp, path: &str, shown: &str, failure: ReadFailure) {
    assert_eq!(
        temp.workspace().facts(&temp.path(path), Kind::File),
        Err(FactsError {
            path: shown.to_owned(),
            kind: FactsErrorKind::Gitignore(failure)
        })
    );
}

#[test]
fn what_is_there_and_cannot_be_read_is_an_error() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.folder("a/.gitignore");
    check_fails(&temp, "a/b/A.java", "a/.gitignore", ReadFailure::WrongKind);
    let large = temp.file("b/.gitignore", "");
    let file = fs::File::options()
        .write(true)
        .open(large.as_path())
        .unwrap();
    file.set_len(u64::from(u32::MAX) + 1).unwrap();
    check_fails(&temp, "b/A.java", "b/.gitignore", ReadFailure::TooLarge);
}

#[cfg(unix)]
#[test]
fn what_permissions_hold_back_is_an_error() {
    let temp = Temp::new();
    temp.folder(".git");
    let file = temp.file("a/.gitignore", "");
    if let Some(_file) = crate::temp::Without::permissions(&file, 0o000) {
        check_fails(
            &temp,
            "a/A.java",
            "a/.gitignore",
            ReadFailure::PermissionDenied,
        );
    }
}
