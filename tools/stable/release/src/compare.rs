//! The comparison of the twelve runs: the Check stage.
//!
//! What a run keeps is described in `tools/release-run/run.sh`. Every build has to say the same of the
//! same files, byte for byte, but for two things. The order in which files are reported is not fixed,
//! so the commands on the whole set are compared by their sorted lines. The notices are each build's
//! own.
//!
//! Results that are the same everywhere can still be wrong everywhere, so the exit code of each command
//! is compared with the right one too, and so is what the last check of the formatted files says. Each
//! file of the copy that was formatted in place is compared with what the same run made of it alone, or
//! with the file of the set when `ferr` has to leave it as it is.

use std::collections::BTreeMap;
use std::path::Path;

use crate::notices;
use crate::runs::{self, Kept, PRINTED_LICENSES};

/// The files of the set that `ferr` reports, and leaves as they are.
const REPORTED: [&str; 2] = ["java-25/ByteOrderMark.java", "java-25/SyntaxError.java"];
/// The file of the set that a `.gitignore` file leaves out.
const LEFT_OUT: &str = "java-25/Generated.java";

/// The commands on the whole set. Each of them finds the files that are reported.
const ON_THE_SET: [&str; 3] = ["check", "format", CHECK_FORMATTED];
/// The check of the files that the command before it formatted.
const CHECK_FORMATTED: &str = "check-formatted";

/// Compares the runs of the release of `version`, and gives everything that is wrong. `root` is the
/// repository, and `runs` has what each run kept by the name of the run.
pub(crate) fn compare(
    version: &str,
    root: &Path,
    runs: &BTreeMap<String, Kept>,
) -> Result<Vec<String>, String> {
    let mut problems: Vec<String> = Vec::new();
    for name in runs::names().filter(|name| !runs.contains_key(name)) {
        problems.push(format!("there is no run {name}"));
    }
    for name in runs.keys() {
        if runs::target(name).is_none() {
            problems.push(format!("{name} is not a run of a release"));
        }
    }

    let set = runs::kept(&root.join("tools/release-run/project"))?;
    let codes = codes(&set);
    let expected: Vec<String> = codes
        .keys()
        .flat_map(|name| ["out", "err", "code"].map(|part| format!("{name}.{part}")))
        .chain(set.keys().map(|path| format!("files/{path}")))
        .collect();
    let runs: BTreeMap<&str, &Kept> = runs
        .iter()
        .filter(|(name, _)| runs::target(name).is_some())
        .map(|(name, kept)| (name.as_str(), kept))
        .collect();
    for (run, kept) in &runs {
        for path in kept.keys().filter(|path| !expected.contains(path)) {
            problems.push(format!("{run}: {path} is not a file that a run keeps"));
        }
    }

    for path in &expected {
        let mut found: Vec<(&str, Vec<u8>)> = Vec::new();
        for (run, kept) in &runs {
            let Some(bytes) = kept.get(path) else {
                problems.push(format!("{run}: {path} is missing"));
                continue;
            };
            match comparable(run, root, path, bytes) {
                Ok(comparable) => found.push((run, comparable)),
                Err(problem) => problems.push(format!("{run}: {problem}")),
            }
        }
        // What most runs gave is right, so that the few are named.
        let count = |bytes: &[u8]| found.iter().filter(|(_, other)| other == bytes).count();
        let Some((most, right)) = found.iter().rev().max_by_key(|(_, bytes)| count(bytes)) else {
            continue;
        };
        for (run, bytes) in found.iter().filter(|(_, bytes)| bytes != right) {
            problems.push(format!(
                "{run}: {path} is not what the run {most} kept: {}",
                difference(bytes, right)
            ));
        }
        let whole = runs.get(most).and_then(|kept| kept.get(path));
        let wrong = whole.and_then(|bytes| wrong_everywhere(version, path, &codes, bytes, &set));
        problems.extend(wrong.map(|wrong| format!("{most}: {wrong}")));

        if let Some(file) = path.strip_prefix("files/") {
            // A run that differs in one of the two sides is named above, so one that agrees is enough.
            let mut of_most = found
                .iter()
                .filter(|(_, bytes)| bytes == right)
                .filter_map(|(run, _)| runs.get(run));
            if !of_most.any(|kept| left(file, kept, &set) == Some(right)) {
                let what = if is_formatted(file) {
                    "what the same run kept of the file alone"
                } else {
                    "the file of the set, which `ferr` leaves as it is"
                };
                problems.push(format!("{most}: {path} is not {what}"));
            }
        }
    }
    Ok(problems)
}

