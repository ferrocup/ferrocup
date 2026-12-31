//! The comparison on the corpus: both formatters are run on every file, and the lines that differ are
//! counted.
//!
//! Ferrocup is run with the rewrites that the guide asks for turned off, because the reference formatter
//! makes none of them. What each gave is left in the build folder with the differences, for a person to
//! read. None of it is committed but the counts.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::{fs, thread};

use ferrocup_config::FormatterSettings;
use ferrocup_java_format::format;
use ferrocup_java_parser::{STACK_SIZE, parse};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, apply_edits};

use crate::folder::flags;
use crate::kept::Kept;
use crate::run::{Formatter, Outcome, outcomes};

/// The options: the rewrites that the reference formatter has no match for are off.
fn settings() -> FormatterSettings {
    FormatterSettings {
        sort_module_directives: false,
        add_braces: false,
        uppercase_long_suffix: false,
        sort_doc_tags: false,
        ..FormatterSettings::default()
    }
}

/// What Ferrocup makes of a file, or `None` when it reports it. It reads the file as the newest Java, as
/// the reference formatter does.
fn formatted(text: &str, settings: &FormatterSettings) -> Result<Option<String>, String> {
    let source = SourceText::from_string(text.to_owned()).map_err(|error| error.to_string())?;
    let parsed =
        parse(&Arc::new(source), JavaVersion::NEWEST).map_err(|error| format!("{error:?}"))?;
    if !parsed.errors.is_empty() {
        return Ok(None);
    }
    let edits = format(&parsed.tree, settings).map_err(|error| format!("{error:?}"))?;
    let result = apply_edits(text, &edits).map_err(|error| error.to_string())?;
    Ok(Some(result))
}

/// Which files are compared, and how many are not, and why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Counts {
    same: usize,
    different: usize,
    /// The lines of the reference formatter that are not in Ferrocup's result.
    missing: usize,
    /// The lines of Ferrocup's result that the reference formatter does not give.
    added: usize,
    /// Files of which the reference formatter had to be run on its own output.
    settled: usize,
    refused: usize,
    reported: usize,
    with_region: usize,
}

impl Counts {
    /// A line for each count, which is its name and the number.
    fn text(&self) -> String {
        let Self {
            same,
            different,
            missing,
            added,
            settled,
            refused,
            reported,
            with_region,
        } = self;
        format!(
            "files that are the same: {same}\n\
             files that differ: {different}\n\
             lines that only the reference formatter gives: {missing}\n\
             lines that only Ferrocup gives: {added}\n\
             files that took the reference formatter more than one run: {settled}\n\
             files left out because the reference formatter refuses them: {refused}\n\
             files left out because Ferrocup reports them: {reported}\n\
             files left out because of a region: {with_region}\n"
        )
    }
}

/// How many files differ in what `git diff --unified=0` gave, how many lines are gone and how many are
/// new. (`--numstat` counts none in a file with a NUL, which a literal can hold.)
fn count(patch: &str) -> Result<[usize; 3], String> {
    let mut counts = [0; 3];
    let [files, missing, added] = &mut counts;
    // A line of a file has a sign before it here, so it is taken for neither of these.
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            *files += 1;
        } else if let Some(hunk) = line.strip_prefix("@@ -") {
            let sizes = hunk.split_once(" @@").and_then(|(ranges, _)| {
                let (old, new) = ranges.split_once(" +")?;
                Some((size(old)?, size(new)?))
            });
            let (old, new) =
                sizes.ok_or_else(|| format!("git gave a line that is no hunk: {line}"))?;
            *missing += old;
            *added += new;
        }
    }
    Ok(counts)
}

/// The number of lines in a range of a hunk, which is a line and that number, or a line alone for one.
fn size(range: &str) -> Option<usize> {
    range
        .split_once(',')
        .map_or(Some(1), |(_, size)| size.parse().ok())
}

