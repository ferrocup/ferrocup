//! Runs the reference formatter.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::{env, fs, process};

use crate::pin::Pin;

/// How many times the formatter is run at most, on its own output, before it has to leave a text as
/// it is.
const MOST_RUNS: usize = 5;

/// The variables from which a JVM takes options that nobody sees.
const JVM_OPTIONS: [&str; 3] = ["JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS"];

/// What the JVM is started with, before the file of the formatter.
const JVM_ARGUMENTS: [&str; 3] = ["-Duser.language=en", "-Duser.country=US", "-jar"];

/// What the formatter is given after its flags: `list` names the copies.
const LAST_ARGUMENTS: [&str; 2] = ["--replace", "@list"];

/// The one exception that says something of a copy: how the formatter writes it, and a place that it goes
/// through. The JDK's reader of Markdown comments throws it for some links, such as one with a line break
/// right after its `[`.
const CRASH: [&str; 2] = ["error: null", "java.util.NoSuchElementException"];
const CRASH_PLACE: &str = "jdk.internal.markdown.MarkdownTransformer$";

/// What the formatter makes of one input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// It gave this text, and left it as it is when it was run on it again. `runs` is how many runs
    /// changed something.
    Formatted { text: String, runs: usize },
    /// It refused the input, with this error.
    Refused(String),
}

/// What one run of the formatter gives for each text: its output, or the error it refused it with.
pub(crate) type Results = Vec<Result<String, String>>;

/// What a run gave that ended.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Run {
    /// A result for each text.
    Whole(Results),
    /// The formatter crashed on some of the texts, and did not say on which.
    Crashed,
}

/// The result for each text, from runs that can crash. Texts with one that crashes the formatter are run
/// again in halves, until it is alone. It is refused then.
fn results(
    texts: &[&str],
    run: &mut impl FnMut(&[&str]) -> Result<Run, String>,
) -> Result<Results, String> {
    if let Run::Whole(results) = run(texts)? {
        return Ok(results);
    }
    if texts.len() < 2 {
        let error = format!("error: the formatter crashed: {}", CRASH[1]);
        return Ok(vec![Err(error); texts.len()]);
    }
    let (first, second) = texts.split_at(texts.len() / 2);
    let mut given = results(first, run)?;
    given.extend(results(second, run)?);
    Ok(given)
}

/// Runs the formatter on each input, and again on what it gave, until nothing changes. `run` is one
/// run on some texts, and is told how many times the formatter was run on them before. An error comes
/// with the index of the input that it is about, if it is about one.
pub(crate) fn outcomes(
    inputs: &[&str],
    mut run: impl FnMut(usize, &[&str]) -> Result<Results, String>,
) -> Result<Vec<Outcome>, (Option<usize>, String)> {
    let mut outcomes = vec![Outcome::Refused(String::new()); inputs.len()];
    // The texts that may still change, each with the index of its input.
    let mut texts: Vec<(usize, String)> = inputs
        .iter()
        .map(|&text| text.to_owned())
        .enumerate()
        .collect();
    for runs in 0..=MOST_RUNS {
        if texts.is_empty() {
            break;
        }
        let given: Vec<&str> = texts.iter().map(|(_, text)| text.as_str()).collect();
        let results = run(runs, &given).map_err(|error| (None, error))?;
        if results.len() != texts.len() {
            let error = "a run gave another number of results than of texts";
            return Err((None, error.to_owned()));
        }
        let mut changed = Vec::new();
        for ((index, before), result) in texts.into_iter().zip(results) {
            let outcome = match result {
                Ok(after) if after == before => Outcome::Formatted { text: after, runs },
                Ok(after) => {
                    changed.push((index, after));
                    continue;
                }
                Err(error) if runs == 0 => Outcome::Refused(error),
                Err(error) => {
                    let error = format!("the formatter refused its own output: {error}");
                    return Err((Some(index), error));
                }
            };
            if let Some(place) = outcomes.get_mut(index) {
                *place = outcome;
            }
        }
        texts = changed;
    }
    if let Some((index, _)) = texts.first() {
        let error = format!("the formatter still changed its own output after {MOST_RUNS} runs");
        return Err((Some(*index), error));
    }
    Ok(outcomes)
}

/// The reference formatter, on the JDK that `JAVA_HOME` names.
pub(crate) struct Formatter<'a> {
    java: PathBuf,
    jar: &'a Path,
    /// What tells this formatter from another: the hash of its file, and the build and the folder of the
    /// JDK.
    identity: [String; 4],
}

