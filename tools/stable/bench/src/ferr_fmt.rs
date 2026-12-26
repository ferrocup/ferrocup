//! The benchmark of the built `ferr fmt`: a process that formats a fresh copy of a project of the corpus.
//!
//! Before the clock `ferr` is run once, and each file it leaves is compared with what the formatter gives
//! for it. The copy is written before each run and the exit code is read after it, both outside the clock.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "a benchmark starts the built `ferr`, and the files that it formats are on the disk"
)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, io, process, thread};

use ferrocup_config::{FERROCUP_VERSION, FormatterSettings};
use ferrocup_java_format::format;
use ferrocup_java_parser::parse;
use ferrocup_text::{SourceText, apply_edits};

use crate::corpus::Project;
use crate::harness::{Benchmark, Prepared, Work};
use crate::record::Fingerprint;
use crate::stages::VERSION;

/// The exit code of `ferr fmt` when it reported a file. A problem in `ferrocup.toml` gives it too.
const REPORTED: i32 = 3;

/// How many threads `ferr fmt` is told to use.
#[derive(Clone, Copy)]
enum Threads {
    One,
    /// As many as the system can run at once.
    Many,
}

impl Threads {
    fn stage(self) -> &'static str {
        match self {
            Self::One => "ferr-fmt-1-thread",
            Self::Many => "ferr-fmt",
        }
    }

    fn number(self) -> Result<usize, String> {
        match self {
            Self::One => Ok(1),
            Self::Many => thread::available_parallelism()
                .map(usize::from)
                .map_err(|error| {
                    format!("the system does not say how many threads it runs: {error}")
                }),
        }
    }
}

/// The benchmarks of the program `ferr`, on each project at one thread and at many.
pub fn benchmarks(ferr: &Path, projects: &[Project]) -> Vec<Benchmark> {
    let mut benchmarks = Vec::new();
    for project in projects {
        for threads in [Threads::Many, Threads::One] {
            let (ferr, project) = (ferr.to_owned(), project.clone());
            benchmarks.push(Benchmark {
                name: format!("{}/corpus-{}", threads.stage(), project.name),
                prepare: Box::new(move || prepare(&ferr, &project, threads.number()?)),
            });
        }
    }
    benchmarks
}

fn prepare(ferr: &Path, project: &Project, threads: usize) -> Result<Prepared, String> {
    // A path that is relative would be looked for from the copy.
    let ferr = std::path::absolute(ferr)
        .map_err(|error| format!("cannot find {}: {error}", ferr.display()))?;
    let expected = Expected::of(project)?;
    let mut command = Command::new(ferr);
    command.args(arguments(threads));
    command.stdin(Stdio::null());
    command.stdout(Stdio::null());
    command.stderr(Stdio::null());
    let mut work = Run {
        command,
        sources: expected.sources,
        exit_code: if expected.reported > 0 { REPORTED } else { 0 },
        copy: Copy::new()?,
        ended: None,
    };
    work.make_ready()?;
    work.iterate();
    work.check()?;
    work.copy.check(&expected.results)?;
    Ok(Prepared {
        input: expected.input,
        counts: vec![
            ("threads", threads as u64),
            ("changed-files", expected.changed),
            ("reported-files", expected.reported),
        ],
        work: Box::new(work),
    })
}

/// What `ferr` is started with. It formats the folder that it is started in.
fn arguments(threads: usize) -> [OsString; 3] {
    ["fmt".into(), "--threads".into(), threads.to_string().into()]
}

/// A file: its path from the top of the project, and what it holds.
type File = (PathBuf, Vec<u8>);

/// What `ferr fmt` is given, and what it is to make of it.
struct Expected {
    /// The fingerprint of the files that are text.
    input: Fingerprint,
    sources: Vec<File>,
    results: Vec<File>,
    changed: u64,
    /// The files that are no text that Ferrocup reads, and those with a syntax error. They stay as they
    /// are.
    reported: u64,
}

