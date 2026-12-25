//! What leaves a path out.
#![expect(
    clippy::unwrap_used,
    reason = "a helper that can't build its input fails the test"
)]

use ferrocup_config::{
    ConfigurationHit, FERROCUP_VERSION, GitignoreHit, Kind, LeftOut, PatternList, Settings,
    TextPath, left_out, read,
};
use ferrocup_text::SourceText;
use proptest::prelude::*;

fn path(text: &str) -> TextPath {
    TextPath::new(text).unwrap()
}

/// The settings of a file whose required keys are right.
fn settings(text: &str) -> Settings {
    let text = format!("ferrocup-version = \"{FERROCUP_VERSION}\"\njava-version = 17\n{text}");
    let file = read(&SourceText::from_string(text).unwrap());
    file.settings().unwrap().clone()
}

/// A short form of an answer: the `.gitignore` file with the line, and then the key with the entry.
fn show(left_out: &LeftOut) -> String {
    let mut parts = Vec::new();
    if let Some(GitignoreHit {
        folder,
        line,
        pattern,
    }) = &left_out.by_gitignore
    {
        parts.push(format!("{folder}:{line} {pattern}"));
    }
    match &left_out.by_configuration {
        Some(ConfigurationHit::Exclude(entry)) => parts.push(format!("exclude {}", entry.text())),
        Some(ConfigurationHit::Include) => parts.push("include".to_owned()),
        None => {}
    }
    parts.join(", ")
}

/// Asks about a file, or about a folder when `text` ends with a `/`.
fn ask(
    settings: Option<(&str, &Settings)>,
    gitignores: &[(&str, &PatternList)],
    text: &str,
) -> String {
    let (text, kind) = match text.strip_suffix('/') {
        Some(folder) => (folder, Kind::Folder),
        None => (text, Kind::File),
    };
    let settings = settings.map(|(folder, settings)| (path(folder), settings));
    let settings = settings
        .as_ref()
        .map(|(folder, settings)| (folder, *settings));
    let gitignores: Vec<_> = gitignores
        .iter()
        .map(|(folder, list)| (path(folder), *list))
        .collect();
    let gitignores: Vec<_> = gitignores
        .iter()
        .map(|(folder, list)| (folder, *list))
        .collect();
    show(&left_out(settings, &path(text), kind, &gitignores))
}

#[test]
fn the_defaults_take_every_java_file() {
    let settings = settings("");
    let ask = |text| ask(Some(("p", &settings)), &[], text);
    assert_eq!(ask("p/A.java"), "");
    assert_eq!(ask("p/a/b/A.java"), "");
    assert_eq!(ask("p/A.JAVA"), "include");
    assert_eq!(ask("p/notes.txt"), "include");
    assert_eq!(ask("p/A.java/b"), "");
}

#[test]
fn an_entry_is_relative_to_the_folder_of_its_file() {
    let settings = settings("include = [\"/src/**/*.java\"]\nexclude = [\"/src/gen/\"]\n");
    let ask = |text| ask(Some(("a/p", &settings)), &[], text);
    assert_eq!(ask("a/p/src/A.java"), "");
    assert_eq!(ask("a/p/src/gen/A.java"), "exclude /src/gen/");
    assert_eq!(ask("a/p/x/src/A.java"), "include");
}

#[test]
fn include_is_not_asked_about_a_folder() {
    let settings = settings("exclude = [\"gen/\"]\n");
    let ask = |text| ask(Some(("", &settings)), &[], text);
    assert_eq!(ask("src/"), "");
    assert_eq!(ask("src/gen/"), "exclude gen/");
    assert_eq!(ask("/"), "");
}

#[test]
fn exclude_is_named_before_include() {
    let settings = settings("exclude = [\"!a\", \"*.txt\"]\n");
    let ask = |text| ask(Some(("", &settings)), &[], text);
    assert_eq!(ask("notes.txt"), "exclude *.txt");
    assert_eq!(ask("notes.md"), "include");
}