/// A new folder that is removed when this is dropped.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        // A folder left behind is in the place for temporary files.
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl<'a> Formatter<'a> {
    /// Refuses a JDK of another Java version than the pinned one.
    pub(crate) fn new(pin: &Pin, jar: &'a Path) -> Result<Self, String> {
        let home = env::var_os("JAVA_HOME")
            .ok_or_else(|| format!("set JAVA_HOME to a JDK {}", pin.java))?;
        let java = Path::new(&home)
            .join("bin")
            .join(format!("java{}", env::consts::EXE_SUFFIX));
        let mut formatter = Self {
            java,
            jar,
            identity: Default::default(),
        };
        // The version goes to standard output, and the properties go to standard error.
        let output = finish(
            formatter
                .java()
                .args(["-XshowSettings:properties", "--version"]),
        )?;
        check_version(&String::from_utf8_lossy(&output.stdout), pin.java)?;
        let said = String::from_utf8_lossy(&output.stderr);
        formatter.identity = [
            pin.sha256.clone(),
            property(&said, "java.runtime.version")?,
            property(&said, "java.vendor")?,
            property(&said, "java.home")?,
        ];
        Ok(formatter)
    }

    /// Everything but the texts that what [`Formatter::run`] gives with these flags depends on.
    pub(crate) fn setup(&self, flags: &[String]) -> Vec<String> {
        let mut setup = self.identity.to_vec();
        setup.extend(JVM_ARGUMENTS.map(str::to_owned));
        setup.extend_from_slice(flags);
        setup.extend(LAST_ARGUMENTS.map(str::to_owned));
        setup
    }

    fn java(&self) -> Command {
        let mut java = Command::new(&self.java);
        for name in JVM_OPTIONS {
            java.env_remove(name);
        }
        java
    }

    /// What the formatter gives with these flags for each of `texts`. They are run in one JVM, unless it
    /// crashes on one.
    pub(crate) fn run(&self, flags: &[String], texts: &[&str]) -> Result<Results, String> {
        results(texts, &mut |texts| self.run_once(flags, texts))
    }

    /// One run with these flags on copies of `texts`, all in one JVM.
    fn run_once(&self, flags: &[String], texts: &[&str]) -> Result<Run, String> {
        let folder = env::temp_dir().join(format!("ferrocup-reference-{}", process::id()));
        fs::create_dir(&folder)
            .map_err(|error| format!("cannot make the folder {}: {error}", folder.display()))?;
        let folder = Folder(folder);

        let mut list = String::new();
        for (index, text) in texts.iter().enumerate() {
            let name = copy_name(index);
            // Writing to a string never fails.
            let _ = writeln!(list, "{name}");
            write(&folder.0.join(name), text)?;
        }
        write(&folder.0.join("list"), &list)?;

        // The formatter names a file in an error as it was given it, so it is run in the folder.
        let output = finish(
            self.java()
                .args(JVM_ARGUMENTS)
                .arg(self.jar)
                .args(flags)
                .args(LAST_ARGUMENTS)
                .current_dir(&folder.0),
        )?;
        let said = String::from_utf8_lossy(&output.stderr);
        let Some(errors) = errors(&said, texts.len(), output.status.code())? else {
            return Ok(Run::Crashed);
        };
        let results = errors
            .into_iter()
            .enumerate()
            .map(|(index, error)| match error {
                Some(error) => Ok(Err(error)),
                None => fs::read_to_string(folder.0.join(copy_name(index)))
                    .map(Ok)
                    .map_err(|error| format!("cannot read what the formatter wrote: {error}")),
            })
            .collect::<Result<_, String>>()?;
        Ok(Run::Whole(results))
    }
}

/// The name of the copy that the formatter is given.
fn copy_name(index: usize) -> String {
    format!("{index}.java")
}

/// What the formatter wrote to standard error without each [`CRASH`], and whether there was one. Another
/// exception stays in it, and so does this one when it was thrown in another place.
fn without_crashes(said: &str) -> (String, bool) {
    let lines: Vec<&str> = said.lines().collect();
    let (mut rest, mut crashed) = (String::new(), false);
    let mut from = lines.as_slice();
    while let Some((line, after)) = from.split_first() {
        if let Some(trace) = from.strip_prefix(&CRASH) {
            let end = trace.iter().position(|line| !line.starts_with("\tat "));
            let (trace, after) = trace.split_at(end.unwrap_or(trace.len()));
            if trace.iter().any(|line| line.contains(CRASH_PLACE)) {
                crashed = true;
                from = after;
                continue;
            }
        }
        rest.push_str(line);
        rest.push('\n');
        from = after;
    }
    (rest, crashed)
}