impl Expected {
    fn of(project: &Project) -> Result<Self, String> {
        let (mut sources, mut results, mut texts) = (Vec::new(), Vec::new(), Vec::new());
        let (mut changed, mut reported) = (0, 0);
        for path in &project.files {
            let bytes = fs::read(path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            let name = path
                .strip_prefix(&project.folder)
                .map_err(|_| format!("{} is not in its project", path.display()))?;
            let mut result = None;
            if let Ok(text) = SourceText::from_bytes(bytes.clone()) {
                let text = Arc::new(text);
                result =
                    formatted(&text).map_err(|error| format!("{}: {error}", path.display()))?;
                texts.push(text);
            }
            let result = result.map_or_else(
                || {
                    reported += 1;
                    bytes.clone()
                },
                String::into_bytes,
            );
            changed += u64::from(result != bytes);
            sources.push((name.to_owned(), bytes));
            results.push((name.to_owned(), result));
        }
        Ok(Self {
            input: Fingerprint::of(texts.iter().map(|text| text.as_str())),
            sources,
            results,
            changed,
            reported,
        })
    }
}

/// What the formatter makes of a file, or `None` when it has a syntax error.
fn formatted(text: &Arc<SourceText>) -> Result<Option<String>, String> {
    let parsed = parse(text, VERSION).map_err(|error| error.to_string())?;
    if !parsed.errors.is_empty() {
        return Ok(None);
    }
    let edits =
        format(&parsed.tree, &FormatterSettings::default()).map_err(|error| error.to_string())?;
    let result = apply_edits(text.as_str(), &edits).map_err(|error| error.to_string())?;
    Ok(Some(result))
}

/// A folder of the system's temporary folder with the files of a project. It is gone when this is
/// dropped, so also when a benchmark stops with an error. A program that is interrupted leaves it.
struct Copy {
    folder: PathBuf,
}

impl Copy {
    fn new() -> Result<Self, String> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("ferrocup-ferr-fmt-{}-{number}", process::id());
        let folder = env::temp_dir().join(name);
        // One that is there already is somebody else's.
        fs::create_dir(&folder)
            .map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
        Ok(Self { folder })
    }

    /// Writes the project anew, with nothing left of the copy before.
    fn fill(&self, files: &[File]) -> io::Result<()> {
        fs::remove_dir_all(&self.folder)?;
        fs::create_dir(&self.folder)?;
        // No `.gitignore` file above this folder then counts.
        fs::write(self.folder.join(".git"), "")?;
        fs::write(self.folder.join("ferrocup.toml"), settings())?;
        for (name, bytes) in files {
            let path = self.folder.join(name);
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            fs::write(path, bytes)?;
        }
        Ok(())
    }

    /// Checks that each file holds what it is to hold.
    fn check(&self, files: &[File]) -> Result<(), String> {
        for (name, expected) in files {
            let bytes = fs::read(self.folder.join(name))
                .map_err(|error| format!("cannot read {}: {error}", name.display()))?;
            if bytes != *expected {
                return Err(format!(
                    "`ferr fmt` left {} with another text than the formatter gives",
                    name.display()
                ));
            }
        }
        Ok(())
    }

    fn remove(&self) -> Result<(), String> {
        fs::remove_dir_all(&self.folder)
            .map_err(|error| format!("cannot remove {}: {error}", self.folder.display()))
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        // It is gone already when the benchmark was closed.
        _ = self.remove();
    }
}

/// The `ferrocup.toml` of a copy: the two keys that a project must have, and nothing else.
fn settings() -> String {
    format!("java-version = {VERSION}\nferrocup-version = \"{FERROCUP_VERSION}\"\n")
}

/// A run of `ferr` on the copy.
struct Run {
    command: Command,
    sources: Vec<File>,
    /// The exit code of a run that did what it should.
    exit_code: i32,
    copy: Copy,
    /// How the last run ended.
    ended: Option<io::Result<ExitStatus>>,
}

impl Work for Run {
    fn iterate(&mut self) {
        self.ended = Some(self.command.status());
    }

    fn is_a_process(&self) -> bool {
        true
    }

