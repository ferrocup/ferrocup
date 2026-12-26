//! The walk from named paths to Java files.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::path::Path;

use ferrocup_config::{
    FactsError, FactsErrorKind, Kind, LeftOut, NoSettings, PatternList, ReadFailure, TextPath,
    left_out, read,
};
use ferrocup_text::SourceText;
use ferrocup_workspace::{
    FilePath, NotReached, Outcome, PassedOver, StopFlag, WalkError, WalkErrorKind, Workspace, run,
};
use proptest::collection::vec;
use proptest::option::weighted;
use proptest::prelude::*;
use proptest::sample::select;
use proptest::test_runner::Config;

use crate::temp::{Temp, toml};

/// The shown paths of the files that a walk from `named` gives, and the errors, each in order.
fn walk(
    temp: &Temp,
    workspace: &Workspace,
    named: &[&str],
) -> (Vec<String>, Vec<(String, WalkErrorKind)>) {
    let named: Vec<FilePath> = named.iter().map(|path| temp.path(path)).collect();
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for item in workspace.walk(&named) {
        match item {
            Ok(found) => {
                let facts = workspace.facts(&found.path, Kind::File);
                assert_eq!(facts.as_ref(), Ok(&found.facts), "{found:?}");
                files.push(workspace.shown(&found.path));
            }
            Err(WalkError { path, kind }) => errors.push((workspace.shown(&path), kind)),
        }
    }
    files.sort();
    errors.sort_by(|a, b| a.0.cmp(&b.0));
    (files, errors)
}

#[track_caller]
fn check(temp: &Temp, named: &[&str], expected: &[&str]) {
    let (files, errors) = walk(temp, &temp.workspace(), named);
    assert_eq!(files, expected, "{named:?}");
    assert_eq!(errors, [], "{named:?}");
}

#[test]
fn a_walk_finds_the_java_files_at_any_depth() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    for path in [
        "A.java",
        "a/B.java",
        "a/b/c/C.java",
        "a/notes.txt",
        "D.JAVA",
    ] {
        temp.file(path, "");
    }
    temp.folder("empty");
    check(&temp, &[""], &["A.java", "a/B.java", "a/b/c/C.java"]);
    check(&temp, &["a/b"], &["a/b/c/C.java"]);
    check(&temp, &["empty"], &[]);
    check(&temp, &[], &[]);
}

#[test]
fn a_walk_lists_no_folder_after_a_stop_was_asked_for() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    for path in ["a/A.java", "a/B.java", "a/b/C.java", "c/D.java", "c/E.java"] {
        temp.file(path, "");
    }
    let stop = StopFlag::default();
    let workspace = temp.workspace().stopped_by(stop.clone());
    let named = [temp.path("a"), temp.path("c")];
    let mut begun = workspace.walk(&named);
    // The first folder that is listed has two Java files, and both are found at once.
    assert!(matches!(begun.next(), Some(Ok(_))));
    stop.set();
    assert!(matches!(begun.next(), Some(Ok(_))));
    assert_eq!(begun.next(), None);
    // A path that can't be used would be an error if it were looked at.
    let named = [temp.path("nothing"), temp.path("a/A.java"), temp.path("")];
    assert_eq!(workspace.walk(&named).next(), None);
}

#[test]
fn the_files_of_a_walk_are_read_on_any_number_of_threads() {
    let temp = Temp::new();
    for folder in ["a", "b", "b/c"] {
        temp.file(&format!("{folder}/ferrocup.toml"), toml(17));
        temp.file(&format!("{folder}/.gitignore"), "9.java\n");
        for name in 0..20 {
            temp.file(&format!("{folder}/{name}.java"), format!("{folder}/{name}"));
        }
    }
    temp.link("a/.gitignore.java", "nothing");
    let read = |threads: usize| {
        let workspace = temp.workspace();
        let mut results = BTreeSet::new();
        let named = [temp.path("")];
        let run = run(
            workspace.walk(&named),
            NonZeroUsize::new(threads).unwrap(),
            256 * 1024,
            |found| {
                let found = found.unwrap();
                let text = workspace.read(&found.path).unwrap();
                (workspace.shown(&found.path), text.as_str().to_owned())
            },
            || {},
            |outcome| {
                let Outcome::Done((path, text)) = outcome else {
                    panic!("a panic in the work");
                };
                assert_eq!(path, format!("{text}.java"));
                assert!(results.insert(path));
                ControlFlow::Continue(())
            },
        );
        assert_eq!(run, Ok(()));
        results
    };
    let one = read(1);
    assert_eq!(one.len(), 3 * 19);
    for threads in [2, 16] {
        assert_eq!(read(threads), one);
    }
}