/// The first error for each of `count` copies, from what the formatter wrote to standard error and
/// the code that it ended with, which is 1 when it refused a copy. `None` when it crashed on a copy in the
/// one way that is known, which names no copy.
///
/// It refuses a copy with a line such as `3.java:1:9: error: ...` or `3.java:error: ...`. A run that
/// failed in any other way says nothing about any copy, not even about one that it names no error
/// for.
fn errors(
    said: &str,
    count: usize,
    code: Option<i32>,
) -> Result<Option<Vec<Option<String>>>, String> {
    let (rest, crashed) = without_crashes(said);
    let failed = || format!("the formatter failed: {}", said.trim());
    let mut errors = vec![None; count];
    for line in rest.lines() {
        // What Java writes for an exception, and what the formatter writes for one of its own.
        if ["Exception in thread", "java.lang.", "\tat ", "error:"]
            .iter()
            .any(|start| line.starts_with(start))
        {
            return Err(failed());
        }
        let named = line.split_once(".java:").and_then(|(index, error)| {
            let index: usize = index.parse().ok()?;
            Some((errors.get_mut(index)?, error))
        });
        let Some((place, error)) = named else {
            continue;
        };
        if !is_refusal(error) {
            return Err(failed());
        }
        place.get_or_insert_with(|| error.to_owned());
    }
    let refused = errors.iter().any(Option::is_some);
    if code != Some(i32::from(refused || crashed)) {
        return Err(failed());
    }
    Ok((!crashed).then_some(errors))
}

/// Whether what follows the name of a copy says that it was refused, and not that it could not be
/// read or written: `error: ...`, perhaps after a line and a column.
fn is_refusal(said: &str) -> bool {
    let place = said.find("error: ").and_then(|at| said.get(..at));
    place.is_some_and(|place| {
        place
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b':' || byte == b' ')
    })
}

/// Refuses a JDK whose `java --version` says that it is of another Java version than `pinned`.
fn check_version(said: &str, pinned: u32) -> Result<(), String> {
    match feature_version(said) {
        Some(version) if version == pinned => Ok(()),
        Some(version) => Err(format!(
            "JAVA_HOME is a JDK {version}, and the reference formatter is run on a JDK {pinned}"
        )),
        None => Err(format!(
            "the `java` of JAVA_HOME gives no version. Set JAVA_HOME to a JDK {pinned}"
        )),
    }
}

/// A property that `java -XshowSettings:properties` lists, such as `java.vendor`.
fn property(said: &str, name: &str) -> Result<String, String> {
    said.lines()
        .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix(" = "))
        .map(str::to_owned)
        .ok_or_else(|| format!("the `java` of JAVA_HOME does not give its `{name}`"))
}