/// The exit code that each command has to end with, by the name under which a run keeps it.
fn codes(set: &Kept) -> BTreeMap<String, u8> {
    let alone = java_files(set).map(|file| {
        let code = if REPORTED.contains(&file) { 3 } else { 0 };
        (format!("alone/{file}"), code)
    });
    let on_nothing = ["version", "help", "licenses", "config", "config-left-out"];
    on_nothing
        .map(|name| (name.to_owned(), 0))
        .into_iter()
        .chain(ON_THE_SET.map(|name| (name.to_owned(), 3)))
        .chain(alone)
        .collect()
}

fn is_java(file: &str) -> bool {
    Path::new(file)
        .extension()
        .is_some_and(|extension| extension == "java")
}

fn java_files(set: &Kept) -> impl Iterator<Item = &str> {
    set.keys().map(String::as_str).filter(|file| is_java(file))
}

/// Whether `ferr` formats a file of the set.
fn is_formatted(file: &str) -> bool {
    is_java(file) && file != LEFT_OUT && !REPORTED.contains(&file)
}

/// What the command that formats in place has to leave of a file of the set, by what the same run
/// `kept` of the file alone.
fn left<'a>(file: &str, kept: &'a Kept, set: &'a Kept) -> Option<&'a Vec<u8>> {
    if is_formatted(file) {
        kept.get(&format!("alone/{file}.out"))
    } else {
        set.get(file)
    }
}

/// What has to be the same in every run, of one file that a run kept.
fn comparable(run: &str, root: &Path, path: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    if path == PRINTED_LICENSES {
        let target = runs::target(run).ok_or_else(|| format!("{run} is not a run of a release"))?;
        return Ok(notices::before_the_list(target, root, bytes)?.to_vec());
    }
    let any_order = ON_THE_SET.iter().any(|name| {
        path.strip_prefix(name)
            .is_some_and(|part| part == ".out" || part == ".err")
    });
    if any_order {
        let mut lines: Vec<&[u8]> = bytes.split_inclusive(|byte| *byte == b'\n').collect();
        lines.sort_unstable();
        return Ok(lines.concat());
    }
    Ok(bytes.to_vec())
}

/// Where two outputs differ first, in short.
fn difference(bytes: &[u8], right: &[u8]) -> String {
    let lines = |bytes: &[u8]| -> Vec<String> {
        bytes
            .split_inclusive(|byte| *byte == b'\n')
            .map(|line| String::from_utf8_lossy(line).into_owned())
            .collect()
    };
    let (found, right) = (lines(bytes), lines(right));
    let at = found
        .iter()
        .zip(&right)
        .take_while(|(one, other)| one == other)
        .count();
    let shown = |lines: &[String]| {
        lines.get(at).map_or_else(
            || "nothing".to_owned(),
            |line| format!("{:?}", line.chars().take(200).collect::<String>()),
        )
    };
    format!(
        "line {} is {} and not {}",
        at + 1,
        shown(&found),
        shown(&right)
    )
}

