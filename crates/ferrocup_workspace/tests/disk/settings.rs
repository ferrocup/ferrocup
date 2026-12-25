//! The search for the `ferrocup.toml` that applies to a path.

use std::fs;

use ferrocup_config::{
    ConfigurationHit, FERROCUP_VERSION, FactsError, FactsErrorKind, Kind, NoSettings, PathFacts,
    ReadFailure, closest,
};
use ferrocup_text::TextError;
use ferrocup_workspace::{FERROCUP_TOML, Workspace};

use crate::temp::Temp;

/// A `ferrocup.toml` for one version of Java, by which a test tells it from others.
fn toml(java_version: u8) -> String {
    format!("java-version = {java_version}\nferrocup-version = \"{FERROCUP_VERSION}\"\n")
}

/// The Java version of the settings.
#[track_caller]
fn java_version(facts: &PathFacts<'_>) -> String {
    facts.settings.unwrap().java_version().value().to_string()
}

#[track_caller]
fn check_version(temp: &Temp, path: &str, kind: Kind, expected: u8) {
    let workspace = temp.workspace();
    let facts = workspace.facts(&temp.path(path), kind).unwrap();
    assert_eq!(java_version(&facts), expected.to_string(), "{path}");
}

fn failed(path: &str, kind: FactsErrorKind) -> FactsError {
    FactsError {
        path: path.to_owned(),
        kind,
    }
}

#[test]
fn the_closest_file_applies() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(8));
    temp.file("a/b/ferrocup.toml", toml(17));
    check_version(&temp, "A.java", Kind::File, 8);
    check_version(&temp, "a/A.java", Kind::File, 8);
    check_version(&temp, "a/b/A.java", Kind::File, 17);
    // Nothing has to be at the path, or in a folder above it.
    check_version(&temp, "a/b/c/d/A.java", Kind::File, 17);
    check_version(&temp, "a/b", Kind::Folder, 17);
    check_version(&temp, "a/b", Kind::File, 8);
}

#[test]
fn it_is_the_one_that_the_configuration_calls_the_closest() {
    let temp = Temp::new();
    let folders = ["", "a", "a/b/c", "ab"].map(|folder| {
        temp.file(&format!("{folder}/ferrocup.toml"), toml(17));
        temp.path(folder).matched()
    });
    let workspace = temp.workspace();
    for path in ["A.java", "a", "a/b", "a/b/c", "a/b/c/d/e", "ab", "abc/d"] {
        let path = temp.path(path);
        for kind in [Kind::File, Kind::Folder] {
            assert_eq!(
                workspace.facts(&path, kind).unwrap().settings_from,
                closest(&folders, &path.matched(), kind),
                "{path:?} as {kind:?}"
            );
        }
    }
}

#[test]
fn the_lists_of_the_file_are_matched_from_its_folder() {
    let temp = Temp::new();
    let lists = "include = [\"*.java\", \"/jsh/*.jsh\"]\nexclude = [\"/gen/\"]\n";
    temp.file("a/ferrocup.toml", toml(17) + lists);
    let workspace = temp.workspace();
    let hit = |path: &str| {
        let facts = workspace.facts(&temp.path(path), Kind::File).unwrap();
        facts.left_out.by_configuration
    };
    assert!(matches!(
        hit("a/gen/A.java"),
        Some(ConfigurationHit::Exclude(entry)) if entry.text() == "/gen/"
    ));
    assert_eq!(hit("a/b/gen/A.java"), None);
    assert_eq!(hit("a/jsh/a.jsh"), None);
    assert_eq!(hit("a/b/jsh/a.jsh"), Some(ConfigurationHit::Include));
}

#[test]
fn no_folder_above_the_highest_is_looked_into() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.folder("a/b");
    let workspace = temp.workspace().looking_no_higher_than(temp.path("a"));
    let facts = workspace
        .facts(&temp.path("a/b/A.java"), Kind::File)
        .unwrap();
    assert_eq!(facts.settings, Err(&NoSettings::NoFile));
}

#[test]
fn the_file_that_applies_can_be_shown() {
    let temp = Temp::new();
    temp.file("a/ferrocup.toml", toml(17));
    let path = temp.path("a/b/A.java");
    for (workspace, expected) in [
        (temp.workspace(), "a/ferrocup.toml".to_owned()),
        (
            Workspace::new(None),
            temp.path("a/ferrocup.toml").shown(None),
        ),
    ] {
        let facts = workspace.facts(&path, Kind::File).unwrap();
        let folder = path.at_or_above(facts.settings_from.unwrap()).unwrap();
        assert_eq!(workspace.shown(&folder.join(FERROCUP_TOML)), expected);
    }
}

#[test]
fn a_file_is_read_once() {
    let temp = Temp::new();
    let file = temp.file("ferrocup.toml", toml(17));
    let workspace = temp.workspace();
    let facts = |path: &str| workspace.facts(&temp.path(path), Kind::File).unwrap();
    let first = facts("A.java");
    fs::write(file.as_path(), toml(21)).unwrap();
    temp.file("a/ferrocup.toml", toml(8));
    assert_eq!(java_version(&facts("b/A.java")), "17");
    // This folder was not looked into before.
    assert_eq!(java_version(&facts("a/A.java")), "8");
    assert_eq!(java_version(&first), "17");
}

