//! Fetches the corpus: the projects whose Java files are test input.
//!
//! `projects.txt`, beside this package, lists them. The tool fetches the one commit it names of each
//! into `target/corpus/<name>`, and does nothing for a project whose folder holds that commit already.
//! Then it writes `target/corpus/files.txt`, the path of every Java file of the corpus from that
//! folder, so that each check runs on the same files in the same order.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::print_stderr,
    clippy::print_stdout,
    reason = "a tool that runs Git to fetch files, and says what it did or what went wrong"
)]

mod git;
mod list;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

const LIST: &str = "tools/stable/corpus/projects.txt";
const CORPUS: &str = "target/corpus";

fn main() -> ExitCode {
    if env::args_os().len() > 1 {
        eprintln!("usage: ferrocup_tool_corpus");
        return ExitCode::from(2);
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    // Cargo says where the package is each time it runs the tool. The place it was compiled in could
    // be another checkout, with a target folder that two share.
    let package = env::var_os("CARGO_MANIFEST_DIR")
        .ok_or("run this tool with `cargo run`, which says where the repository is")?;
    let root = repository(Path::new(&package))?;
    let text = fs::read_to_string(root.join(LIST))
        .map_err(|error| format!("cannot read {LIST}: {error}"))?;
    let projects = list::read(&text).map_err(|error| format!("{LIST}: {error}"))?;

    let corpus = root.join(CORPUS);
    fs::create_dir_all(&corpus).map_err(|error| format!("cannot make {CORPUS}: {error}"))?;
    let mut files = String::new();
    for project in &projects {
        let folder = corpus.join(project.name);
        let is_new =
            git::fetch(project, &folder).map_err(|error| format!("{}: {error}", project.name))?;
        let java_files = git::java_files(&folder)?;
        for path in &java_files {
            files.extend([project.name, "/", path.as_str(), "\n"]);
        }
        println!(
            "{} {}: {}, {} Java files",
            project.name,
            project.release,
            if is_new { "fetched" } else { "already there" },
            java_files.len()
        );
    }
    fs::write(corpus.join("files.txt"), files)
        .map_err(|error| format!("cannot write {CORPUS}/files.txt: {error}"))
}

/// The full path of the repository that holds this package. git is given full paths, whatever folder
/// it is run in.
///
/// The path is not canonical on purpose. On Windows that form starts with `\\?\`, and git finds no
/// repository at such a path.
fn repository(package: &Path) -> Result<PathBuf, String> {
    match package.ancestors().nth(3) {
        Some(root) if package.is_absolute() => Ok(root.to_owned()),
        _ => Err(format!("{} is not in the repository", package.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_gets_a_full_path_in_the_usual_form() {
        let root = repository(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        assert!(root.is_absolute() && root.join(LIST).is_file());
        assert!(!root.to_str().unwrap().starts_with(r"\\?\"), "{root:?}");
        assert!(repository(Path::new("tools/stable/corpus")).is_err());
    }
}
