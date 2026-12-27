//! Checks properties 4 and 5 on every file of the corpus: the result is the same program, and formatting
//! it again changes nothing. It needs the fetched files, so the default tests skip it, and
//! `just format-corpus` runs it. What it counts is held in a snapshot.
#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::disallowed_methods,
    reason = "a check that is asked for, which reads the corpus and says how far it is"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::{env, fs, thread};

use expect_test::expect_file;
use ferrocup_config::FormatterSettings;
use ferrocup_java_format::{format, print_tree};
use ferrocup_java_format_check::kept;
use ferrocup_java_parser::{STACK_SIZE, parse};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, apply_edits};

/// What became of one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    /// It is formatted already.
    Same,
    Changed,
    /// It has a syntax error at this Java version, so it is left as it is.
    Reported,
}

/// Formats a file and checks the result, or says what is wrong with it.
fn check(
    bytes: Vec<u8>,
    version: JavaVersion,
    settings: &FormatterSettings,
) -> Result<Outcome, String> {
    let read = |text| parse(&Arc::new(text), version).map_err(|bug| format!("{bug:?}"));
    let text = SourceText::from_bytes(bytes).map_err(|error| error.to_string())?;
    let before = read(text)?;
    if !before.errors.is_empty() {
        return Ok(Outcome::Reported);
    }
    let before = before.tree;
    let edits = format(&before, settings).map_err(|error| format!("{error:?}"))?;
    let result = apply_edits(before.text().as_str(), &edits).map_err(|error| error.to_string())?;
    let printed = print_tree(&before, settings).map_err(|error| format!("{error:?}"))?;
    if printed.text() != result {
        return Err("the edits do not give what was printed".to_owned());
    }
    let after = read(SourceText::from_string(result).map_err(|error| error.to_string())?)?;
    // New braces that nest a file deeper than the parser reads are an error here too.
    if let Some(error) = after.errors.first() {
        return Err(format!("the result has a syntax error: {error:?}"));
    }
    kept(&before, &after.tree, settings).map_err(|difference| difference.to_string())?;
    let again = format(&after.tree, settings).map_err(|error| format!("{error:?}"))?;
    if let Some(edit) = again.first() {
        return Err(format!(
            "formatting the result changes it, first with {edit:?}"
        ));
    }
    Ok(if edits.is_empty() {
        Outcome::Same
    } else {
        Outcome::Changed
    })
}

/// The options that the files are formatted with, each with a name.
fn all_settings() -> [(&'static str, FormatterSettings); 4] {
    let default = FormatterSettings::default;
    let no_rewrites = FormatterSettings {
        sort_imports: false,
        remove_unused_imports: false,
        reorder_modifiers: false,
        reflow_strings: false,
        format_doc_comments: false,
        remove_redundant_semicolons: false,
        remove_empty_annotation_parentheses: false,
        remove_lambda_parameter_parentheses: false,
        sort_module_directives: false,
        add_braces: false,
        uppercase_long_suffix: false,
        sort_doc_tags: false,
        ..default()
    };
    let narrow = FormatterSettings {
        line_width: 40,
        ..default()
    };
    let wide = FormatterSettings {
        indent_width: 4,
        line_width: 140,
        ..default()
    };
    [
        ("the defaults", default()),
        ("no rewrites", no_rewrites),
        ("40 columns", narrow),
        ("an indent of 4 and 140 columns", wide),
    ]
}

/// The outcome of every file, on as many threads as the machine has.
fn outcomes(
    corpus: &Path,
    files: &[&str],
    version: JavaVersion,
    settings: &FormatterSettings,
) -> Vec<Result<Outcome, String>> {
    let next = AtomicUsize::new(0);
    let outcomes = Mutex::new(vec![Err("it was not checked".to_owned()); files.len()]);
    let work = || {
        while let Some((index, file)) = {
            let index = next.fetch_add(1, Ordering::Relaxed);
            files.get(index).map(|file| (index, file))
        } {
            let bytes = fs::read(corpus.join(file)).expect(file);
            let outcome = check(bytes, version, settings);
            *outcomes.lock().unwrap().get_mut(index).expect(file) = outcome;
        }
    };
    let threads = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..threads {
            let thread = thread::Builder::new().stack_size(STACK_SIZE);
            thread.spawn_scoped(scope, work).expect("a thread starts");
        }
    });
    outcomes.into_inner().unwrap()
}

#[test]
#[ignore = "needs the corpus"]
fn every_file_of_the_corpus_keeps_its_program_and_stays_formatted() {
    let corpus = env::var_os("FERROCUP_CORPUS");
    let corpus = PathBuf::from(corpus.expect("`just format-corpus` sets FERROCUP_CORPUS"));
    let list = fs::read_to_string(corpus.join("files.txt")).expect("the list of the files");
    let files: Vec<&str> = list.lines().collect();
    let mut counts = String::new();
    let mut wrong = Vec::new();
    // What a documentation comment is read as differs between these versions.
    for version in [
        JavaVersion::JAVA_8,
        JavaVersion::JAVA_17,
        JavaVersion::NEWEST,
    ] {
        for (name, settings) in all_settings() {
            let title = format!("Java {}, {name}", version.number());
            let outcomes = outcomes(&corpus, &files, version, &settings);
            let count = |outcome| outcomes.iter().filter(|it| **it == Ok(outcome)).count();
            let [changed, same, reported] =
                [Outcome::Changed, Outcome::Same, Outcome::Reported].map(count);
            writeln!(
                counts,
                "{title}: {changed} files changed, {same} formatted already, {reported} with a syntax error"
            )
            .unwrap();
            println!("{title}: done");
            for (file, outcome) in files.iter().zip(outcomes) {
                if let Err(error) = outcome {
                    wrong.push(format!("{file}, {title}: {error}"));
                }
            }
        }
    }
    println!("{counts}");
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    // A run that checked nothing has not passed.
    assert_ne!(files, [""; 0]);
    expect_file![concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/snapshots/corpus.txt"
    )]
    .assert_eq(&counts);
}