#[test]
fn a_path_with_no_file_has_no_settings() {
    let temp = Temp::new();
    temp.file("a/ferrocup.toml", toml(17));
    let workspace = temp.workspace();
    let facts = workspace.facts(&temp.path("A.java"), Kind::File).unwrap();
    assert_eq!(facts.settings, Err(&NoSettings::NoFile));
    assert_eq!(facts.settings_from, None);
    assert_eq!(facts.left_out.by_configuration, None);
    let facts = workspace
        .facts(&temp.path("notes.txt"), Kind::File)
        .unwrap();
    assert_eq!(
        facts.left_out.by_configuration,
        Some(ConfigurationHit::Include)
    );
}

#[test]
fn a_file_with_problems_hides_the_ones_above_it() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("a/ferrocup.toml", "java-version = 7\n");
    temp.file("b/ferrocup.toml", b"\xEF\xBB\xBF");
    let workspace = temp.workspace();
    let facts = workspace.facts(&temp.path("a/A.java"), Kind::File).unwrap();
    let Err(NoSettings::Problems {
        path,
        text,
        problems,
    }) = facts.settings
    else {
        panic!("{:?}", facts.settings);
    };
    assert_eq!(path, "a/ferrocup.toml");
    assert_eq!(text.as_str(), "java-version = 7\n");
    assert_eq!(problems.len(), 2);
    assert_eq!(facts.settings_from, Some(&temp.path("a").matched()));

    let facts = workspace.facts(&temp.path("b/A.java"), Kind::File).unwrap();
    assert_eq!(
        facts.settings,
        Err(&NoSettings::Refused {
            path: "b/ferrocup.toml".to_owned(),
            error: TextError::ByteOrderMark
        })
    );
}

#[test]
fn a_file_is_read_through_a_link() {
    let temp = Temp::new();
    temp.file("shared.toml", toml(17));
    temp.folder("a");
    temp.link("a/ferrocup.toml", "shared.toml");
    check_version(&temp, "a/A.java", Kind::File, 17);
}

#[test]
fn a_path_through_a_link_is_judged_by_its_own_text() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(8));
    temp.file("far/ferrocup.toml", toml(17));
    temp.folder("far/src");
    temp.link("near", "far/src");
    // The folder that the link leads to is below `far`, and the link is not.
    check_version(&temp, "near/A.java", Kind::File, 8);
    // A `..` drops the name of the link.
    let path = temp.workspace().path("near/../A.java".as_ref()).unwrap();
    assert_eq!(path, temp.path("A.java"));
}

#[test]
fn what_is_there_and_cannot_be_read_is_an_error() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.folder("a/ferrocup.toml");
    temp.folder("b");
    temp.link("b/ferrocup.toml", "nothing");
    for (path, shown) in [
        ("a/A.java", "a/ferrocup.toml"),
        ("b/c/A.java", "b/ferrocup.toml"),
    ] {
        assert_eq!(
            temp.workspace().facts(&temp.path(path), Kind::File),
            Err(failed(
                shown,
                FactsErrorKind::Configuration(ReadFailure::WrongKind)
            ))
        );
    }
}

#[test]
fn a_name_in_another_case_is_another_name() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("a/FERROCUP.TOML", toml(8));
    check_version(&temp, "a/A.java", Kind::File, 17);
}

#[cfg(unix)]
#[test]
fn what_permissions_hold_back_is_an_error() {
    use crate::temp::Without;
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    let file = temp.file("a/ferrocup.toml", toml(8));
    let folder = temp.folder("b");
    let Some(_file) = Without::permissions(&file, 0o000) else {
        return;
    };
    let _folder = Without::permissions(&folder, 0o000);
    let workspace = temp.workspace();
    for (path, shown, kind) in [
        (
            "a/A.java",
            "a/ferrocup.toml",
            FactsErrorKind::Configuration as fn(_) -> _,
        ),
        ("b/A.java", "b", FactsErrorKind::Folder),
    ] {
        assert_eq!(
            workspace.facts(&temp.path(path), Kind::File),
            Err(failed(shown, kind(ReadFailure::PermissionDenied)))
        );
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_can_be_entered_and_not_listed_is_asked_for_the_name() {
    let temp = Temp::new();
    temp.file("a/ferrocup.toml", toml(17));
    let _folder = crate::temp::Without::permissions(&temp.path("a"), 0o311);
    check_version(&temp, "a/A.java", Kind::File, 17);
}

#[test]
fn threads_can_share_a_workspace() {
    let temp = Temp::new();
    for n in 0..20 {
        temp.file(&format!("{n}/ferrocup.toml"), toml(8 + n % 4));
    }
    let workspace = temp.workspace();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for n in 0..20 {
                    let path = temp.path(&format!("{n}/A.java"));
                    let facts = workspace.facts(&path, Kind::File).unwrap();
                    assert_eq!(java_version(&facts), (8 + n % 4).to_string());
                }
            });
        }
    });
}
