//! Fetches the reference formatter, google-java-format, at the version that `pin.txt` pins, and
//! compares the reference files with what it gives.
//!
//! - With `--fetch` it downloads the formatter with `curl`, checks its SHA-256 against the pinned
//!   one, and keeps it in the build folder of this workspace, which Git ignores. When the pinned
//!   file is there already, nothing is downloaded. The network is used in no other case.
//! - With `--check` it runs the formatter on the input of every case of `ferrocup_java_format`, but for
//!   those of a folder with an option that it has no flag for. It writes nothing, and fails when a
//!   reference file is not what the formatter gives.
//! - With `--record` it writes the reference files.
//! - With `--corpus` it runs both formatters on every file of the fetched corpus, counts how many files
//!   are the same and how many lines differ, and fails when a count is not the one in `corpus.txt`.
//!   With `UPDATE_EXPECT` set it writes that file, which it refuses to do in CI. What the reference
//!   formatter gave is kept in the build folder and used by the next run, unless `afresh` follows.
//!
//! All but the first run the fetched file on the JDK that `JAVA_HOME` names.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::print_stderr,
    reason = "a tool that starts `curl` and Java, reads and writes files, and says what went wrong"
)]

mod cases;
mod compare;
mod corpus;
mod counts;
mod folder;
mod jar;
mod kept;
mod pin;
mod run;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use cases::Folder;
use pin::Pin;
use run::Formatter;

const PIN: &str = "tools/stable/reference/pin.txt";
const CASES: &str = "crates/ferrocup_java_format/tests/cases";

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let done = match arguments.as_slice() {
        [option] if option == "--fetch" => fetch(),
        [option] if option == "--check" => compare(false),
        [option] if option == "--record" => compare(true),
        [option] if option == "--corpus" => compare_corpus(false),
        [option, word] if option == "--corpus" && word == "afresh" => compare_corpus(true),
        _ => {
            eprintln!(
                "usage: ferrocup_tool_reference (--fetch | --check | --record | --corpus [afresh])"
            );
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The root of the repository, and the pin.
fn start() -> Result<(PathBuf, Pin), String> {
    // Cargo says where the package is each time it runs the tool. The place it was compiled in could
    // be another checkout, with a target folder that two share.
    let package = env::var_os("CARGO_MANIFEST_DIR")
        .ok_or("run this tool with `cargo run`, which says where the repository is")?;
    let root = Path::new(&package).join("../../..");
    let text = fs::read_to_string(root.join(PIN))
        .map_err(|error| format!("cannot read {PIN}: {error}"))?;
    let pin = pin::read(&text).map_err(|error| format!("{PIN}: {error}"))?;
    Ok((root, pin))
}

/// The folder of what the reference formatter gave, on the corpus. On macOS it is among the user's caches,
/// so that every checkout uses the same one, and removing a checkout leaves it. Elsewhere it is in the
/// build folder.
fn kept_folder(root: &Path) -> Result<PathBuf, String> {
    if cfg!(target_os = "macos") {
        let home =
            env::var_os("HOME").ok_or("HOME is not set, so there is no folder for caches")?;
        Ok(Path::new(&home).join("Library/Caches/ferrocup/reference-kept"))
    } else {
        Ok(root.join("target/reference-kept"))
    }
}

/// Compares the two formatters on the corpus, says where the differences are, and holds the counts to the
/// ones that are committed. With `is_afresh`, nothing that the reference formatter gave before is used.
fn compare_corpus(is_afresh: bool) -> Result<(), String> {
    let is_set = |name| env::var_os(name).is_some();
    // It is asked first, because the comparison takes a while.
    let writes = counts::writes(is_set("UPDATE_EXPECT"), is_set("CI"))?;
    let (root, pin) = start()?;
    let jar = jar::pinned(&root, &pin)?;
    let formatter = Formatter::new(&pin, &jar)?;
    let folders = corpus::Folders {
        corpus: root.join("target/corpus"),
        out: root.join("target/reference-corpus"),
        kept: kept_folder(&root)?,
    };
    let counts = corpus::compare(&formatter, &folders, is_afresh)?;
    eprint!("{counts}");
    eprintln!("the differences are in target/reference-corpus/differences.diff");
    // The version of Git is not pinned, and another could find other runs of changed lines.
    counts::hold(&root, &counts, writes).map_err(|error| {
        format!(
            "{error}\nThe lines were counted by {}.",
            corpus::git_version()
        )
    })
}

fn fetch() -> Result<(), String> {
    let (root, pin) = start()?;
    jar::fetch(&root, &pin, jar::download)
}

/// Runs the reference formatter on every case, and compares the reference files with what it gives,
/// or writes them.
fn compare(record: bool) -> Result<(), String> {
    let (root, pin) = start()?;
    let jar = jar::pinned(&root, &pin)?;
    let formatter = Formatter::new(&pin, &jar)?;
    let folder = root.join(CASES);
    let (folders, left_out) = cases::read(&folder).map_err(|error| format!("{CASES}: {error}"))?;
    for name in left_out {
        eprintln!("note: {name}: not run, because the formatter has no flag for an option");
    }

    let mut cases = BTreeMap::new();
    let mut outcomes = BTreeMap::new();
    for Folder { flags, cases: some } in &folders {
        let names: Vec<&str> = some.keys().map(String::as_str).collect();
        let inputs: Vec<&str> = some.values().map(|case| case.input.as_str()).collect();
        let given = run::outcomes(&inputs, |_, texts| formatter.run(flags, texts)).map_err(
            |(index, error)| match index.and_then(|index| names.get(index)) {
                Some(name) => format!("{name}: {error}"),
                None => error,
            },
        )?;
        outcomes.extend(names.into_iter().zip(given));
        cases.extend(some);
    }
    for note in compare::notes(&outcomes) {
        eprintln!("note: {note}");
    }

    let mut wrong = Vec::new();
    for (name, case) in &cases {
        let outcome = outcomes.get(name.as_str());
        let Some(difference) = outcome.and_then(|outcome| compare::difference(name, case, outcome))
        else {
            continue;
        };
        if record {
            let path = cases::file(name, true);
            let place = folder.join(&path);
            match difference.reference {
                Some(text) => fs::write(place, text),
                None => fs::remove_file(place),
            }
            .map_err(|error| format!("cannot change {path}: {error}"))?;
        } else {
            wrong.push(difference.message);
        }
    }
    if wrong.is_empty() {
        eprintln!(
            "{} cases, {} as recorded",
            cases.len(),
            if record { "now all" } else { "all" }
        );
        return Ok(());
    }
    Err(format!(
        "the reference files are not what the formatter gives:\n{}\nRun `just record-reference`, and \
         read what changed.",
        wrong.join("\n")
    ))
}