/// The Java version in the output of `java --version`, such as 27 in `openjdk 27.0.1 2026-10-20`.
fn feature_version(said: &str) -> Option<u32> {
    let version = said.split_whitespace().nth(1)?;
    version.split(['.', '-', '+']).next()?.parse().ok()
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Runs a command to its end, with nothing to read.
fn finish(command: &mut Command) -> Result<Output, String> {
    command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot run {}: {error}", command.get_program().display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A formatter that takes one `x` from the end of a text, and refuses a text that is `no`.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "it stands for a run, which can fail"
    )]
    fn shorten(_: usize, texts: &[&str]) -> Result<Results, String> {
        let one = |text: &&str| match *text {
            "no" => Err("1:1: error: no".to_owned()),
            text => Ok(text.strip_suffix('x').unwrap_or(text).to_owned()),
        };
        Ok(texts.iter().map(one).collect())
    }

    #[test]
    fn a_text_is_formatted_until_nothing_changes() {
        let formatted = |text: &str, runs| Outcome::Formatted {
            text: text.to_owned(),
            runs,
        };
        assert_eq!(
            outcomes(&["a", "bxxx", "no", "cx", "dxxxxx"], shorten).unwrap(),
            [
                formatted("a", 0),
                formatted("b", 3),
                Outcome::Refused("1:1: error: no".to_owned()),
                formatted("c", 1),
                formatted("d", 5),
            ]
        );
    }

    #[test]
    fn an_output_that_does_not_settle_or_is_refused_is_an_error() {
        assert_eq!(
            outcomes(&["a", "bxxxxxx"], shorten).unwrap_err(),
            (
                Some(1),
                "the formatter still changed its own output after 5 runs".to_owned()
            )
        );
        assert_eq!(
            outcomes(&["nox"], shorten).unwrap_err(),
            (
                Some(0),
                "the formatter refused its own output: 1:1: error: no".to_owned()
            )
        );
    }

    #[test]
    fn an_error_belongs_to_the_copy_it_names() {
        let said = "1.java:1:9: error: first\nclass A }\n        ^\n1.java:2:1: error: second\n\
                    9.java:1:1: error: there is no such copy\n";
        let found = errors(said, 3, Some(1)).unwrap().unwrap();
        assert_eq!(found, [None, Some("1:9: error: first".to_owned()), None]);
        assert_eq!(errors("", 2, Some(0)).unwrap().unwrap(), [None, None]);
    }

    /// What the formatter writes when it crashes on a copy, with this place in the trace.
    fn crash(place: &str) -> String {
        format!(
            "error: null\njava.util.NoSuchElementException\n\tat java.base/java.util.List.getFirst(List.java)\n\
             \tat {place}(MarkdownTransformer.java)\n\tat com.google.A.b(A.java)\n"
        )
    }

    #[test]
    fn a_crash_on_a_markdown_comment_is_known_and_no_other_is() {
        let known = crash("jdk.internal.md/jdk.internal.markdown.MarkdownTransformer$Lower.visit");
        let refusal = "2.java:1:7: error: a\nclass {}\n      ^\n";
        for said in [
            known.clone(),
            known.repeat(2),
            format!("{refusal}{known}"),
            format!("{known}{refusal}{known}"),
        ] {
            assert_eq!(errors(&said, 3, Some(1)), Ok(None), "{said}");
        }
        for (said, code) in [
            (crash("java.base/java.util.Other.get"), Some(1)),
            (format!("{known}{}", crash("com.google.Other.get")), Some(1)),
            (format!("{known}java.lang.OutOfMemoryError\n"), Some(1)),
            (
                known.replace("java.util.NoSuch", "java.lang.NoSuch"),
                Some(1),
            ),
            (known.clone(), Some(0)),
            (known, None),
        ] {
            assert!(errors(&said, 3, code).is_err(), "{said}");
        }
    }

    #[test]
    fn a_text_that_crashes_the_formatter_is_refused_and_the_others_are_not() {
        let mut runs = Vec::new();
        let mut run = |texts: &[&str]| {
            runs.push(texts.concat());
            if texts.contains(&"!") {
                return Ok(Run::Crashed);
            }
            shorten(0, texts).map(Run::Whole)
        };
        let crashed =
            Err("error: the formatter crashed: java.util.NoSuchElementException".to_owned());
        let ok = |text: &str| Ok(text.to_owned());
        assert_eq!(
            results(&["a", "!", "bx", "no", "!"], &mut run).unwrap(),
            [
                ok("a"),
                crashed.clone(),
                ok("b"),
                Err("1:1: error: no".to_owned()),
                crashed
            ]
        );
        assert_eq!(
            runs,
            ["a!bxno!", "a!", "a", "!", "bxno!", "bx", "no!", "no", "!"]
        );
        assert!(results(&["a"], &mut |_| Err("failed".to_owned())).is_err());
    }

    #[test]
    fn a_failure_that_names_no_copy_is_not_a_refusal() {
        for (said, code) in [
            ("Unable to access jarfile", Some(1)),
            ("0.java:1:1: error: a", Some(0)),
            ("0.java:1:1: error: a", None),
            ("0.java:1:1: error: a", Some(134)),
            ("", None),
            // One copy is refused, and something else went wrong too.
            ("0.java:error: a\njava.lang.OutOfMemoryError", Some(1)),
            ("error: null\n0.java:error: a", Some(1)),
            (
                "0.java:error: a\n1.java: could not read file: 1.java",
                Some(1),
            ),
        ] {
            assert!(errors(said, 2, code).is_err(), "{said}");
        }
        // The words of the input are not those of a failure.
        let said = "0.java:1:1: error: a\n  String s = \"java.lang.A;";
        assert!(errors(said, 1, Some(1)).is_ok());
    }

    #[test]
    fn a_property_of_a_jdk_is_found_by_its_whole_name() {
        let said =
            "Property settings:\n    java.vendor.url = https://a.test\n    java.vendor = A, Inc.\n";
        assert_eq!(property(said, "java.vendor"), Ok("A, Inc.".to_owned()));
        assert!(property(said, "java.home").is_err());
    }

    #[test]
    fn the_version_of_a_jdk_is_the_first_number() {
        for (said, version) in [
            ("openjdk 27.0.1.1 2026-11-17\nOpenJDK Runtime", Some(27)),
            ("openjdk 27 2026-09-15", Some(27)),
            ("openjdk 28-ea 2027-03-16", Some(28)),
            ("Unrecognized option: --version", None),
            ("", None),
        ] {
            assert_eq!(feature_version(said), version, "{said}");
            assert_eq!(check_version(said, 27).is_ok(), version == Some(27));
        }
    }
}
