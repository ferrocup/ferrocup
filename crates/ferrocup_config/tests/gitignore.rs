//! The answers that Git gave, asked of the matcher. `gitignore/cases.txt` says what its format is.
#![expect(
    clippy::unwrap_used,
    reason = "a helper that can't read the cases fails the test"
)]

use ferrocup_config::{Kind, PatternList, TextPath, find_match};

const CASES: &str = include_str!("gitignore/cases.txt");

fn without_signs(text: &str) -> String {
    text.replace('\u{2426}', "\u{80}")
        .replace('\u{2400}', "\0")
        .replace('\u{2420}', " ")
        .replace('\u{2409}', "\t")
        .replace('\u{240D}', "\r")
        .replace('\u{240B}', "\u{B}")
        .replace('\u{240C}', "\u{C}")
        .replace('\u{2421}', "\u{7F}")
        .replace('\u{2417}', "\u{FEFF}")
}

/// The folder of a `.gitignore` file and what the file holds.
fn gitignore(part: &str) -> (TextPath, PatternList) {
    let (path, lines) = part.split_once('\n').unwrap();
    let folder = path.strip_suffix(".gitignore").unwrap();
    let folder = folder.strip_suffix('/').unwrap_or(folder);
    let mut text = without_signs(lines);
    if let Some(end) = text.find('\u{2403}') {
        text.truncate(end);
    }
    (
        TextPath::new(folder).unwrap(),
        PatternList::from_gitignore(text.as_bytes()),
    )
}

/// The path in a line, and what the line says of it.
fn answer(line: &str) -> (&str, &str) {
    if let Some(path) = line.strip_prefix("kept ") {
        return (path, "kept");
    }
    let by = line.strip_prefix("ignored ").unwrap();
    let (by, path) = by.split_once(' ').unwrap();
    (path, by)
}

#[test]
fn the_matcher_gives_the_answers_of_git() {
    let mut differences = Vec::new();
    let mut paths = 0;
    // The first part is what comes before the cases.
    for case in CASES.split("\n=== ").skip(1) {
        let (files, answers) = case.split_once("\n+++\n").unwrap();
        let mut files = files.split("\n--- ");
        let name = files.next().unwrap();
        // The cases list the files from the highest folder down.
        let files: Vec<_> = files.map(|file| gitignore(&format!("{file}\n"))).collect();
        let lists: Vec<_> = files.iter().map(|(folder, list)| (folder, list)).collect();
        for line in answers.lines().filter(|line| !line.is_empty()) {
            let (path, expected) = answer(line);
            let path = without_signs(path);
            // On Windows no name holds a backslash, and `globset` reads one as a slash.
            if cfg!(windows) && path.contains('\\') {
                continue;
            }
            let (path, kind) = match path.strip_suffix('/') {
                Some(folder) => (folder, Kind::Folder),
                None => (path.as_str(), Kind::File),
            };
            let found = find_match(&lists, &TextPath::new(path).unwrap(), kind);
            let found = found.map_or("kept".to_owned(), |found| {
                let folder = files[found.list].0.as_str();
                let slash = if folder.is_empty() { "" } else { "/" };
                format!("{folder}{slash}.gitignore:{}", found.entry + 1)
            });
            if found != expected {
                differences.push(format!(
                    "{name}: {path:?}: Git: {expected}, Ferrocup: {found}"
                ));
            }
            paths += 1;
        }
    }
    assert!(paths > 300, "only {paths} paths were read");
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
