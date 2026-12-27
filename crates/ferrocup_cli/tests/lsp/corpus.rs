//! Compares the server with `ferr fmt` on every file of the corpus. It needs the fetched files, so the
//! default tests skip it, and `just lsp-corpus` runs it.
#![expect(
    clippy::print_stdout,
    reason = "a check that is asked for, which says what it compared"
)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::{env, fs};

use ferrocup_config::FERROCUP_VERSION;
use ferrocup_java_version::JavaVersion;

use crate::project::Project;
use crate::same_as_fmt::{compare_files, compare_lines};

#[test]
#[ignore = "needs the corpus"]
fn every_file_of_the_corpus_gets_the_bytes_of_ferr_fmt() {
    let corpus = env::var_os("FERROCUP_CORPUS");
    let corpus = PathBuf::from(corpus.expect("`just lsp-corpus` sets FERROCUP_CORPUS"));
    let list = fs::read_to_string(corpus.join("files.txt")).unwrap();
    let project = Project::without_settings();
    let version = JavaVersion::NEWEST.number();
    let settings = format!("java-version = {version}\nferrocup-version = \"{FERROCUP_VERSION}\"\n");
    project.file("ferrocup.toml", settings);
    let mut inputs = BTreeMap::new();
    for path in list.lines() {
        // An editor decodes a file before it hands the text over, and every file here is UTF-8.
        let text = fs::read_to_string(corpus.join(path)).expect(path);
        project.file(path, &text);
        inputs.insert(path.to_owned(), text);
    }
    println!("{} files", inputs.len());
    // A file that is reported fails both, so none is passed over.
    let changed = compare_lines(&project, &inputs);
    println!("some lines of each, twice: {changed} times a file changed");
    assert!(changed > 0);
    // This one writes the files.
    let changed = compare_files(&project, &inputs);
    println!("the whole files: {changed} changed");
    assert!(changed > 0);
}