#[test]
fn a_named_file_is_judged_like_any_other() {
    let temp = Temp::new();
    let lists = "include = [\"*.java\", \"*.jsh\"]\nexclude = [\"B.java\"]\n";
    temp.file("ferrocup.toml", toml(17) + lists);
    temp.file(".gitignore", "C.java\n");
    for path in ["A.java", "B.java", "C.java", "a.jsh", "notes.txt"] {
        temp.file(path, "");
        let expected: &[&str] = if matches!(path, "A.java" | "a.jsh") {
            &[path]
        } else {
            &[]
        };
        check(&temp, &[path], expected);
    }
    check(&temp, &[""], &["A.java", "a.jsh"]);
}

#[test]
fn a_file_comes_once() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("a/A.java", "");
    temp.file("a/b/B.java", "");
    for named in [
        &["a", "a/A.java", "a/b"][..],
        &["a/b/B.java", "a/b", "a", "a/b/B.java", "a"],
    ] {
        check(&temp, named, &["a/A.java", "a/b/B.java"]);
    }
}

#[test]
fn a_link_is_passed_over_unless_it_is_named() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("a/A.java", "");
    temp.link("L.java", "a/A.java");
    temp.link("l", "a");
    // A walk that followed this one would never end.
    temp.link("a/up", "");
    check(&temp, &[""], &["a/A.java"]);
    check(&temp, &["L.java"], &["L.java"]);
    // What is below the link keeps the link's own text.
    check(&temp, &["l"], &["l/A.java"]);
    check(
        &temp,
        &["l", "", "L.java"],
        &["L.java", "a/A.java", "l/A.java"],
    );
}

#[test]
fn a_git_folder_is_not_entered() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file(".git/hooks/A.java", "");
    temp.file("a/.git/B.java", "");
    temp.file("a/C.java", "");
    check(&temp, &[""], &["a/C.java"]);
    check(&temp, &[".git"], &[".git/hooks/A.java"]);
}

#[test]
fn a_folder_that_is_left_out_is_not_looked_into() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("ferrocup.toml", toml(17) + "exclude = [\"gen/\"]\n");
    temp.file(".gitignore", "out/\n");
    // Each holds a root or settings of its own, by which its file would not be left out.
    temp.file("out/clone/.git", "");
    temp.file("out/clone/A.java", "");
    temp.file("gen/sub/ferrocup.toml", toml(17));
    temp.file("gen/sub/B.java", "");
    temp.file("C.java", "");
    check(&temp, &[""], &["C.java"]);
    // Named, or below a folder that is named, each is judged by itself.
    check(&temp, &["out/clone/A.java"], &["out/clone/A.java"]);
    check(&temp, &["out/clone"], &["out/clone/A.java"]);
    check(&temp, &["gen/sub"], &["gen/sub/B.java"]);
    // The folder a walk starts in is never judged, and what is in it is.
    temp.file("out/D.java", "");
    check(&temp, &["out"], &[]);
}

/// Where a walk of the folder `current` stops short of `path`, and why, in a few words.
fn not_reached(temp: &Temp, current: &str, path: &str) -> Option<(String, &'static str)> {
    let workspace = Workspace::new(Some(temp.path(current))).looking_no_higher_than(temp.path(""));
    let NotReached { start, at, why } = workspace.not_reached(&temp.path(path))?;
    let why = match why {
        PassedOver::Link => "link",
        PassedOver::Git => "git",
        PassedOver::LeftOut(facts) => {
            let by = facts.left_out;
            match (by.by_gitignore.is_some(), by.by_configuration.is_some()) {
                (true, true) => "both",
                (true, false) => "gitignore",
                (false, true) => "configuration",
                (false, false) => "nothing",
            }
        }
    };
    let top = Some(temp.path(""));
    let place = format!("{} {}", start.shown(top.as_ref()), at.shown(top.as_ref()));
    Some((place, why))
}