/// What `git diff` gives for the two folders in `out`, with this option.
fn differences(out: &Path, option: &str) -> Result<String, String> {
    let output = Command::new("git")
        .args([
            "-c",
            "core.autocrlf=false",
            "diff",
            "--no-index",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--no-renames",
            "--inter-hunk-context=0",
        ])
        // A file with a NUL in a literal is text too.
        .args([
            "--text",
            "--diff-algorithm=histogram",
            option,
            "reference",
            "ferrocup",
        ])
        .current_dir(out)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    // It ends with 1 when there is a difference.
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// What Git says of its version.
pub(crate) fn git_version() -> String {
    let output = Command::new("git").arg("--version").output();
    output.map_or_else(
        |error| format!("a Git that cannot be run: {error}"),
        |output| String::from_utf8_lossy(&output.stdout).trim().to_owned(),
    )
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    let folder = path.parent().ok_or("a path without a folder")?;
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(path, text))
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// The folders of a comparison.
pub(crate) struct Folders {
    /// The corpus, whose `files.txt` lists the files to compare.
    pub(crate) corpus: PathBuf,
    /// It gets what each formatter gave, and `differences.diff`.
    pub(crate) out: PathBuf,
    /// What the reference formatter gave in earlier comparisons.
    pub(crate) kept: PathBuf,
}

/// Compares the two on the files of the corpus, and gives the counts. Each file that the reference
/// formatter refuses is named on standard error. With `is_afresh`, that formatter is run on every file,
/// whatever is kept.
pub(crate) fn compare(
    formatter: &Formatter<'_>,
    folders: &Folders,
    is_afresh: bool,
) -> Result<String, String> {
    let Folders { corpus, out, kept } = folders;
    let settings = settings();
    let flags = flags(&settings).ok_or("the formatter has no flag for an option")?;
    let read = |file: &str| {
        fs::read_to_string(corpus.join(file))
            .map_err(|error| format!("cannot read {file}: {error}"))
    };
    let mut counts = Counts::default();
    let mut files = Vec::new();
    for file in read("files.txt")?.lines() {
        let text = read(file)?;
        if text.contains(&settings.off_marker) {
            counts.with_region += 1;
        } else {
            files.push((file.to_owned(), text));
        }
    }
    if files.is_empty() {
        return Err("the corpus has no file to compare".to_owned());
    }
    let texts: Vec<&str> = files.iter().map(|(_, text)| text.as_str()).collect();
    let mut kept = Kept::new(kept.clone(), formatter.setup(&flags), is_afresh)?;
    let given = outcomes(&texts, |runs, texts| {
        kept.results(runs, texts, |texts| formatter.run(&flags, texts))
    })
    .map_err(
        |(index, error)| match index.and_then(|index| files.get(index)) {
            Some((file, _)) => format!("{file}: {error}"),
            None => error,
        },
    )?;
    eprintln!(
        "results of the reference formatter: {} kept from an earlier comparison, {} new",
        kept.taken, kept.new
    );

    // What an earlier run left would be compared too.
    if out.exists() {
        fs::remove_dir_all(out)
            .map_err(|error| format!("cannot empty {}: {error}", out.display()))?;
    }
    for side in ["reference", "ferrocup"] {
        fs::create_dir_all(out.join(side))
            .map_err(|error| format!("cannot make {}: {error}", out.display()))?;
    }
    let results = on_a_large_stack(|| {
        let results = files.iter().map(|(file, text)| {
            formatted(text, &settings).map_err(|error| format!("{file}: {error}"))
        });
        results.collect::<Result<Vec<_>, _>>()
    })??;
    for (((file, _), theirs), ours) in files.iter().zip(given).zip(results) {
        let (text, runs) = match theirs {
            Outcome::Formatted { text, runs } => (text, runs),
            Outcome::Refused(error) => {
                eprintln!("note: {file}: refused: {error}");
                counts.refused += 1;
                continue;
            }
        };
        let Some(ours) = ours else {
            counts.reported += 1;
            continue;
        };
        if text == ours {
            counts.same += 1;
        } else {
            counts.different += 1;
        }
        counts.settled += usize::from(runs > 1);
        write(&out.join("reference").join(file), &text)?;
        write(&out.join("ferrocup").join(file), &ours)?;
    }
    let [different, missing, added] = count(&differences(out, "--unified=0")?)?;
    // Git can be set to pass over a difference, such as one of line endings.
    if different != counts.different {
        let files = counts.different;
        return Err(format!("{files} files differ, and git gave {different}"));
    }
    (counts.missing, counts.added) = (missing, added);
    write(
        &out.join("differences.diff"),
        &differences(out, "--unified=3")?,
    )?;
    Ok(counts.text())
}

/// Runs something that recurses over a file on a thread with the stack that the parser asks for.
fn on_a_large_stack<T: Send>(run: impl FnOnce() -> T + Send) -> Result<T, String> {
    thread::scope(|scope| {
        let thread = thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, run)
            .map_err(|error| format!("cannot start a thread: {error}"))?;
        thread.join().map_err(|_| "Ferrocup failed".to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_that_differ_are_counted() {
        let patch = "diff --git a/A b/A\n--- a/A\n+++ b/A\n@@ -3 +3,2 @@ class A {\n-@@ -1 +1 @@\n+a\n+b\n\
                     @@ -9,4 +10,0 @@\n-a\n-b\n-c\n-d\ndiff --git a/B b/B\n@@ -1 +1 @@\n-a\n+b\n";
        assert_eq!(count(patch), Ok([2, 6, 3]));
        assert_eq!(count(""), Ok([0; 3]));
        assert!(count("@@ -a\n").is_err());
    }

    #[test]
    fn a_rewrite_that_the_reference_formatter_does_not_make_is_not_made() {
        let text = "class A {\n  void a() {\n    if (b) c(1l);\n  }\n}\n";
        assert_eq!(formatted(text, &settings()), Ok(Some(text.to_owned())));
        assert_eq!(formatted("class", &settings()), Ok(None));
    }
}
