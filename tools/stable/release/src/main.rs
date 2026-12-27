//! What the stages of a release decide, and what they make.
//!
//! - `ready <dry-run or release> <version> <answers>` says whether a release may start. `<answers>` is
//!   a folder with what GitHub answered, as [`ready`] describes it. The run that asks is told by the
//!   variables that GitHub sets.
//! - `build <target> <folder>` builds `ferr` for a target, puts it into the folder under the name that a
//!   release gives it, and prints its hash as an output of a job.
//! - `runnable <target> <folder>` checks that the folder holds the build for the target as its job made
//!   it, lets it be run, and prints its path. The variable `BUILDS` holds the outputs of the jobs that
//!   built, as JSON.
//! - `ran <run> <folder>` prints the hash of what a run of a build kept, as an output of a job.
//! - `compare <version> <runs>` compares what the twelve runs kept, from a folder that has one for each.
//!   The variable `RUNS` holds the outputs of the jobs that made them, as JSON.
//! - `traced <target> <folder>` prints the hash of the trace of a run, as an output of a job.
//! - `traces <runs> <folder>` checks that no traced run used the network, and that each trace is whole.
//!   The variable `RUNS` is as above, with the hashes of the traces.
//! - `check <builds> <target>...` checks what the builds for the targets need of the system they run on.
//!   It needs `readelf` for Linux, `otool`, `nm` and `codesign` for macOS and `llvm-readobj` for Windows. The variable `BUILDS` is as above.
//! - `pack <version> <seconds> <builds> <runs> <folder>` makes the archives from the folders of the
//!   builds and of the runs, each file with the time given, and prints their hashes as `sha256sum`
//!   does. The variables `BUILDS` and `RUNS` are as above.
//! - `package <dry-run or release> <version> <package>` checks the package of the VS Code extension:
//!   that it holds the files that ship and no other, each as the repository has it once the extension
//!   is built, and that its version and its keys are right. It needs `unzip`.
//! - `release <version> <made> <folder>` copies the files of a release from the folder with everything
//!   that the jobs made, writes `SHA256SUMS` beside them, and prints its hash as an output of a job. The
//!   variable `SUMS` holds what `sha256sum` printed for the archives, the signatures and the package,
//!   and `BUILDS` is as above.
//! - `notes <version>` prints what `CHANGELOG.md` says of the version.
//!
//! The tool signs nothing, holds no secret, uses no network and publishes nothing. Its design document is
//! `docs/design/release.md`.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::print_stderr,
    clippy::print_stdout,
    reason = "a tool that starts programs, reads and writes files, and says what it found"
)]

mod build;
mod changelog;
mod compare;
mod files;
mod needs;
mod notices;
mod pack;
mod package;
#[cfg(test)]
mod project;
mod ready;
mod release;
mod runs;
#[cfg(test)]
mod testing;
mod traces;
mod version;
#[cfg(test)]
mod workflow;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

const USAGE: &str = "usage: ferrocup_tool_release ready <dry-run or release> <version> <answers>
       ferrocup_tool_release build <target> <folder>
       ferrocup_tool_release runnable <target> <folder>
       ferrocup_tool_release ran <run> <folder>
       ferrocup_tool_release compare <version> <runs>
       ferrocup_tool_release traced <target> <folder>
       ferrocup_tool_release traces <runs> <folder>
       ferrocup_tool_release check <builds> <target>...
       ferrocup_tool_release pack <version> <seconds> <builds> <runs> <folder>
       ferrocup_tool_release package <dry-run or release> <version> <package>
       ferrocup_tool_release release <version> <made> <folder>
       ferrocup_tool_release notes <version>";

/// Whether a run may publish what it makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Everything up to the last check, with a key that the run makes for itself.
    DryRun,
    /// A release.
    Release,
}

/// Why a command did not do what it was asked.
#[derive(Debug, PartialEq, Eq)]
enum Failure {
    /// The arguments can't be used.
    Usage,
    /// What is wrong, one thing in each entry.
    Refused(Vec<String>),
}

impl From<String> for Failure {
    fn from(problem: String) -> Self {
        Self::Refused(vec![problem])
    }
}