#[test]
fn a_file_that_a_walk_does_not_reach_says_where_the_walk_stops() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("ferrocup.toml", toml(17) + "exclude = [\"gen/\"]\n");
    temp.file(".gitignore", "out/\nB.java\n");
    for path in [
        "A.java",
        "B.java",
        ".git/hooks/A.java",
        "out/clone/.git",
        "out/clone/A.java",
        "gen/sub/ferrocup.toml",
        "gen/sub/A.java",
        "gen/out/clone/.git",
        "gen/out/clone/ferrocup.toml",
        "gen/out/clone/A.java",
        "src/a/A.java",
    ] {
        if path.ends_with("ferrocup.toml") {
            temp.file(path, toml(17));
        } else {
            temp.file(path, "");
        }
    }
    temp.link("L.java", "A.java");
    temp.link("l", "src");
    temp.link("dangling.java", "nothing");
    let some = |place: &str, why| Some((place.to_owned(), why));
    let at_top = |path| not_reached(&temp, "", path);
    assert_eq!(at_top("L.java"), some(". L.java", "link"));
    assert_eq!(at_top("l/a/A.java"), some(". l", "link"));
    assert_eq!(at_top(".git/hooks/A.java"), some(". .git", "git"));
    assert_eq!(at_top("out/clone/A.java"), some(". out", "gitignore"));
    assert_eq!(at_top("gen/sub/A.java"), some(". gen", "configuration"));
    // The first folder that is not entered is the one that counts.
    assert_eq!(
        at_top("gen/out/clone/A.java"),
        some(". gen", "configuration")
    );
    // The walk finds it, it is left out, it is no file, or nothing is there.
    for path in [
        "A.java",
        "src/a/A.java",
        "B.java",
        "ferrocup.toml",
        "l/a",
        "out/clone",
        ".git/hooks",
        "dangling.java",
        "out/clone/New.java",
    ] {
        assert_eq!(at_top(path), None, "{path}");
    }
    // The current folder is where the walk starts.
    assert_eq!(not_reached(&temp, "out/clone", "out/clone/A.java"), None);
    assert_eq!(not_reached(&temp, "gen/sub", "gen/sub/A.java"), None);
    assert_eq!(not_reached(&temp, "l", "l/a/A.java"), None);
    assert_eq!(
        not_reached(&temp, "gen", "gen/out/clone/A.java"),
        some("gen gen/out", "both")
    );
    // Outside it, the walk starts in the folder of the `ferrocup.toml`.
    assert_eq!(
        not_reached(&temp, "src", "L.java"),
        some(". L.java", "link")
    );
    assert_eq!(
        not_reached(&temp, "src", "out/clone/A.java"),
        some(". out", "gitignore")
    );
    assert_eq!(not_reached(&temp, "src", "gen/sub/A.java"), None);
}

#[test]
fn both_lists_can_keep_a_walk_from_a_file() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("ferrocup.toml", toml(17) + "exclude = [\"/out/\"]\n");
    temp.file(".gitignore", "out/\n");
    temp.file("out/clone/.git", "");
    temp.file("out/clone/ferrocup.toml", toml(17));
    temp.file("out/clone/A.java", "");
    assert_eq!(
        not_reached(&temp, "", "out/clone/A.java"),
        Some((". out".to_owned(), "both"))
    );
    // Without the skipping, only the configuration does.
    let workspace = temp.workspace().without_gitignore();
    let found = workspace.not_reached(&temp.path("out/clone/A.java"));
    let Some(PassedOver::LeftOut(facts)) = found.map(|found| found.why) else {
        panic!("the walk does not enter the folder");
    };
    assert!(facts.left_out.by_gitignore.is_none());
    assert!(facts.left_out.by_configuration.is_some());
}

