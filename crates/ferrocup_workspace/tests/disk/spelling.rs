//! A named path must be spelled as the disk spells it.
//!
//! What a test expects depends on whether the disk ignores case, which it asks the disk.

use ferrocup_config::{FactsError, FactsErrorKind, Kind};
use ferrocup_workspace::{WalkError, WalkErrorKind, Workspace};

use crate::temp::{Temp, toml};

/// Whether the disk answers to a name in another case.
fn ignores_case(temp: &Temp) -> bool {
    temp.file("probe", "");
    temp.path("PROBE").as_path().exists()
}

fn misspelled(path: &str, on_disk: Option<&str>) -> FactsError {
    FactsError {
        path: path.to_owned(),
        kind: FactsErrorKind::Spelling {
            on_disk: on_disk.map(str::to_owned),
        },
    }
}

/// Checks what the facts of `path` say of its spelling. `wrong` is the path up to the wrong name and
/// the name on the disk. Where the disk respects case, a name in another case is a name of nothing,
/// and right.
#[track_caller]
fn check(temp: &Temp, workspace: &Workspace, path: &str, wrong: Option<(&str, &str)>) {
    let found = workspace.facts(&temp.path(path), Kind::File).err();
    let expected = wrong
        .filter(|_| ignores_case(temp))
        .map(|(path, on_disk)| misspelled(path, Some(on_disk)));
    assert_eq!(found, expected, "{path}");
}

#[test]
fn each_name_that_exists_is_checked() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("src/main/Gen.java", "");
    let workspace = temp.workspace();
    for (path, wrong) in [
        ("src/main/Gen.java", None),
        ("SRC/main/Gen.java", Some(("SRC", "src"))),
        ("src/Main/Gen.java", Some(("src/Main", "main"))),
        ("src/main/gen.java", Some(("src/main/gen.java", "Gen.java"))),
        ("src/main/GEN.JAVA", Some(("src/main/GEN.JAVA", "Gen.java"))),
        // The first wrong name is the one that is told.
        ("SRC/Main/gen.java", Some(("SRC", "src"))),
        // A name of nothing can't be checked. What is before it can.
        ("src/other/Gen.java", None),
        ("src/main/Gen.java/x", None),
        ("SRC/other/Gen.java", Some(("SRC", "src"))),
    ] {
        check(&temp, &workspace, path, wrong);
    }
}

#[test]
fn a_path_that_a_pattern_would_miss_is_never_given() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17) + "exclude = [\"/src/\"]\n");
    temp.file("src/Gen.java", "");
    if !ignores_case(&temp) {
        return;
    }
    let workspace = temp.workspace();
    for named in ["SRC/Gen.java", "SRC"] {
        let path = temp.path(named);
        let found: Vec<_> = workspace.walk(std::slice::from_ref(&path)).collect();
        let kind = WalkErrorKind::Facts(misspelled("SRC", Some("src")));
        assert_eq!(found, [Err(WalkError { path, kind })], "{named}");
    }
}

#[test]
fn a_name_above_every_pattern_is_not_checked() {
    let temp = Temp::new();
    temp.file("top/project/ferrocup.toml", toml(17));
    temp.file("top/project/src/A.java", "");
    let workspace = temp.workspace();
    check(&temp, &workspace, "TOP/project/src/A.java", None);
    check(
        &temp,
        &workspace,
        "top/project/SRC/A.java",
        Some(("top/project/SRC", "src")),
    );
    // The patterns of a `.gitignore` file up there make its names count.
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("top/project/ferrocup.toml", toml(17));
    temp.file("top/project/A.java", "");
    let path = "TOP/project/A.java";
    check(&temp, &temp.workspace(), path, Some(("TOP", "top")));
    check(&temp, &temp.workspace().without_gitignore(), path, None);
}

#[test]
fn settings_above_the_root_make_the_names_down_to_it_count() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17) + "exclude = [\"/src/\"]\n");
    temp.folder("src/lib/.git");
    temp.file("src/lib/A.java", "");
    let path = "SRC/lib/A.java";
    check(&temp, &temp.workspace(), path, Some(("SRC", "src")));
}