fn main() -> ExitCode {
    let arguments: Option<Vec<String>> = env::args_os()
        .skip(1)
        .map(|argument| OsString::into_string(argument).ok())
        .collect();
    let arguments = arguments.unwrap_or_default();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&arguments, variable) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(Failure::Usage) => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
        Err(Failure::Refused(problems)) => {
            for problem in problems {
                eprintln!("error: {problem}");
            }
            ExitCode::FAILURE
        }
    }
}

/// Runs one command, and gives the lines to print. `variable` gives the value of a variable of the
/// environment.
fn run(
    arguments: &[&str],
    variable: impl Fn(&str) -> Result<String, String>,
) -> Result<Vec<String>, Failure> {
    match *arguments {
        ["ready", kind, version, answers] => {
            let kind = kind_of(kind)?;
            ready::ready(
                kind,
                version,
                &root()?,
                Path::new(answers),
                &this_run(variable)?,
            )
        }
        ["build", target, folder] => {
            let names = env::vars_os().map(|(name, _)| name);
            Ok(vec![build::build(
                target,
                &root()?,
                Path::new(folder),
                names,
            )?])
        }
        ["runnable", target, folder] => {
            Ok(vec![runs::runnable(target, folder, &variable("BUILDS")?)?])
        }
        ["ran", run, folder] => Ok(vec![runs::output(run, Path::new(folder))?]),
        ["compare", version, folder] => {
            let runs = runs::taken(Path::new(folder), &variable("RUNS")?)?;
            let problems = compare::compare(version, &root()?, &runs)?;
            if problems.is_empty() {
                Ok(vec![format!(
                    "the {} runs gave the same results",
                    runs.len()
                )])
            } else {
                Err(Failure::Refused(problems))
            }
        }
        ["traced", target, folder] => Ok(vec![traces::output(target, Path::new(folder))?]),
        ["traces", runs, folder] => {
            let outputs = variable("RUNS")?;
            let runs = runs::taken(Path::new(runs), &outputs)?;
            let problems = traces::check(Path::new(folder), &outputs, &runs)?;
            if problems.is_empty() {
                Ok(vec!["no traced run used the network".to_owned()])
            } else {
                Err(Failure::Refused(problems))
            }
        }
        ["check", builds, ref targets @ ..] if !targets.is_empty() => {
            let problems = needs::check(Path::new(builds), targets, &variable("BUILDS")?)?;
            if problems.is_empty() {
                Ok(vec![format!(
                    "nothing is wrong with {}",
                    targets.join(", ")
                )])
            } else {
                Err(Failure::Refused(problems))
            }
        }
        ["pack", version, seconds, builds, runs, folder] => {
            let seconds = seconds
                .parse()
                .map_err(|_| "the time is not a number of seconds".to_owned())?;
            let runs = runs::taken(Path::new(runs), &variable("RUNS")?)?;
            Ok(pack::pack(
                version,
                seconds,
                &root()?,
                Path::new(builds),
                &variable("BUILDS")?,
                &runs,
                Path::new(folder),
            )?)
        }
        ["package", kind, version, package] => {
            package::check(kind_of(kind)?, version, &root()?, Path::new(package))
        }
        ["release", version, made, folder] => {
            let (builds, sums) = (variable("BUILDS")?, variable("SUMS")?);
            let (made, folder) = (Path::new(made), Path::new(folder));
            Ok(release::release(version, &builds, &sums, made, folder)?)
        }
        ["notes", version] => {
            let changelog = fs::read_to_string(root()?.join("CHANGELOG.md"))
                .map_err(|error| format!("cannot read CHANGELOG.md: {error}"))?;
            Ok(vec![changelog::notes(&changelog, version)?])
        }
        _ => Err(Failure::Usage),
    }
}