#[test]
fn nothing_is_said_of_a_walk_that_meets_an_error_on_the_way() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    // The list that can't be read may ignore the folder or not.
    temp.folder(".gitignore");
    temp.file("out/clone/.git", "");
    temp.file("out/clone/A.java", "");
    temp.folder(".git");
    // Past the folder, the walk would stop at this one.
    temp.file("out/ferrocup.toml", toml(17));
    temp.file("out/.git/A.java", "");
    for path in ["out/clone/A.java", "out/.git/A.java"] {
        assert!(temp.workspace().facts(&temp.path(path), Kind::File).is_ok());
        assert_eq!(not_reached(&temp, "", path), None, "{path}");
    }
}

#[test]
fn a_nested_repository_that_is_not_ignored_is_walked() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("ferrocup.toml", toml(17));
    temp.file(".gitignore", "A.java\n");
    temp.file("sub/.git", "");
    temp.file("sub/A.java", "");
    temp.file("sub/ferrocup.toml", toml(21));
    check(&temp, &[""], &["sub/A.java"]);
}

#[test]
fn without_gitignore_only_the_configuration_leaves_out() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("ferrocup.toml", toml(17) + "exclude = [\"gen/\"]\n");
    temp.file(".gitignore", "out/\n");
    temp.file("out/A.java", "");
    temp.file("gen/B.java", "");
    let workspace = temp.workspace().without_gitignore();
    assert_eq!(walk(&temp, &workspace, &[""]).0, ["out/A.java"]);
}

#[test]
fn a_java_file_with_no_settings_is_given_and_another_file_is_not() {
    let temp = Temp::new();
    temp.file("A.java", "");
    temp.file("notes.txt", "");
    // The settings can't be used, so this list has no say.
    temp.file("a/ferrocup.toml", "exclude = [\"B.java\"]\n");
    temp.file("a/B.java", "");
    temp.file("a/notes.txt", "");
    check(&temp, &[""], &["A.java", "a/B.java"]);
    check(&temp, &["notes.txt", "a/notes.txt"], &[]);
    let workspace = temp.workspace();
    let found = workspace.walk(&[temp.path("A.java")]).next();
    let facts = found.unwrap().unwrap().facts;
    assert_eq!(facts.settings, Err(&NoSettings::NoFile));
}

#[test]
fn a_named_path_where_no_file_and_no_folder_is_is_an_error() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("A.java", "");
    temp.link("dangling", "nothing");
    let named = ["B.java", "A.java/C.java", "dangling", "A.java", "B.java"];
    let (files, errors) = walk(&temp, &temp.workspace(), &named);
    assert_eq!(files, ["A.java"]);
    let missing = WalkErrorKind::Named(ReadFailure::NotFound);
    assert_eq!(
        errors,
        ["A.java/C.java", "B.java", "dangling"].map(|path| (path.to_owned(), missing.clone()))
    );
}

#[cfg(unix)]
#[test]
fn a_named_device_is_an_error() {
    let temp = Temp::new();
    let workspace = temp.workspace();
    let device = workspace.path("/dev/null".as_ref()).unwrap();
    let found: Vec<_> = workspace.walk(std::slice::from_ref(&device)).collect();
    let error = WalkError {
        path: device,
        kind: WalkErrorKind::Named(ReadFailure::WrongKind),
    };
    assert_eq!(found, [Err(error)]);
}

