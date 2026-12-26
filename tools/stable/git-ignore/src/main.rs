//! Records what Git ignores, for the cases in `crates/ferrocup_config/tests/gitignore/cases.txt`.
//!
//! With no option it runs Git on every case and writes the answers into the file. With `--check` it
//! writes nothing, and fails when Git gives another answer than the file has, or when the machine's
//! Git is of another version than the one that gave them.
//!
//! Each case is made in a new repository in a temporary folder, and Git reads no configuration of
//! the machine or of the person who runs the tool.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::print_stderr,
    reason = "a tool that starts a program, reads and writes files, and says what went wrong"
)]

mod cases;
mod git;

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use cases::{Answer, Record};
use git::Git;

const CASES: &str = "crates/ferrocup_config/tests/gitignore/cases.txt";

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let check = match arguments.as_slice() {
        [] => false,
        [option] if option == "--check" => true,
        _ => {
            eprintln!("usage: ferrocup_tool_git_ignore [--check]");
            return ExitCode::from(2);
        }
    };
    match run(check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(check: bool) -> Result<(), String> {
    // Cargo says where the package is each time it runs the tool. The place it was compiled in could
    // be another checkout, with a target folder that two share.
    let package = env::var_os("CARGO_MANIFEST_DIR")
        .ok_or("run this tool with `cargo run`, which says where the repository is")?;
    let path = Path::new(&package).join("../../..").join(CASES);
    let text =
        fs::read_to_string(&path).map_err(|error| format!("cannot read {CASES}: {error}"))?;
    let mut cases = cases::read(&text).map_err(|error| format!("{CASES}: {error}"))?;

    let git = Git::new()?;
    let version = git.version()?;
    if check && version != cases.version {
        return Err(format!(
            "the answers are of Git {}, and this is Git {version}. Use that version, or record the \
             answers again and read what changed.",
            cases.version
        ));
    }
    let answers = cases
        .cases
        .iter()
        .map(|case| {
            git.answers(case)
                .map_err(|error| format!("{}: {error}", case.name))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if check {
        let differences = differences(&cases, &answers);
        if !differences.is_empty() {
            return Err(format!(
                "Git gives other answers:\n{}",
                differences.join("\n")
            ));
        }
    } else {
        cases.version = version;
        for (case, answers) in cases.cases.iter_mut().zip(answers) {
            for (path, answer) in case.paths.iter_mut().zip(answers) {
                path.answer = Some(answer);
            }
        }
        fs::write(&path, cases::write(&cases))
            .map_err(|error| format!("cannot write {CASES}: {error}"))?;
    }
    Ok(())
}

/// A line for each path whose recorded answer is not the one in `answers`.
fn differences(cases: &Record, answers: &[Vec<Answer>]) -> Vec<String> {
    let mut differences = Vec::new();
    for (case, answers) in cases.cases.iter().zip(answers) {
        for (path, answer) in case.paths.iter().zip(answers) {
            if path.answer.as_ref() != Some(answer) {
                differences.push(format!(
                    "{}: {:?}: recorded {:?}, and now {answer:?}",
                    case.name,
                    path.path(),
                    path.answer
                ));
            }
        }
    }
    differences
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_answer_that_is_another_is_a_difference() {
        let text = "git 1.2.3\n=== a\n+++\nkept a\nignored .gitignore:1 b\n? c\nkept d\n";
        let cases = cases::read(text).unwrap();
        let by = |by: &str| Answer::Ignored(by.to_owned());
        let answers = [vec![
            by(".gitignore:1"),
            by(".gitignore:2"),
            Answer::Kept,
            Answer::Kept,
        ]];
        let differences = differences(&cases, &answers);
        assert_eq!(
            differences,
            [
                "a: \"a\": recorded Some(Kept), and now Ignored(\".gitignore:1\")",
                "a: \"b\": recorded Some(Ignored(\".gitignore:1\")), and now Ignored(\".gitignore:2\")",
                "a: \"c\": recorded None, and now Kept",
            ]
        );
    }
}
