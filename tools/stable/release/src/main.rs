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
    match run(&arguments) {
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

/// Runs one command, and gives the lines to print.
fn run(arguments: &[&str]) -> Result<Vec<String>, Failure> {
    match *arguments {
        ["ready", kind, version, answers] => {
            let kind = kind_of(kind)?;
            ready::ready(kind, version, &root()?, Path::new(answers), &this_run()?)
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
            files::check_builds(Path::new(builds), &variable("BUILDS")?)?;
            let runs = runs::taken(Path::new(runs), &variable("RUNS")?)?;
            let (root, builds, folder) = (root()?, Path::new(builds), Path::new(folder));
            Ok(pack::pack(version, seconds, &root, builds, &runs, folder)?)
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
fn this_run() -> Result<ready::Run, String> {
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
    use super::*;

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
            assert_eq!(run(arguments), Err(Failure::Usage), "{arguments:?}");
        }
    }
}