#[test]
fn what_cannot_be_read_is_an_error_for_each_entry_it_may_leave_out() {
    let temp = Temp::new();
    temp.folder(".git");
    temp.file("ferrocup.toml", toml(17));
    // The list that can't be read may ignore this folder, and so hide the repository in it.
    temp.folder("a/.gitignore");
    temp.file("a/out/clone/.git", "");
    temp.file("a/out/clone/B.java", "");
    temp.folder("b");
    temp.link("b/ferrocup.toml", "nothing");
    for path in [
        "a/A.java",
        "a/notes.txt",
        "b/C.java",
        "b/c/D.java",
        "E.java",
    ] {
        temp.file(path, "");
    }
    let gitignore = FactsError {
        path: "a/.gitignore".to_owned(),
        kind: FactsErrorKind::Gitignore(ReadFailure::WrongKind),
    };
    let ferrocup_toml = FactsError {
        path: "b/ferrocup.toml".to_owned(),
        kind: FactsErrorKind::Configuration(ReadFailure::WrongKind),
    };
    // The folder in the place of the file is an entry too.
    let expected = [
        ("a/.gitignore", &gitignore),
        ("a/A.java", &gitignore),
        ("a/notes.txt", &gitignore),
        ("a/out", &gitignore),
        ("b/C.java", &ferrocup_toml),
        ("b/c", &ferrocup_toml),
    ]
    .map(|(path, error)| (path.to_owned(), WalkErrorKind::Facts(error.clone())));
    let (files, errors) = walk(&temp, &temp.workspace(), &[""]);
    assert_eq!(files, ["E.java"]);
    assert_eq!(errors, expected);
    // A named file gets the same.
    let (files, errors) = walk(&temp, &temp.workspace(), &["a/notes.txt"]);
    assert_eq!(files, [""; 0]);
    assert_eq!(errors, expected[2..3]);
}

#[cfg(unix)]
#[test]
fn a_walk_passes_over_a_pipe() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.pipe("A.java");
    check(&temp, &[""], &[]);
}

#[cfg(unix)]
#[test]
fn a_folder_that_can_be_listed_and_not_entered_is_an_error_for_each_entry() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    let file = temp.file("a/A.java", "");
    let Some(_folder) = crate::temp::Without::permissions(&temp.path("a"), 0o444) else {
        return;
    };
    let workspace = temp.workspace();
    let (files, errors) = walk(&temp, &workspace, &[""]);
    assert_eq!(files, [""; 0]);
    let error = FactsError {
        path: "a".to_owned(),
        kind: FactsErrorKind::Folder(ReadFailure::PermissionDenied),
    };
    assert_eq!(
        errors,
        [("a/A.java".to_owned(), WalkErrorKind::Facts(error.clone()))]
    );
    // Named, the folder has no facts itself, so it is not walked.
    let (_, errors) = walk(&temp, &temp.workspace(), &["a"]);
    let itself = ("a".to_owned(), WalkErrorKind::Facts(error.clone()));
    assert_eq!(errors, [itself]);
    // The answer is the same whichever was asked first.
    assert_eq!(workspace.facts(&file, Kind::File), Err(error));
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_listed_is_an_error_and_the_walk_goes_on() {
    let temp = Temp::new();
    temp.file("ferrocup.toml", toml(17));
    temp.file("a/A.java", "");
    temp.file("b/B.java", "");
    // It can be entered, so a file in it can be named.
    let Some(_folder) = crate::temp::Without::permissions(&temp.path("a"), 0o311) else {
        return;
    };
    let (files, errors) = walk(&temp, &temp.workspace(), &[""]);
    assert_eq!(files, ["b/B.java"]);
    let error = WalkErrorKind::Folder(ReadFailure::PermissionDenied);
    assert_eq!(errors, [("a".to_owned(), error)]);
    check(&temp, &["a/A.java"], &["a/A.java"]);
}

#[test]
fn a_walk_can_be_shared_out_to_threads() {
    fn check(_: impl Iterator + Send) {}
    check(Temp::new().workspace().walk(&[]));
}

/// What a random tree has in one folder.
#[derive(Clone, Debug)]
struct Folder {
    path: Vec<&'static str>,
    files: Vec<&'static str>,
    git: Option<bool>,
    gitignore: Option<Vec<&'static str>>,
    ferrocup_toml: Option<Vec<&'static str>>,
}