/// What is wrong with a file that most runs kept, where the right one is known.
fn wrong_everywhere(
    version: &str,
    path: &str,
    codes: &BTreeMap<String, u8>,
    bytes: &[u8],
    set: &Kept,
) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    if let Some(code) = path.strip_suffix(".code").and_then(|name| codes.get(name)) {
        return (text != format!("{code}\n"))
            .then(|| format!("{path} is {:?}, and has to be {code}", text.trim_end()));
    }
    match path {
        "version.out" => (text != format!("ferr {version}\n"))
            .then(|| format!("`ferr --version` printed {text:?}, and not the version {version}")),
        "check-formatted.out" => (!text.is_empty())
            .then(|| format!("a file that `ferr` formatted would change again: {text:?}")),
        "check-formatted.err" => {
            let mut reported: Vec<&str> = text
                .lines()
                .filter_map(|line| line.split_once(": error: "))
                // The place of the error, when it has one, is after the path.
                .filter_map(|(place, _)| place.split(':').next())
                .collect();
            reported.sort_unstable();
            let formatted = set.keys().filter(|file| is_formatted(file)).count();
            let summary = format!(
                "0 files would change, {formatted} already formatted, {} reported",
                REPORTED.len()
            );
            (reported != REPORTED || text.lines().last() != Some(&summary)).then(|| {
                format!(
                    "the check of the formatted files did not find {REPORTED:?} alone: {text:?}"
                )
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::TARGETS;
    use crate::testing::Folder;

    const FORMATTED: &str = "java-8/A.java";

    /// A repository, and what the twelve runs kept.
    struct Made {
        root: Folder,
        runs: BTreeMap<String, Kept>,
    }

    impl Made {
        fn new() -> Self {
            let root = Folder::new();
            root.file("LICENSE-MIT", "the MIT license\n");
            root.file("LICENSE-APACHE", "the Apache license\n");
            for target in TARGETS {
                let list = format!("notices for {target}\n");
                root.file(&format!("crates/ferrocup_cli/notices/{target}.txt"), list);
            }
            let set = [
                "java-8/ferrocup.toml",
                FORMATTED,
                LEFT_OUT,
                REPORTED[0],
                REPORTED[1],
            ];
            for path in set {
                root.file(&format!("tools/release-run/project/{path}"), "text");
            }
            let mut runs = BTreeMap::new();
            for (index, run) in runs::names().enumerate() {
                let mut kept = Kept::new();
                let mut keep = |path: &str, text: &str| {
                    kept.insert(path.to_owned(), text.as_bytes().to_vec());
                };
                let mut said = |name: &str, code: u8, out: &str, err: &str| {
                    keep(&format!("{name}.code"), &format!("{code}\n"));
                    keep(&format!("{name}.out"), out);
                    keep(&format!("{name}.err"), err);
                };
                said("version", 0, "ferr 1.2.0\n", "");
                said("help", 0, "Usage\n", "");
                let target = runs::target(&run).unwrap();
                let licenses =
                    format!("the MIT license\n\nthe Apache license\n\nnotices for {target}\n");
                said("licenses", 0, &licenses, "");
                said("config", 0, "left-out = false\n", "");
                said("config-left-out", 0, "left-out = true\n", "");
                said(&format!("alone/{FORMATTED}"), 0, "text\n", "");
                said(&format!("alone/{LEFT_OUT}"), 0, "text", "");
                let reports = REPORTED.map(|path| format!("{path}: error: it has a problem\n\n"));
                for (path, report) in REPORTED.iter().zip(&reports) {
                    said(&format!("alone/{path}"), 3, "", report);
                }
                // The order in which files are reported is another in every other run.
                let [one, other] = &reports;
                let reports = if index % 2 == 0 {
                    format!("{one}{other}")
                } else {
                    format!("{other}{one}")
                };
                let summary = |what: &str| format!("{reports}{what}, 2 reported\n");
                let summary = [
                    "1 files would change, 0 already formatted",
                    "1 files written, 0 already formatted",
                    "0 files would change, 1 already formatted",
                ]
                .map(summary);
                said("check", 3, &format!("{FORMATTED}\n"), &summary[0]);
                said("format", 3, "", &summary[1]);
                said(CHECK_FORMATTED, 3, "", &summary[2]);
                for path in set {
                    // Only the file that is formatted is another one than in the set.
                    let left = if path == FORMATTED { "text\n" } else { "text" };
                    keep(&format!("files/{path}"), left);
                }
                runs.insert(run, kept);
            }
            Self { root, runs }
        }

        fn problems(&self) -> Vec<String> {
            compare("1.2.0", self.root.path(), &self.runs).unwrap()
        }

        /// Changes a file of one run.
        fn change(&mut self, run: &str, path: &str, change: impl Fn(&mut Vec<u8>)) {
            change(self.runs.get_mut(run).unwrap().get_mut(path).unwrap());
        }
    }

    #[test]
    fn runs_that_gave_the_same_pass() {
        assert_eq!(Made::new().problems(), [""; 0]);
    }

    #[test]
    fn there_are_exactly_the_twelve_runs() {
        for run in runs::names() {
            let mut made = Made::new();
            let kept = made.runs.remove(&run).unwrap();
            assert_eq!(made.problems(), [format!("there is no run {run}")]);
            made.runs.insert("another".to_owned(), kept);
            assert_eq!(
                made.problems(),
                [
                    format!("there is no run {run}"),
                    "another is not a run of a release".to_owned()
                ]
            );
        }
    }

    /// One byte that differs in any file of any run is found, and the run that has it is named.
    #[test]
    fn a_byte_that_differs_is_found_wherever_it_is() {
        let paths: Vec<String> = Made::new().runs[TARGETS[0]].keys().cloned().collect();
        for (index, path) in paths.iter().enumerate() {
            for run in [
                runs::names().nth(index % 12).unwrap(),
                runs::names().next().unwrap(),
            ] {
                let mut made = Made::new();
                made.change(&run, path, |bytes| bytes.push(b'!'));
                let problems = made.problems();
                assert_eq!(problems.len(), 1, "{path}: {problems:?}");
                assert!(problems[0].starts_with(&format!("{run}: ")), "{problems:?}");

                let mut made = Made::new();
                made.runs.get_mut(&run).unwrap().remove(path);
                assert_eq!(made.problems(), [format!("{run}: {path} is missing")]);
            }
        }
    }

    #[test]
    fn a_file_that_no_command_makes_is_found() {
        let mut made = Made::new();
        let kept = made.runs.get_mut(TARGETS[2]).unwrap();
        kept.insert("files/java-8/B.java".to_owned(), Vec::new());
        assert_eq!(
            made.problems(),
            [format!(
                "{}: files/java-8/B.java is not a file that a run keeps",
                TARGETS[2]
            )]
        );
    }

    #[test]
    fn a_difference_is_shown_in_short() {
        let mut made = Made::new();
        made.change(TARGETS[1], "help.out", |bytes| {
            bytes.extend_from_slice(b"more\n");
        });
        made.change(TARGETS[3], "help.out", |bytes| bytes.insert(5, b'\r'));
        let first = runs::names().next().unwrap();
        assert_eq!(
            made.problems(),
            [
                format!(
                    "{}: help.out is not what the run {first} kept: line 2 is \"more\\n\" and not nothing",
                    TARGETS[1]
                ),
                format!(
                    "{}: help.out is not what the run {first} kept: line 1 is \"Usage\\r\\n\" and not \"Usage\\n\"",
                    TARGETS[3]
                ),
            ]
        );
    }

    /// Only the two runs of one Linux build print the same notices.
    #[test]
    fn a_run_that_prints_the_notices_of_another_build_is_found() {
        let mut made = Made::new();
        let other = made.runs[TARGETS[1]][PRINTED_LICENSES].clone();
        made.change(TARGETS[0], PRINTED_LICENSES, |bytes| {
            bytes.clone_from(&other);
        });
        let problems = made.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("is not the two licenses and then its list"),
            "{problems:?}"
        );
    }

    /// What comes before the list is the same in every run.
    #[test]
    fn a_byte_before_the_list_is_found() {
        let mut made = Made::new();
        made.change(TARGETS[2], PRINTED_LICENSES, |bytes| bytes.insert(0, b'!'));
        let problems = made.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with(&format!("{}: ", TARGETS[2])),
            "{problems:?}"
        );
    }

    /// The runs agree, and what they gave is wrong.
    #[test]
    fn what_is_wrong_in_every_run_is_found() {
        for (path, text, why) in [
            ("version.out", "ferr 1.2.1\n", "not the version 1.2.0"),
            ("version.out", "ferr 1.2.0\nmore\n", "not the version 1.2.0"),
            ("help.code", "101\n", "has to be 0"),
            ("format.code", "0\n", "has to be 3"),
            ("check-formatted.code", "2\n", "has to be 3"),
            ("alone/java-25/SyntaxError.java.code", "0\n", "has to be 3"),
            (
                "check-formatted.out",
                "java-8/A.java\n",
                "would change again",
            ),
            ("check-formatted.err", "", "did not find"),
            (
                "check-formatted.err",
                "java-25/ByteOrderMark.java: error: a\n\n0 files would change, 1 already formatted, 2 reported\n",
                "did not find",
            ),
            (
                "check-formatted.err",
                "java-25/ByteOrderMark.java: error: a\njava-25/SyntaxError.java:1:2: error: b\n\n1 files would change, 0 already formatted, 2 reported\n",
                "did not find",
            ),
            (
                "files/java-8/A.java",
                "",
                "is not what the same run kept of the file alone",
            ),
            (
                "alone/java-8/A.java.out",
                "",
                "is not what the same run kept of the file alone",
            ),
            (
                "files/java-25/SyntaxError.java",
                "changed",
                "is not the file of the set",
            ),
            (
                "files/java-25/ByteOrderMark.java",
                "",
                "is not the file of the set",
            ),
            (
                "files/java-25/Generated.java",
                "changed",
                "is not the file of the set",
            ),
            (
                "files/java-8/ferrocup.toml",
                "",
                "is not the file of the set",
            ),
        ] {
            let mut made = Made::new();
            for run in runs::names() {
                made.change(&run, path, |bytes| *bytes = text.as_bytes().to_vec());
            }
            let problems = made.problems();
            assert_eq!(problems.len(), 1, "{path}: {problems:?}");
            assert!(problems[0].contains(why), "{problems:?}");
        }
    }
}
