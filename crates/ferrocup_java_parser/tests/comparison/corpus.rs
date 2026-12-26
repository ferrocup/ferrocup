//! Compares Ferrocup with javac on the corpus. It needs the fetched files and what the javac of each
//! version gave for them, so the default tests skip it, and `just javac-corpus` runs it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{env, fs, thread};

use ferrocup_java_parser::parse;
use ferrocup_java_syntax::{SyntaxKind, SyntaxNode, SyntaxToken};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

use crate::broken::broken;
use crate::{COMPARED_VERSIONS, Outcome, PINS, Report, StoppedBy, answers, compare, print};

/// The folder that an environment variable names.
fn folder(variable: &str) -> PathBuf {
    let path = env::var_os(variable);
    PathBuf::from(path.unwrap_or_else(|| panic!("`just javac-corpus` sets {variable}")))
}

/// Compares files with what each javac gave for them. `files` has the folder of those of a version and
/// the list of their paths. The answers of a version are in a file that ends in its number.
fn compare_all(answers: &Path, files: impl Fn(u8) -> (PathBuf, String) + Sync) {
    let mut given: Vec<u8> = fs::read_dir(answers)
        .expect("the folder of the answers")
        .map(|file| file.expect("a file").file_name().into_string())
        .filter_map(|name| name.ok()?.strip_prefix("answers-")?.parse().ok())
        .collect();
    given.sort_unstable();
    // The recipe has the versions too, and none that it asks for may go without a comparison.
    assert_eq!(given, COMPARED_VERSIONS);

    let results = thread::scope(|scope| {
        let files = &files;
        let start = |number| {
            scope.spawn(move || {
                let (folder, list) = files(number);
                compare_at(number, &folder, &list, answers)
            })
        };
        let versions = COMPARED_VERSIONS.map(start);
        versions.map(|version| version.join().expect("a comparison that ends"))
    });
    let mut reports = BTreeMap::new();
    let mut failures = Vec::new();
    for (number, (report, failed)) in COMPARED_VERSIONS.into_iter().zip(results) {
        reports.insert(JavaVersion::new(number).expect("a version"), report);
        failures.extend(failed);
    }
    print(&reports);
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
    // A run that compared nothing has not passed.
    assert!(reports.values().all(|report| report.agreed > 0));
}

/// What the comparison at one version comes to, and each file on which the two sides part.
fn compare_at(number: u8, files: &Path, list: &str, answers: &Path) -> (Report, Vec<String>) {
    let mut report = Report::default();
    let mut failures = Vec::new();
    let pins = fs::read_to_string(PINS).expect("the JDKs");
    let answers = answers.join(format!("answers-{number}"));
    let answers = fs::read_to_string(&answers).expect("the answers of each version");
    let answers = answers::read(&answers);
    // javac was asked about each of the files, in this order.
    assert!(answers.iter().map(|(path, _)| *path).eq(list.lines()));
    for (path, answer) in &answers {
        assert_eq!(answer.version.number(), number);
        let pin = format!("{number} {}", answer.jdk);
        assert!(pins.lines().any(|line| line == pin), "{pin}");
        let bytes = fs::read(files.join(path)).expect(path);
        let outcome = compare(&bytes, answer);
        // Either a mistake in what the lexer reads, or one that the hand-written inputs have to show.
        if let Outcome::Agrees {
            stopped_by: Some(side @ (StoppedBy::Ferrocup | StoppedBy::Javac)),
            ..
        } = outcome
        {
            failures.push(format!(
                "{path} at Java {number}: only the lexer of {side:?} has an error in a token"
            ));
        }
        // So far none is, and one that begins to be is not compared any more.
        if let Outcome::LeftOut(reason) = outcome {
            failures.push(format!("{path} at Java {number} is left out: {reason}"));
        }
        if let Err(difference) = report.add(outcome) {
            failures.push(format!("{path} at Java {number}: {difference}"));
        }
    }
    (report, failures)
}

/// Says which kinds of token and of node no file has, so which syntax the corpus cannot show.
fn print_missing(files: &Path, list: &str) {
    let mut missing: BTreeSet<_> = SyntaxKind::ALL.iter().copied().collect();
    for path in list.lines() {
        let bytes = fs::read(files.join(path)).expect(path);
        let Ok(text) = SourceText::from_bytes(bytes) else {
            continue;
        };
        let parsed = parse(&Arc::new(text), JavaVersion::NEWEST).expect(path);
        let nodes = parsed.tree.root().descendants().map(SyntaxNode::kind);
        for kind in nodes.chain(parsed.tree.tokens().map(SyntaxToken::kind)) {
            missing.remove(&kind);
        }
    }
    println!("no file has: {missing:?}");
}

#[test]
#[ignore = "needs the corpus, and the answers of javac"]
fn every_file_of_the_corpus_is_read_as_the_javac_of_each_version_reads_it() {
    let corpus = folder("FERROCUP_CORPUS");
    let list = fs::read_to_string(corpus.join("files.txt")).expect("the list of the files");
    print_missing(&corpus, &list);
    compare_all(&folder("FERROCUP_JAVAC_OUTPUT"), |_| {
        (corpus.clone(), list.clone())
    });
}

/// Writes the broken files of each version into a folder of its number, and a list of them beside it.
#[test]
#[ignore = "needs the corpus"]
fn a_broken_file_is_made_from_every_file_of_the_corpus() {
    let corpus = folder("FERROCUP_CORPUS");
    let output = folder("FERROCUP_JAVAC_OUTPUT");
    let list = fs::read_to_string(corpus.join("files.txt")).expect("the list of the files");
    for version in COMPARED_VERSIONS {
        let folder = output.join(version.to_string());
        let mut made = String::new();
        let mut without = 0;
        for path in list.lines() {
            let text = SourceText::from_bytes(fs::read(corpus.join(path)).expect(path)).ok();
            // The first part is the name of the project.
            let (_, inside) = path.split_once('/').expect(path);
            let version = JavaVersion::new(version).expect("a version");
            let Some(broken) = text.and_then(|text| broken(inside, &text, version)) else {
                without += 1;
                continue;
            };
            let place = folder.join(path);
            fs::create_dir_all(place.parent().expect(path)).expect(path);
            fs::write(place, broken).expect(path);
            made.extend([path, "\n"]);
        }
        println!("Java {version}: {} files broken", made.lines().count());
        if without > 0 {
            println!("  {without} have no token, or Ferrocup refuses them before they are lexed");
        }
        fs::write(output.join(format!("files-{version}.txt")), made).expect("the list");
    }
}

#[test]
#[ignore = "needs the broken files, and the answers of javac"]
fn every_broken_file_is_read_as_the_javac_of_each_version_reads_it() {
    let output = folder("FERROCUP_JAVAC_OUTPUT");
    compare_all(&output, |version| {
        let list = fs::read_to_string(output.join(format!("files-{version}.txt")));
        (output.join(version.to_string()), list.expect("the list"))
    });
}