/// A run is of a kind only when the kind is spelled out, so that no word that was left out or mistyped
/// makes a release.
fn kind_of(word: &str) -> Result<Kind, Failure> {
    match word {
        "dry-run" => Ok(Kind::DryRun),
        "release" => Ok(Kind::Release),
        _ => Err(Failure::Usage),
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

fn variable(name: &str) -> Result<String, String> {
    env::var(name).map_err(|_| format!("{name} is not set"))
}

/// The run that the tool is part of, from the variables that GitHub sets.
fn this_run(variable: impl Fn(&str) -> Result<String, String>) -> Result<ready::Run, String> {
    let number = |name: &str| {
        variable(name)?
            .parse()
            .map_err(|_| format!("{name} is not a number"))
    };
    Ok(ready::Run {
        commit: variable("GITHUB_SHA")?,
        reference: variable("GITHUB_REF")?,
        id: number("GITHUB_RUN_ID")?,
        attempt: number("GITHUB_RUN_ATTEMPT")?,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::*;
    use crate::testing::Folder;

    /// Why a command is refused when each variable that it reads holds these outputs of jobs.
    #[track_caller]
    fn refused(arguments: &[&str], outputs: Map<String, Value>) -> Vec<String> {
        let outputs = Value::Object(outputs).to_string();
        match run(arguments, |_| Ok(outputs.clone())) {
            Err(Failure::Refused(problems)) => problems,
            other => panic!("{other:?}"),
        }
    }

    fn add(outputs: &mut Map<String, Value>, line: &str) {
        let (name, hash) = line.split_once('=').unwrap();
        outputs.insert(name.to_owned(), json!(hash));
    }

    /// Twelve runs that kept one file each, in the folder `runs`, and the outputs of their jobs.
    fn runs_with_one_file(folder: &Folder) -> Map<String, Value> {
        let mut outputs = Map::new();
        for run in runs::names() {
            folder.file(&format!("runs/{run}/version.out"), "ferr 1.2.0\n");
            let kept = folder.path().join("runs").join(&run);
            add(&mut outputs, &runs::output(&run, &kept).unwrap());
        }
        outputs
    }

    #[test]
    fn runs_with_a_problem_are_refused() {
        let folder = Folder::new();
        let outputs = runs_with_one_file(&folder);
        let runs = folder.path().join("runs");
        let problems = refused(&["compare", "1.2.0", runs.to_str().unwrap()], outputs);
        let missing = format!("{}: help.out is missing", files::TARGETS[0]);
        assert!(problems.contains(&missing), "{problems:?}");
    }

    #[test]
    fn traces_with_a_problem_are_refused() {
        let folder = Folder::new();
        let mut outputs = runs_with_one_file(&folder);
        let traces = folder.path().join("traces");
        for target in traces::targets() {
            folder.file(&format!("traces/{target}"), "1 socket(AF_INET) = 3\n");
            add(&mut outputs, &traces::output(target, &traces).unwrap());
        }
        let runs = folder.path().join("runs");
        let arguments = ["traces", runs.to_str().unwrap(), traces.to_str().unwrap()];
        let problems = refused(&arguments, outputs);
        for target in traces::targets() {
            let call = format!("{target}: it made the call socket: socket(AF_INET) = 3");
            assert!(problems.contains(&call), "{problems:?}");
        }
    }

    /// The shell of the system is no build of `ferr`. The programs that the check starts are there
    /// wherever Rust can link a program for these two systems.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn builds_with_a_problem_are_refused() {
        let folder = Folder::new();
        let shell = files::read(Path::new("/bin/sh")).unwrap();
        let mut outputs = Map::new();
        for (output, name) in files::of_builds() {
            folder.file(&name, &shell);
            outputs.insert(output, json!(files::sha256(&shell)));
        }
        let builds = folder.path().to_str().unwrap();
        // It is for one CPU on Linux, so for one of the two its loader is another. On macOS it holds
        // a program for each CPU.
        let (one, other, why) = if cfg!(target_os = "macos") {
            (
                "aarch64-apple-darwin",
                "x86_64-apple-darwin",
                "which names no library",
            )
        } else {
            (
                "aarch64-unknown-linux-gnu",
                "x86_64-unknown-linux-gnu",
                "it asks to be started by",
            )
        };
        let problems = refused(&["check", builds, one, other], outputs);
        assert!(
            problems.iter().any(|problem| problem.contains(why)),
            "{problems:?}"
        );
    }

    #[test]
    fn a_kind_that_is_not_spelled_out_is_refused() {
        assert_eq!(kind_of("dry-run"), Ok(Kind::DryRun));
        assert_eq!(kind_of("release"), Ok(Kind::Release));
        for word in ["", "true", "false", "Release", "dry-run "] {
            assert_eq!(kind_of(word), Err(Failure::Usage), "{word:?}");
        }
        for arguments in [
            &[][..],
            &["ready"],
            &["ready", "dry-run", "0.0.1"],
            &["check", "builds"],
        ] {
            let result = run(arguments, |_| Ok(String::new()));
            assert_eq!(result, Err(Failure::Usage), "{arguments:?}");
        }
    }
}
