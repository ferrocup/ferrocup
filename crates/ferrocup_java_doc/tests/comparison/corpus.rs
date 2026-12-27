//! Compares Ferrocup with the JDK on the documentation comments of the corpus. It needs the fetched files
//! and what the JDK of each version gave for them, so the default tests skip it, and
//! `just doc-comments` runs it. What it counts is held in a snapshot, so that a comment the JDK stops to
//! give a tree for is seen.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::{env, fs, thread};

use expect_test::expect_file;
use ferrocup_java_doc::NESTING_LIMIT;
use ferrocup_text::SourceText;

use crate::{COMPARED_VERSIONS, Report, answers, compare, read};

/// The builds of the JDK that answer.
const PINS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/jdks.txt");

/// The folder that an environment variable names.
fn folder(variable: &str) -> PathBuf {
    let path = env::var_os(variable);
    PathBuf::from(path.unwrap_or_else(|| panic!("`just doc-comments` sets {variable}")))
}

/// What the comparison at one version comes to, how many files the JDK refuses, and each file on which the two sides part.
fn compare_at(version: u8) -> (Report, usize, Vec<String>) {
    let corpus = folder("FERROCUP_CORPUS");
    let list = fs::read_to_string(corpus.join("files.txt")).expect("the list of the files");
    let pins = fs::read_to_string(PINS).expect("the JDKs");
    let answers = folder("FERROCUP_DOC_ANSWERS").join(format!("answers-{version}"));
    let answers = fs::read_to_string(&answers).expect("the answers of each version");
    let mut report = Report::default();
    let mut failures = Vec::new();
    let mut left_out = 0;
    let answers = answers::read(&answers);
    // The JDK was asked about each of the files, in this order.
    assert!(answers.iter().map(|answer| answer.path).eq(list.lines()));
    for answer in &answers {
        assert_eq!(answer.version.number(), version);
        let pin = format!("{version} {}", answer.jdk);
        assert!(pins.lines().any(|line| line == pin), "{pin}");
        if !answer.is_read {
            left_out += 1;
            continue;
        }
        let bytes = fs::read(corpus.join(answer.path)).expect(answer.path);
        let text = Arc::new(SourceText::from_bytes(bytes).expect(answer.path));
        let read = read(&text, answer.version);
        if let Err(difference) = read.and_then(|read| compare(&text, &read, answer, &mut report)) {
            failures.push(format!("{} at Java {version}: {difference}", answer.path));
        }
    }
    (report, left_out, failures)
}

#[test]
#[ignore = "needs the corpus, and the answers of the JDK"]
fn every_comment_of_the_corpus_is_read_as_the_jdk_of_each_version_reads_it() {
    let results = thread::scope(|scope| {
        let versions = COMPARED_VERSIONS.map(|version| scope.spawn(move || compare_at(version)));
        versions.map(|version| version.join().expect("a comparison that ends"))
    });
    let mut failures = Vec::new();
    let mut counts = String::new();
    for (version, (report, left_out, failed)) in COMPARED_VERSIONS.into_iter().zip(results) {
        let mut lines = vec![
            format!("Java {version}: {} comments agree", report.compared),
            format!("  {} of them are Markdown", report.markdown),
            format!("  {} more belong to no declaration", report.unpaired),
            format!("  {} have a problem", report.with_problems),
            format!("  the deepest nests {} levels", report.deepest),
            format!("  {left_out} files are left out, as the JDK refuses them"),
        ];
        let applied = report.applied.iter();
        lines.extend(applied.map(|(difference, count)| format!("  {difference:?}: {count}")));
        writeln!(counts, "{}", lines.join("\n")).expect("a string can be written to");
        // Half the limit is room for code that the corpus has not.
        assert!(report.deepest <= NESTING_LIMIT / 2);
        // A run that compared nothing has not passed.
        assert!(report.compared > 0);
        failures.extend(failed);
    }
    println!("{counts}");
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
    expect_file![concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/snapshots/corpus.txt"
    )]
    .assert_eq(&counts);
}