#[test]
fn a_name_that_the_system_does_not_allow_is_taken_as_typed() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    let workspace = temp.workspace();
    let long = "a".repeat(300) + ".java";
    for path in [long.as_str(), "<stdin>.java"] {
        check(&temp, &workspace, path, None);
    }
}

#[test]
fn the_answer_does_not_depend_on_a_walk_that_came_first() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("src/A.java", "");
    let workspace = temp.workspace().without_gitignore();
    assert_eq!(workspace.walk(&[temp.path("")]).count(), 1);
    check(&temp, &workspace, "SRC/A.java", None);
}

#[test]
fn with_no_settings_and_no_root_the_last_name_is_checked() {
    let temp = Temp::new();
    temp.file("src/A.java", "");
    let workspace = temp.workspace();
    let wrong = Some(("src/A.JAVA", "A.java"));
    check(&temp, &workspace, "src/A.JAVA", wrong);
    check(&temp, &workspace, "SRC/A.java", None);
}

#[test]
fn two_names_that_differ_only_in_case_are_both_right() {
    let temp = Temp::new();
    if ignores_case(&temp) {
        return;
    }
    temp.file("ferrocup.toml", toml(17));
    temp.file("src/A.java", "");
    temp.file("SRC/A.java", "");
    let found = temp
        .workspace()
        .walk(&[temp.path("src"), temp.path("SRC")])
        .count();
    assert_eq!(found, 2);
}

#[test]
fn a_link_is_checked_by_its_own_name() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("src/A.java", "");
    temp.link("near", "src");
    let workspace = temp.workspace();
    check(&temp, &workspace, "near/A.java", None);
    check(&temp, &workspace, "NEAR/A.java", Some(("NEAR", "near")));
    check(
        &temp,
        &workspace,
        "near/a.java",
        Some(("near/a.java", "A.java")),
    );
    // A link that leads nowhere is there too.
    temp.link("dangling", "nothing");
    let wrong = Some(("DANGLING", "dangling"));
    check(&temp, &workspace, "DANGLING", wrong);
}

#[test]
fn a_file_made_after_its_folder_was_listed_is_no_mistake() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    let workspace = temp.workspace();
    check(&temp, &workspace, "A.java", None);
    temp.file("A.java", "");
    check(&temp, &workspace, "A.java", None);
    // The same holds for a folder that was not there.
    check(&temp, &workspace, "src/A.java", None);
    temp.file("src/A.java", "");
    check(&temp, &workspace, "src/A.java", None);
    check(
        &temp,
        &workspace,
        "src/a.java",
        Some(("src/a.java", "A.java")),
    );
}

#[test]
fn a_name_composed_in_another_way_is_not_the_name_on_the_disk() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("\u{E9}.java", "");
    let other = temp.path("e\u{301}.java");
    let found = temp.workspace().facts(&other, Kind::File).err();
    // Some disks answer to both. The two do not differ in case, so no name is offered.
    let expected = other
        .as_path()
        .exists()
        .then(|| misspelled("e\u{301}.java", None));
    assert_eq!(found, expected);
}

#[cfg(unix)]
#[test]
fn a_name_in_a_folder_that_cannot_be_listed_is_taken_as_typed() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("a/b/src/A.java", "");
    let Some(_folder) = crate::temp::Without::permissions(&temp.path("a"), 0o311) else {
        return;
    };
    let workspace = temp.workspace();
    check(&temp, &workspace, "a/b/src/A.java", None);
    check(&temp, &workspace, "a/B/src/A.java", None);
    // The names after it are still checked.
    let wrong = Some(("a/b/SRC", "src"));
    check(&temp, &workspace, "a/b/SRC/A.java", wrong);
    check(
        &temp,
        &workspace,
        "a/B/SRC/A.java",
        Some(("a/B/SRC", "src")),
    );
}
