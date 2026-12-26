//! No name is checked for its case: the ones in a path that a person names are taken as they are
//! typed, and the ones that Ferrocup looks for are used when the system finds them.
//!
//! What a test expects depends on whether the disk ignores case, which it asks the disk.

use ferrocup_config::{Kind, PathFacts, ReadFailure};
use ferrocup_workspace::{FilePath, ReadError, WalkErrorKind, Workspace};

use crate::temp::{Temp, toml};

/// Whether the disk answers to a name in another case.
fn ignores_case(temp: &Temp) -> bool {
    temp.file("probe", "");
    temp.path("PROBE").as_path().exists()
}

/// Checks the files that a walk of each named path gives. Where the disk respects case, a name in
/// another case is a name of nothing.
#[track_caller]
fn check(temp: &Temp, named: &[(&str, &[&str])]) {
    let ignores_case = ignores_case(temp);
    let workspace = temp.workspace();
    for (path, expected) in named {
        let path = temp.path(path);
        let found: Vec<_> = workspace
            .walk(std::slice::from_ref(&path))
            .map(|found| match found {
                Ok(found) => Ok(workspace.shown(&found.path)),
                Err(error) => Err((error.path, error.kind)),
            })
            .collect();
        if ignores_case {
            let expected: Vec<_> = expected.iter().map(|&path| Ok(path.to_owned())).collect();
            assert_eq!(found, expected);
        } else {
            let nothing = WalkErrorKind::Named(ReadFailure::NotFound);
            assert_eq!(found, [Err((path, nothing))]);
        }
    }
}

#[test]
fn a_file_and_a_folder_in_another_case_are_handled_as_typed() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(8));
    temp.file("src/ferrocup.toml", toml(17));
    let on_disk = temp.file("src/Gen.java", "class Gen {}");
    check(
        &temp,
        &[
            ("SRC/Gen.java", &["SRC/Gen.java"]),
            ("src/gen.java", &["src/gen.java"]),
            // A walk takes the names below the folder from the disk.
            ("SRC", &["SRC/Gen.java"]),
        ],
    );
    let typed = temp.path("SRC/Gen.java");
    let workspace = temp.workspace();
    let facts = workspace.facts(&typed, Kind::File).unwrap();
    let version = facts.settings.unwrap().java_version().value().number();
    if ignores_case(&temp) {
        // It is the file on the disk, with the settings of its folder.
        assert_eq!(workspace.read(&typed), workspace.read(&on_disk));
        assert_eq!(version, 17);
    } else {
        // Nothing is there, so it has the settings that a file there would have.
        let nothing = Err(ReadError::Failed(ReadFailure::NotFound));
        assert_eq!(workspace.read(&typed), nothing);
        assert_eq!(version, 8);
    }
}

#[test]
fn a_pattern_does_not_match_a_path_typed_in_another_case() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("ferrocup.toml", toml(17) + "exclude = [\"src/gen/\"]\n");
    temp.file(".gitignore", "src/out/\n");
    temp.file("src/gen/A.java", "");
    temp.file("src/out/B.java", "");
    temp.file("src/C.java", "");
    let workspace = temp.workspace();
    let left_out = |path: &str| {
        let facts = workspace.facts(&temp.path(path), Kind::File).unwrap();
        facts.left_out.by_configuration.is_some() || facts.left_out.by_gitignore.is_some()
    };
    assert!(left_out("src/gen/A.java"));
    assert!(left_out("src/out/B.java"));
    // This is so on every disk. Where it ignores case, the files are there and are handled.
    assert!(!left_out("SRC/gen/A.java"));
    assert!(!left_out("SRC/out/B.java"));
    check(
        &temp,
        &[
            ("SRC/gen/A.java", &["SRC/gen/A.java"]),
            ("SRC/out/B.java", &["SRC/out/B.java"]),
            // `include` takes `*.java`.
            ("src/C.JAVA", &[]),
        ],
    );
}

#[test]
fn a_file_named_in_two_cases_is_two_paths() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("src/A.java", "");
    if !ignores_case(&temp) {
        temp.file("SRC/A.java", "");
    }
    let workspace = temp.workspace();
    let named = [temp.path("src"), temp.path("SRC")];
    let mut found: Vec<_> = workspace
        .walk(&named)
        .map(|found| workspace.shown(&found.unwrap().path))
        .collect();
    found.sort();
    assert_eq!(found, ["SRC/A.java", "src/A.java"]);
}

#[test]
fn a_name_that_the_system_does_not_allow_has_the_facts_of_its_folder() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    let long = "a".repeat(300) + ".java";
    for path in [long.as_str(), "<stdin>.java"] {
        let workspace = temp.workspace();
        let facts = workspace.facts(&temp.path(path), Kind::File).unwrap();
        assert!(facts.settings.is_ok(), "{path}");
    }
}

/// Checks which of `files`, which are all there are, no `.gitignore` file leaves out. Asking for each
/// by name and walking down to them must agree, whichever comes first.
#[track_caller]
fn check_taken(temp: &Temp, files: &[&str], taken: &[&str]) {
    let by_name = |workspace: &Workspace| -> Vec<String> {
        let facts = |path: &&&str| workspace.facts(&temp.path(path), Kind::File).unwrap();
        files
            .iter()
            .filter(|path| facts(path).left_out.by_gitignore.is_none())
            .map(|path| (*path).to_owned())
            .collect()
    };
    let by_walk = |workspace: &Workspace| -> Vec<String> {
        let mut found: Vec<_> = workspace
            .walk(&[temp.path("")])
            .map(|found| workspace.shown(&found.unwrap().path))
            .collect();
        found.sort();
        found
    };
    let workspace = temp.workspace();
    assert_eq!(by_name(&workspace), taken);
    assert_eq!(by_walk(&workspace), taken);
    let workspace = temp.workspace();
    assert_eq!(by_walk(&workspace), taken);
    assert_eq!(by_name(&workspace), taken);
}