fn folder() -> impl Strategy<Value = Folder> {
    let names = select(vec!["a", "b", "out", ".git", "x.java"]);
    let files = select(vec!["A.java", "B.java", "notes.txt"]);
    let patterns = || {
        let lines = vec![
            "a/", "out", "/b", "*.java", "!A.java", "!*.java", "A.java", "b/A.java", "/a/b/",
            "a/**", "!out/", "x.java",
        ];
        vec(select(lines), 0..4)
    };
    (
        vec(names, 0..4),
        vec(files, 0..4),
        weighted(0.2, any::<bool>()),
        weighted(0.4, patterns()),
        weighted(0.3, patterns()),
    )
        .prop_map(|(path, files, git, gitignore, ferrocup_toml)| Folder {
            path,
            files,
            git,
            gitignore,
            ferrocup_toml,
        })
}

/// Makes the tree. Where two parts of it want one path, the first has it.
fn make(temp: &Temp, folders: &[Folder]) {
    for folder in folders {
        let path = folder.path.join("/");
        if fs::create_dir_all(temp.path(&path).as_path()).is_err() {
            continue;
        }
        let make = |name: &str, text: &str| {
            let path = temp.path(&format!("{path}/{name}"));
            if !path.as_path().exists() {
                fs::write(path.as_path(), text).unwrap();
            }
        };
        for name in &folder.files {
            make(name, "");
        }
        match folder.git {
            Some(true) => make(".git", ""),
            Some(false) => drop(fs::create_dir(temp.path(&format!("{path}/.git")).as_path())),
            None => {}
        }
        if let Some(lines) = &folder.gitignore {
            make(".gitignore", &lines.join("\n"));
        }
        if let Some(entries) = &folder.ferrocup_toml {
            make(
                "ferrocup.toml",
                &(toml(17) + &format!("exclude = {entries:?}\n")),
            );
        }
    }
}

/// What leaves out `path`, when its settings and its root are looked for from the folder `from` up.
/// It is written here again, in the plainest way, to compare the crate with.
fn left_out_from(top: &Path, from: &Path, path: &FilePath, kind: Kind) -> LeftOut {
    let matched = |path: &Path| FilePath::new(path, None).unwrap().matched();
    let folders: Vec<&Path> = from
        .ancestors()
        .take_while(|folder| folder.starts_with(top))
        .collect();
    let holds = |name: &str| {
        let mut folders = folders.iter();
        folders.find(|folder| folder.join(name).exists()).copied()
    };
    let settings = holds("ferrocup.toml").map(|folder| {
        let bytes = fs::read(folder.join("ferrocup.toml")).unwrap();
        let file = read(&SourceText::from_bytes(bytes).unwrap());
        (matched(folder), file.settings().unwrap().clone())
    });
    let root = holds(".git").or(holds("ferrocup.toml"));
    let mut lists: Vec<(TextPath, PatternList)> = Vec::new();
    for folder in path.as_path().ancestors().skip(1) {
        if root.is_some_and(|root| folder.starts_with(root)) {
            // What is inside a `.git` folder says nothing.
            if Some(folder) != root && folder.ends_with(".git") {
                lists.clear();
            } else if let Ok(bytes) = fs::read(folder.join(".gitignore")) {
                lists.push((matched(folder), PatternList::from_gitignore(&bytes)));
            }
        }
    }
    lists.reverse();
    let lists: Vec<_> = lists.iter().map(|(folder, list)| (folder, list)).collect();
    let settings = settings.as_ref().map(|(folder, set)| (folder, set));
    left_out(settings, &path.matched(), kind, &lists)
}

/// Every file in and below `folder`, and whether a walk from the top gets to it.
fn all_files(folder: &Path, is_reached: bool, top: &Path, files: &mut Vec<(FilePath, bool)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let path = FilePath::new(&entry.path(), None).unwrap();
        if entry.file_type().unwrap().is_dir() {
            let is_entered = is_reached
                && entry.file_name() != ".git"
                && left_out_from(top, folder, &path, Kind::Folder) == LeftOut::default();
            all_files(path.as_path(), is_entered, top, files);
        } else {
            files.push((path, is_reached));
        }
    }
}

/// The path of every file at and below `folder`, also through links. A link can lead back up, so this
/// goes only `depth` folders down.
fn files_through_links(folder: &Path, depth: usize, files: &mut Vec<FilePath>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            files.push(FilePath::new(&path, None).unwrap());
        } else if path.is_dir() && depth > 0 {
            files_through_links(&path, depth - 1, files);
        }
    }
}