    fn make_ready(&mut self) -> Result<(), String> {
        self.copy
            .fill(&self.sources)
            .map_err(|error| format!("cannot copy the project: {error}"))?;
        self.command.current_dir(&self.copy.folder);
        Ok(())
    }

    fn check(&mut self) -> Result<(), String> {
        let ended = self.ended.take().ok_or("`ferr` was not started")?;
        let status = ended.map_err(|error| format!("cannot start `ferr`: {error}"))?;
        check_exit_code(status.code(), self.exit_code)
    }

    fn close(self: Box<Self>) -> Result<(), String> {
        self.copy.remove()
    }
}

fn check_exit_code(code: Option<i32>, expected: i32) -> Result<(), String> {
    match code {
        Some(code) if code == expected => Ok(()),
        Some(code) => Err(format!(
            "`ferr fmt` ended with {code}, and not with {expected}"
        )),
        None => Err("`ferr fmt` was stopped by a signal".into()),
    }
}

/// None of these starts a program.
#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, text: &str) -> File {
        (name.into(), text.into())
    }

    #[test]
    fn each_project_is_formatted_at_one_thread_and_at_many() {
        let project = Project {
            name: "one".into(),
            folder: "one".into(),
            files: Vec::new(),
        };
        let benchmarks = benchmarks(Path::new("ferr"), &[project]);
        let names = benchmarks.iter().map(|benchmark| benchmark.name.as_str());
        let names: Vec<_> = names.collect();
        assert_eq!(
            names,
            ["ferr-fmt/corpus-one", "ferr-fmt-1-thread/corpus-one"]
        );
        assert_eq!(arguments(1), ["fmt", "--threads", "1"]);
        assert_eq!(Threads::One.number(), Ok(1));
    }

    #[test]
    fn a_file_that_ferr_reports_is_to_stay_as_it_is() {
        let copy = Copy::new().unwrap();
        let sources = [
            file("a/A.java", "class A{}"),
            file("B.java", "class"),
            ("C.java".into(), vec![0xff, 0xfe]),
            file("D.java", "class D {}\n"),
        ];
        copy.fill(&sources).unwrap();
        let project = Project {
            name: "one".into(),
            folder: copy.folder.clone(),
            files: sources
                .iter()
                .map(|(name, _)| copy.folder.join(name))
                .collect(),
        };
        let expected = Expected::of(&project).unwrap();
        assert_eq!((expected.changed, expected.reported), (1, 2));
        assert_eq!(expected.input.files, 3);
        assert_eq!(expected.sources, sources);
        assert_eq!(expected.results[0], file("a/A.java", "class A {}\n"));
        assert_eq!(expected.results[1..], sources[1..]);
    }

    #[test]
    fn a_copy_is_written_anew_and_is_gone_at_the_end() {
        let copy = Copy::new().unwrap();
        let folder = copy.folder.clone();
        let files = [file("a/A.java", "class A {}\n")];
        copy.fill(&files).unwrap();
        assert_eq!(copy.check(&files), Ok(()));
        assert!(folder.join(".git").is_file());

        fs::write(folder.join("a/A.java"), "").unwrap();
        copy.check(&files).unwrap_err();
        fs::write(folder.join("B.java"), "").unwrap();
        copy.fill(&files).unwrap();
        assert_eq!(copy.check(&files), Ok(()));
        assert!(!folder.join("B.java").exists());

        drop(copy);
        assert!(!folder.exists());
    }

    #[test]
    fn the_settings_of_a_copy_have_no_problem() {
        let text = SourceText::from_string(settings()).unwrap();
        let file = ferrocup_config::read(&text);
        assert_eq!(file.problems(), []);
        assert_eq!(*file.settings().unwrap().java_version().value(), VERSION);
    }

    #[test]
    fn a_run_with_another_exit_code_is_an_error() {
        assert_eq!(check_exit_code(Some(0), 0), Ok(()));
        assert_eq!(check_exit_code(Some(REPORTED), REPORTED), Ok(()));
        check_exit_code(Some(0), REPORTED).unwrap_err();
        check_exit_code(Some(REPORTED), 0).unwrap_err();
        check_exit_code(None, 0).unwrap_err();
    }
}