#[test]
fn an_entry_of_exclude_keeps_its_place() {
    let settings = settings("exclude = [\"gen/\"]\n");
    let answer = left_out(
        Some((&path(""), &settings)),
        &path("gen/A.java"),
        Kind::File,
        &[],
    );
    assert!(matches!(
        answer.by_configuration,
        Some(ConfigurationHit::Exclude(entry)) if entry.range().is_some()
    ));
}

#[test]
fn both_reasons_are_given() {
    let settings = settings("exclude = [\"gen/\"]\n");
    let top = PatternList::from_gitignore(b"# built\nout/\ngen/\n*.txt\n");
    let deeper = PatternList::from_gitignore(b"!*.txt\nB.java\n");
    let gitignores = [("", &top), ("p/a", &deeper)];
    let ask = |text| ask(Some(("p", &settings)), &gitignores, text);
    assert_eq!(ask("p/gen/A.java"), ":3 gen/, exclude gen/");
    assert_eq!(ask("p/out/A.java"), ":2 out/");
    assert_eq!(ask("p/b.txt"), ":4 *.txt, include");
    assert_eq!(ask("p/a/b.txt"), "include");
    assert_eq!(ask("p/a/B.java"), "p/a:2 B.java");
    assert_eq!(ask("p/B.java"), "");
}

#[test]
fn a_path_with_no_settings_is_still_asked_about() {
    let top = PatternList::from_gitignore(b"gen/\n");
    let ask = |text| ask(None, &[("x", &top)], text);
    assert_eq!(ask("x/A.java"), "");
    assert_eq!(ask("x/notes.txt"), "include");
    assert_eq!(ask("x/gen/A.java"), "x:1 gen/");
    assert_eq!(ask("x/gen/"), "x:1 gen/");
    assert_eq!(ask("x/a/"), "");
    // The same whatever folder the paths are relative to.
    assert_eq!(ask("x.java/notes.txt"), "include");
}

/// A few of these make a list whose lines matter to a few of the names.
fn lines() -> impl Strategy<Value = Vec<&'static str>> {
    let line = prop::sample::select(vec![
        "a", "a/", "/a", "!a", "!a/", "b", "!b", "/b/", "a/b", "!a/b", "a/*", "*", "!*", "**/b",
        "a/**", "!*/", "/*", "[ab]", "?", "",
    ]);
    prop::collection::vec(line, 0..5)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2_000, failure_persistence: None, ..ProptestConfig::default() })]

    /// A walk asks about each folder before it looks inside, and a named path is asked about alone.
    #[test]
    fn a_path_and_its_folders_from_the_top_give_one_answer(
        names in prop::collection::vec(prop::sample::select(vec!["a", "b", "c"]), 1..6),
        is_folder in any::<bool>(),
        exclude in lines(),
        top in lines(),
        deeper in lines(),
    ) {
        // A blank entry of `exclude` is a mistake.
        let exclude: Vec<_> = exclude.into_iter().filter(|line| !line.is_empty()).collect();
        let settings = settings(&format!("include = [\"*\"]\nexclude = {exclude:?}\n"));
        let top = PatternList::from_gitignore(top.join("\n").as_bytes());
        let deeper = PatternList::from_gitignore(deeper.join("\n").as_bytes());
        let first = path(names[0]);
        let gitignores = [(&path(""), &top), (&first, &deeper)];
        let ask = |path: &TextPath, kind| left_out(Some((&TextPath::TOP, &settings)), path, kind, &gitignores);

        let mut one_by_one = LeftOut::default();
        for count in 1..=names.len() {
            let kind = if count < names.len() || is_folder { Kind::Folder } else { Kind::File };
            let next = ask(&path(&names[..count].join("/")), kind);
            one_by_one.by_gitignore = one_by_one.by_gitignore.or(next.by_gitignore);
            one_by_one.by_configuration = one_by_one.by_configuration.or(next.by_configuration);
        }
        let kind = if is_folder { Kind::Folder } else { Kind::File };
        prop_assert_eq!(ask(&path(&names.join("/")), kind), one_by_one);
    }
}