/// The files that a walk of `start` gives, with nothing above `top` looked at.
fn walked(top: &FilePath, start: &FilePath) -> BTreeSet<String> {
    let workspace = Workspace::new(None).looking_no_higher_than(top.clone());
    let found = workspace.walk(std::slice::from_ref(start));
    found.map(|found| found.unwrap().path.shown(None)).collect()
}

proptest! {
    #![proptest_config(Config { failure_persistence: None, ..Config::default() })]

    /// A walk gives exactly the files that their facts do not leave out, but for those below a
    /// folder that is left out or named `.git`.
    #[test]
    fn a_walk_and_the_facts_agree(folders in vec(folder(), 1..8)) {
        let temp = Temp::new();
        make(&temp, &folders);
        let workspace = temp.workspace();
        let top = temp.path("");
        let mut files = Vec::new();
        all_files(top.as_path(), true, top.as_path(), &mut files);
        let mut expected = BTreeSet::new();
        for (path, is_reached) in &files {
            // A workspace of its own learns the folders in another order than a walk does.
            let alone = temp.workspace();
            let facts = alone.facts(path, Kind::File).unwrap();
            let folder = path.as_path().parent().unwrap();
            let left_out = left_out_from(top.as_path(), folder, path, Kind::File);
            prop_assert_eq!(&facts.left_out, &left_out, "{:?}", path);
            if *is_reached && left_out == LeftOut::default() {
                expected.insert(workspace.shown(path));
            }
        }
        let (found, errors) = walk(&temp, &workspace, &[""]);
        prop_assert_eq!(errors, []);
        prop_assert_eq!(found, expected.into_iter().collect::<Vec<_>>());
    }

    /// Of the files that are not left out, exactly those that a walk misses are said to be missed,
    /// whichever folder is the current one.
    #[test]
    fn a_walk_misses_exactly_the_files_that_are_said_to_be_missed(
        folders in vec(folder(), 1..6),
        links in vec(
            (
                select(vec!["", "a", "out", "a/b"]),
                select(vec!["l", "L.java", "b"]),
                select(vec!["", "a", "b", "out/a", ".git", "a/A.java", "B.java", "nothing"]),
            ),
            0..4,
        ),
    ) {
        let temp = Temp::new();
        make(&temp, &folders);
        for (folder, name, target) in links {
            let link = temp.path(&format!("{folder}/{name}"));
            let is_free = link.as_path().symlink_metadata().is_err();
            if temp.path(folder).as_path().is_dir() && is_free {
                temp.link(&format!("{folder}/{name}"), target);
            }
        }
        let top = temp.path("");
        let mut files = Vec::new();
        files_through_links(top.as_path(), 4, &mut files);
        let mut starts = BTreeSet::from([top.as_path().to_path_buf()]);
        starts.extend(files.iter().map(|file| file.as_path().parent().unwrap().to_path_buf()));
        let mut walks = BTreeMap::new();
        for current in &starts {
            let current = FilePath::new(current, None).unwrap();
            let workspace = Workspace::new(Some(current.clone())).looking_no_higher_than(top.clone());
            for file in &files {
                let facts = workspace.facts(file, Kind::File).unwrap();
                let start = if file.as_path().starts_with(current.as_path()) {
                    Some(current.clone())
                } else {
                    facts.settings_from.map(|folder| file.at_or_above(folder).unwrap())
                };
                let is_missed = facts.left_out == LeftOut::default()
                    && start.as_ref().is_some_and(|start| {
                        let walk = walks
                            .entry(start.shown(None))
                            .or_insert_with(|| walked(&top, start));
                        !walk.contains(&file.shown(None))
                    });
                let found = workspace.not_reached(file);
                prop_assert_eq!(found.is_some(), is_missed, "{:?} from {:?}", file, current);
                if let Some(found) = found {
                    prop_assert_eq!(Some(&found.start), start.as_ref());
                    prop_assert!(file.as_path().starts_with(found.at.as_path()));
                    prop_assert_ne!(&found.at, &found.start);
                }
            }
        }
    }
}
