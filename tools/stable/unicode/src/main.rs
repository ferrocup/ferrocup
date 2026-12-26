//! Writes the table of the characters of a Java name, and that of the characters that are punctuation to
//! Markdown, from Unicode's data files.
//!
//! Beside it are `versions.txt`, which names the Unicode version of each Java version, and `data/`,
//! with the `UnicodeData.txt` of each of those and the license they are under.
//!
//! - With no option it writes the tables, and a copy of the license beside each.
//! - With `--check` it writes nothing, and fails when a committed file differs from what it would
//!   write.
//! - With `--download <Unicode version>` it fetches the data file of that version into `data/` with
//!   `curl`, and does nothing else. It never uses the network otherwise.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::print_stderr,
    reason = "a tool that starts a program, reads and writes files of the repository, and says what went wrong"
)]

mod data;
mod table;

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

const VERSIONS: &str = "tools/stable/unicode/versions.txt";
const DATA: &str = "tools/stable/unicode/data";
const TABLE: &str = "crates/ferrocup_java_lexer/src/generated/identifier_tables.rs";
const LICENSE: &str = "crates/ferrocup_java_lexer/src/generated/unicode_license.txt";
const PUNCTUATION: &str = "crates/ferrocup_java_doc/src/generated/punctuation.rs";
const PUNCTUATION_LICENSE: &str = "crates/ferrocup_java_doc/src/generated/unicode_license.txt";

/// What the tool is asked to do.
enum Task {
    Write,
    Check,
    Download(String),
}

fn main() -> ExitCode {
    let arguments: Option<Vec<_>> = env::args_os()
        .skip(1)
        .map(|argument| argument.into_string().ok())
        .collect();
    let task = match arguments.unwrap_or_default().as_slice() {
        [] if env::args_os().len() == 1 => Task::Write,
        [option] if option == "--check" => Task::Check,
        [option, version] if option == "--download" => Task::Download(version.clone()),
        _ => {
            eprintln!("usage: ferrocup_tool_unicode [--check | --download <Unicode version>]");
            return ExitCode::from(2);
        }
    };
    let done = root().and_then(|root| match task {
        Task::Write => write(&root),
        Task::Check => check(&root),
        Task::Download(version) => download(&root, &version),
    });
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The root of the repository, three folders above this package. Cargo says where the package is
/// each time it runs the tool.
fn root() -> Result<PathBuf, String> {
    env::var_os("CARGO_MANIFEST_DIR")
        .map(|package| Path::new(&package).join("../../.."))
        .ok_or_else(|| {
            "run this tool with `cargo run`, which says where the repository is".to_owned()
        })
}

fn write(root: &Path) -> Result<(), String> {
    for (path, text) in generate(root)? {
        fs::write(root.join(path), text)
            .map_err(|error| format!("cannot write {path}: {error}"))?;
    }
    Ok(())
}

fn check(root: &Path) -> Result<(), String> {
    let mut stale = Vec::new();
    for (path, text) in generate(root)? {
        match fs::read(root.join(path)) {
            Ok(committed) if committed == text.as_bytes() => {}
            Ok(_) => stale.push(path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => stale.push(path),
            Err(error) => return Err(format!("cannot read {path}: {error}")),
        }
    }
    if stale.is_empty() {
        return Ok(());
    }
    Err(format!(
        "out of date with {VERSIONS} and {DATA}: {}. Run `just generate`.",
        stale.join(", ")
    ))
}

/// The generated files: the path of each from the root of the repository, and its text.
fn generate(root: &Path) -> Result<[(&'static str, String); 4], String> {
    let versions = read(root, VERSIONS)?;
    let versions = data::versions(&versions).map_err(|error| format!("{VERSIONS}: {error}"))?;
    let mut classes = BTreeMap::new();
    for version in &versions {
        if !classes.contains_key(version.unicode) {
            let path = data_file(version.unicode);
            let of_version =
                data::classes(&read(root, &path)?).map_err(|error| format!("{path}: {error}"))?;
            classes.insert(version.unicode, of_version);
        }
    }
    let columns: Vec<_> = versions
        .iter()
        .filter_map(|version| classes.get(version.unicode))
        .map(Vec::as_slice)
        .collect();
    let first = versions.first().map_or(0, |version| version.java);
    // Markdown is read in the same way at every version.
    let newest = versions.last().map_or("", |version| version.unicode);
    let path = data_file(newest);
    let punctuation =
        data::punctuation(&read(root, &path)?).map_err(|error| format!("{path}: {error}"))?;
    let license = read(root, &format!("{DATA}/license.txt"))?;
    Ok([
        (TABLE, table::table(first, &columns)?),
        (LICENSE, license.clone()),
        (PUNCTUATION, table::punctuation(newest, &punctuation)),
        (PUNCTUATION_LICENSE, license),
    ])
}

/// The path of a Unicode version's data file from the root of the repository.
fn data_file(unicode: &str) -> String {
    format!("{DATA}/{unicode}/UnicodeData.txt")
}

fn read(root: &Path, path: &str) -> Result<String, String> {
    fs::read_to_string(root.join(path)).map_err(|error| format!("cannot read {path}: {error}"))
}

/// Fetches the data file of a Unicode version from Unicode's own site.
fn download(root: &Path, unicode: &str) -> Result<(), String> {
    if !data::is_unicode_version(unicode) {
        return Err(format!(
            "`{unicode}` is not a Unicode version, such as 17.0.0"
        ));
    }
    let address = format!("https://www.unicode.org/Public/{unicode}/ucd/UnicodeData.txt");
    let output = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--proto", "=https"])
        .arg(&address)
        .output()
        .map_err(|error| format!("cannot run curl: {error}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(format!("cannot fetch {address}: {}", said.trim()));
    }
    // A page that is not the file never replaces one that is.
    let text =
        String::from_utf8(output.stdout).map_err(|_| format!("{address} is not UTF-8 text"))?;
    data::classes(&text).map_err(|error| format!("{address}: {error}"))?;
    let path = data_file(unicode);
    let folder = root.join(DATA).join(unicode);
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(root.join(&path), text))
        .map_err(|error| format!("cannot write {path}: {error}"))
}