#[test]
fn a_ferrocup_toml_in_another_case_is_used_where_the_system_finds_it() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(8));
    temp.file("a/Ferrocup.toml", toml(17));
    let file = temp.file("a/A.java", "");
    let expected = if ignores_case(&temp) { 17 } else { 8 };
    let version = |facts: PathFacts<'_>| facts.settings.unwrap().java_version().value().number();
    let workspace = temp.workspace();
    assert_eq!(
        version(workspace.facts(&file, Kind::File).unwrap()),
        expected
    );
    // A walk that comes down to the folder first gives the same.
    let workspace = temp.workspace();
    let found = workspace.walk(&[temp.path("")]).next().unwrap();
    assert_eq!(version(found.unwrap().facts), expected);
    assert_eq!(
        version(workspace.facts(&file, Kind::File).unwrap()),
        expected
    );
}

#[test]
fn a_gitignore_in_another_case_is_used_where_the_system_finds_it() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("ferrocup.toml", toml(17));
    temp.file("a/.GITIGNORE", "A.java\n");
    temp.file("a/A.java", "");
    temp.file("a/B.java", "");
    let both = ["a/A.java", "a/B.java"];
    let taken = if ignores_case(&temp) {
        &both[1..]
    } else {
        &both
    };
    check_taken(&temp, &both, taken);
}

#[test]
fn a_git_in_another_case_makes_a_root_where_the_system_finds_it() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("ferrocup.toml", toml(17));
    temp.file(".gitignore", "A.java\n");
    temp.folder("a/.GIT");
    temp.file("a/A.java", "");
    temp.file("a/B.java", "");
    let both = ["a/A.java", "a/B.java"];
    // The `.gitignore` file is above that root.
    let taken = if ignores_case(&temp) {
        &both
    } else {
        &both[1..]
    };
    check_taken(&temp, &both, taken);
}

#[test]
fn a_walk_passes_over_a_git_in_another_case_where_the_system_finds_it() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("a/.GIT/A.java", "");
    temp.file("a/B.java", "");
    // This one is no `.git` on any disk.
    temp.file("a/git/C.java", "");
    let workspace = temp.workspace();
    let mut found: Vec<_> = workspace
        .walk(&[temp.path("a")])
        .map(|found| workspace.shown(&found.unwrap().path))
        .collect();
    found.sort();
    let all = ["a/.GIT/A.java", "a/B.java", "a/git/C.java"];
    let expected = if ignores_case(&temp) { &all[1..] } else { &all };
    assert_eq!(found, expected);
}

#[test]
fn a_gitignore_inside_a_git_in_another_case_is_not_read_where_the_system_finds_it() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("a/.GIT/.gitignore", "A.java\n");
    let file = temp.file("a/.GIT/A.java", "");
    let ignored = |path| {
        let workspace = temp.workspace();
        let facts = workspace.facts(path, Kind::File).unwrap();
        facts.left_out.by_gitignore.is_some()
    };
    assert_eq!(ignored(&file), !ignores_case(&temp));
    assert!(!ignored(&temp.path("a/.git/A.java")));
}

#[test]
fn nothing_is_said_of_a_walk_for_a_path_typed_in_another_case() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("ferrocup.toml", toml(17));
    temp.file(".gitignore", "out/\n");
    temp.file("OUT/clone/.git", "");
    temp.file("OUT/clone/A.java", "");
    // The list does not match the folder as the disk has it, so a walk enters it, though it would not
    // enter one with the name as it is typed.
    let workspace = temp.workspace();
    let mut found = workspace.walk(&[temp.path("")]);
    let path = temp.path("OUT/clone/A.java");
    assert!(found.any(|found| found.unwrap().path == path));
    for typed in ["OUT/clone/A.java", "out/clone/A.java"] {
        assert_eq!(workspace.not_reached(&temp.path(typed)), None, "{typed}");
    }
}

#[test]
fn two_folders_that_differ_only_in_case_are_told_apart() {
    let temp = Temp::new();
    if ignores_case(&temp) {
        return;
    }
    temp.file("ferrocup.toml", toml(17));
    temp.file(".git/A.java", "");
    temp.file(".GIT/A.java", "");
    let workspace = temp.workspace();
    let found: Vec<_> = workspace
        .walk(&[temp.path("")])
        .map(|found| workspace.shown(&found.unwrap().path))
        .collect();
    assert_eq!(found, [".GIT/A.java"]);
}

#[test]
fn a_name_composed_in_another_way_is_taken_as_typed() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17) + "exclude = [\"\\u00E9.java\"]\n");
    temp.file("\u{E9}.java", "");
    let workspace = temp.workspace();
    let typed = temp.path("e\u{301}.java");
    let is_left_out = |path: &FilePath| {
        let facts = workspace.facts(path, Kind::File).unwrap();
        facts.left_out.by_configuration.is_some()
    };
    assert!(is_left_out(&temp.path("\u{E9}.java")));
    assert!(!is_left_out(&typed));
    // Some disks answer to both, and the file is then handled.
    let found = workspace.walk(std::slice::from_ref(&typed)).next().unwrap();
    assert_eq!(found.is_ok(), typed.as_path().exists());
}
