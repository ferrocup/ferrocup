//! The examples of the user guide, `docs/guide/`, run with the built `ferr` as their page shows them.
//!
//! `docs/design/user-guide.md` gives the form of an example. A change to what a page shows is made in
//! the page, by hand: this test never writes one.
#![expect(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "a test starts the binary, makes the files that it reads and says what it did not run"
)]

use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use ferrocup_config::Settings;
use ferrocup_text::SourceText;

/// The folder of the pages.
const GUIDE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/guide");
/// Every page of the guide.
const PAGES: [&str; 5] = [
    "README.md",
    "command-line.md",
    "configuration.md",
    "editor.md",
    "getting-started.md",
];
/// How many commands the examples of all pages run. It is changed by hand, so that none drops out
/// without someone seeing it.
const RUN: usize = 45;
/// How many files the examples of all pages compare after their commands. It is changed by hand too, so
/// that a label with a mistake in it, which is text like any other, does not go unseen.
const HELD: usize = 18;
/// How many blocks of all pages are marked as not run. It is changed by hand too.
const NOT_RUN: usize = 0;

/// What is wrong in a page, with the number of the line.
type Problem = (usize, String);

/// The examples of a page.
#[derive(Debug, Default)]
struct Page {
    /// The steps below each heading, with the line of each. They share a folder.
    projects: Vec<Vec<(usize, Step)>>,
    /// Why each block that is marked as not run is not.
    not_run: Vec<String>,
    /// Each `toml` block, with its line and the place of its project in `projects`.
    settings: Vec<(usize, usize, String)>,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// A file is written.
    Write { path: String, text: String },
    /// A file has to hold this.
    Holds { path: String, text: String },
    /// `ferr` is run.
    Run {
        arguments: Vec<String>,
        /// The file on standard input.
        input: Option<String>,
        prints: Vec<String>,
        exits: i32,
        any_order: bool,
    },
}

/// What stands before a block and says what it is.
#[derive(Debug, Default)]
struct Before {
    /// The path of a file, whether the block is what it holds afterwards, and the line.
    label: Option<(String, bool, usize)>,
    exits: Option<i32>,
    any_order: bool,
    not_run: Option<String>,
    /// The line of the last mark.
    mark: Option<usize>,
}

impl Before {
    /// Asks that nothing waits for a block that did not come.
    fn is_used(&self) -> Result<(), Problem> {
        if let Some((path, _, line)) = &self.label {
            return Err((*line, format!("no block follows the label of {path}")));
        }
        self.mark.map_or(Ok(()), |line| {
            Err((line, "no `console` block follows the mark".to_owned()))
        })
    }

    /// Reads a line that is a mark or a label. Any other line of text ends what waited for a block.
    fn read(&mut self, number: usize, line: &str) -> Result<(), Problem> {
        if let Some(mark) = line.strip_prefix("<!-- example") {
            let unknown = || (number, format!("this is no mark of an example: {line}"));
            let mark = mark
                .strip_prefix(": ")
                .and_then(|mark| mark.strip_suffix(" -->"));
            let mark = mark.ok_or_else(unknown)?;
            if let Some(code) = mark.strip_prefix("exits ") {
                self.exits = Some(code.parse().map_err(|_| unknown())?);
            } else if let Some(reason) = mark.strip_prefix("not run, ") {
                self.not_run = Some(reason.to_owned());
            } else if mark == "any order" {
                self.any_order = true;
            } else {
                return Err(unknown());
            }
            self.mark = Some(number);
        } else if !line.trim().is_empty() {
            self.is_used()?;
            if let Some((path, afterwards)) = label(line) {
                let is_inside = path
                    .split('/')
                    .all(|name| !["", ".", ".."].contains(&name) && !name.contains(['\\', ':']));
                if !is_inside {
                    return Err((number, format!("{path} is not a path inside the project")));
                }
                self.label = Some((path.to_owned(), afterwards, number));
            }
        }
        Ok(())
    }
}

/// The path that a label names, and whether it is of a file afterwards.
fn label(line: &str) -> Option<(&str, bool)> {
    let line = line.strip_prefix('`')?.strip_suffix(':')?;
    let (path, afterwards) = line
        .strip_suffix(" afterwards")
        .map_or((line, false), |path| (path, true));
    let path = path.strip_suffix('`')?;
    (!path.contains('`')).then_some((path, afterwards))
}

/// Reads the examples of a page.
fn read(text: &str) -> Result<Page, Problem> {
    let mut page = Page::default();
    page.projects.push(Vec::new());
    let mut before = Before::default();
    let mut lines = text.lines().enumerate();
    while let Some((at, line)) = lines.next() {
        let number = at + 1;
        let start = line.trim_start();
        let ticks = start.len() - start.trim_start_matches('`').len();
        if ticks < 3 {
            if start.starts_with("$ ferr") {
                return Err((number, "a command is outside a `console` block".to_owned()));
            }
            if line.starts_with('#') {
                before.is_used()?;
                page.projects.push(Vec::new());
            } else {
                before.read(number, line)?;
            }
            continue;
        }
        let (fence, language) = start.split_at(ticks);
        let indent = line.len() - start.len();
        let mut block = Vec::new();
        loop {
            let (_, line) = lines
                .next()
                .ok_or_else(|| (number, "the block has no end".to_owned()))?;
            if line.trim() == fence {
                break;
            }
            block.push(line.get(indent..).unwrap_or_default());
        }
        let before = std::mem::take(&mut before);
        if language == "console" {
            let project = page.projects.last_mut().unwrap();
            console(number, &block, before, project, &mut page.not_run)?;
            continue;
        }
        if let Some(line) = block.iter().position(|line| line.starts_with("$ ferr")) {
            let number = number + line + 1;
            return Err((number, "a command is outside a `console` block".to_owned()));
        }
        if language == "toml" {
            let text = block.iter().flat_map(|line| [line, "\n"]).collect();
            page.settings.push((number, page.projects.len() - 1, text));
        }
        let project = page.projects.last_mut().unwrap();
        if let Some((path, afterwards, _)) = before.label {
            let text = block.iter().flat_map(|line| [line, "\n"]).collect();
            let step = if afterwards {
                Step::Holds { path, text }
            } else {
                Step::Write { path, text }
            };
            project.push((number, step));
        } else {
            before.is_used()?;
        }
    }
    before.is_used()?;
    Ok(page)
}

/// Reads a `console` block, whose first line has the number after `number`.
fn console(
    number: usize,
    block: &[&str],
    before: Before,
    project: &mut Vec<(usize, Step)>,
    not_run: &mut Vec<String>,
) -> Result<(), Problem> {
    if let Some((path, ..)) = before.label {
        return Err((
            number,
            format!("the label of {path} is for no `console` block"),
        ));
    }
    if !block.first().is_some_and(|line| line.starts_with("$ ")) {
        return Err((number, "the block does not start with a command".to_owned()));
    }
    if let Some(reason) = before.not_run {
        not_run.push(reason);
        return Ok(());
    }
    for (at, line) in block.iter().enumerate() {
        let number = number + at + 1;
        let Some(command) = line.strip_prefix('$') else {
            // The line belongs to the command above it.
            let Some((_, Step::Run { prints, .. })) = project.last_mut() else {
                return Err((number, "no command is above the line".to_owned()));
            };
            if *line == "..." && prints.iter().any(|line| line == "...") {
                return Err((number, "a second `...` for one command".to_owned()));
            }
            prints.push((*line).to_owned());
            continue;
        };
        let mut words = command.split(' ').skip(1);
        if words.next() != Some("ferr") {
            return Err((number, "only `ferr` can be run".to_owned()));
        }
        let mut arguments: Vec<String> = words.map(str::to_owned).collect();
        let mut input = None;
        if let Some(at) = arguments.iter().position(|word| word == "<") {
            let file = arguments.split_off(at);
            let [_, file] = file.as_slice() else {
                return Err((number, "one path has to follow `<`".to_owned()));
            };
            input = Some(file.clone());
        }
        if arguments
            .iter()
            .any(|word| word.is_empty() || word.contains(['|', '$', '"', '\'', '>']))
        {
            return Err((number, "the command needs a shell".to_owned()));
        }
        project.push((
            number,
            Step::Run {
                arguments,
                input,
                prints: Vec::new(),
                exits: 0,
                any_order: before.any_order,
            },
        ));
    }
    if let Some((_, Step::Run { exits, .. })) = project.last_mut() {
        *exits = before.exits.unwrap_or(0);
    }
    Ok(())
}

/// A folder for one project, which is removed when this is dropped.
struct Folder(PathBuf);

impl Folder {
    /// A folder with nothing in it but a `.git`, so that no `.gitignore` file above it is read.
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "guide-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir_all(folder.join(".git")).unwrap();
        Self(folder)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The `ferrocup.toml` in a folder above `folder`, which `ferr` would read for a project without one.
fn settings_above(folder: &Path) -> Option<PathBuf> {
    folder
        .ancestors()
        .skip(1)
        .map(|folder| folder.join("ferrocup.toml"))
        .find(|file| file.exists())
}

/// Runs the examples of a page, and gives how many commands and how many files to compare there were.
fn run(page: &Page) -> Result<(usize, usize), Problem> {
    let (mut commands, mut held) = (0, 0);
    for project in &page.projects {
        let folder = Folder::new();
        for (number, step) in project {
            commands += usize::from(matches!(step, Step::Run { .. }));
            held += usize::from(matches!(step, Step::Holds { .. }));
            take(step, &folder).map_err(|problem| (*number, problem))?;
        }
    }
    Ok((commands, held))
}

/// Takes one step of a project in its folder.
fn take(step: &Step, folder: &Folder) -> Result<(), String> {
    match step {
        Step::Write { path, text } => folder.write(path, text),
        Step::Holds { path, text } => {
            let held = fs::read(folder.0.join(path)).map_err(|error| format!("{path}: {error}"))?;
            if held != text.as_bytes() {
                let held = String::from_utf8_lossy(&held);
                return Err(format!("{path} holds something else:\n{held}"));
            }
        }
        Step::Run {
            arguments,
            input,
            prints,
            exits,
            any_order,
        } => {
            let input = match input {
                None => Stdio::null(),
                Some(path) => File::open(folder.0.join(path))
                    .map_err(|error| format!("{path}: {error}"))?
                    .into(),
            };
            // Both streams go to one pipe, in the order in which they are written.
            let (mut reader, writer) = std::io::pipe().unwrap();
            let mut command = Command::new(env!("CARGO_BIN_EXE_ferr"));
            command
                .args(arguments)
                .current_dir(&folder.0)
                .stdin(input)
                .stdout(writer.try_clone().unwrap())
                .stderr(writer);
            let mut started = command.spawn().unwrap();
            // The pipe ends when no one can write to it any more, this command included.
            drop(command);
            let mut printed = String::new();
            reader.read_to_string(&mut printed).unwrap();
            let code = started.wait().unwrap().code();
            if code != Some(*exits) {
                return Err(format!("it exits with {code:?} and prints:\n{printed}"));
            }
            if !is_shown(&printed, prints, *any_order) {
                return Err(format!("it prints something else:\n{printed}"));
            }
        }
    }
    Ok(())
}

/// Whether what was printed is what the page shows.
fn is_shown(printed: &str, shown: &[String], any_order: bool) -> bool {
    // Every line ends, and a carriage return is part of its line.
    let mut printed: Vec<&str> = printed.split('\n').collect();
    if printed.pop() != Some("") {
        return false;
    }
    let shown: Vec<&str> = shown.iter().map(String::as_str).collect();
    // A `...` stands for any number of lines between the two parts.
    let mut parts = shown.split(|line| *line == "...");
    let (start, end) = (parts.next().unwrap_or_default(), parts.next());
    if any_order {
        let is_there = [start, end.unwrap_or_default()]
            .concat()
            .iter()
            .all(|line| {
                let at = printed.iter().position(|printed| printed == line);
                at.map(|at| printed.remove(at)).is_some()
            });
        return is_there && (end.is_some() || printed.is_empty());
    }
    end.map_or(printed == start, |end| {
        printed.len() >= start.len() + end.len()
            && printed.starts_with(start)
            && printed.ends_with(end)
    })
}

/// What Ferrocup reads from a `ferrocup.toml`: its settings, or the words of each mistake in it.
fn settings(text: &str) -> Result<Settings, Vec<String>> {
    let file = ferrocup_config::read(&SourceText::from_string(text.to_owned()).unwrap());
    let problems = file.problems().iter();
    let problems = problems.map(|problem| problem.to_diagnostic().message().to_owned());
    file.settings().cloned().ok_or_else(|| problems.collect())
}

/// The mistakes in the `toml` blocks of a page that no command of their project shows.
fn mistakes(page: &Page) -> Vec<Problem> {
    let mut found = Vec::new();
    for (line, project, text) in &page.settings {
        let shown: Vec<&String> = page
            .projects
            .get(*project)
            .into_iter()
            .flatten()
            .filter_map(|(_, step)| match step {
                Step::Run { prints, .. } => Some(prints),
                Step::Write { .. } | Step::Holds { .. } => None,
            })
            .flatten()
            .collect();
        for mistake in settings(text).err().unwrap_or_default() {
            if !shown.iter().any(|line| line.contains(&mistake)) {
                found.push((*line, format!("the settings have a mistake: {mistake}")));
            }
        }
    }
    found
}

/// The keys that a page has a section for, each with whether it is one of the formatter's and with its
/// default, which is `None` where a file has to set the key.
fn keys(page: &str) -> Vec<(bool, String, Option<String>)> {
    let mut keys: Vec<(bool, String, Option<String>)> = Vec::new();
    let mut of_the_formatter = false;
    let mut in_a_block = false;
    for line in page.lines() {
        if line.starts_with("```") {
            in_a_block = !in_a_block;
        } else if in_a_block {
            // A comment of a block starts as a heading does.
        } else if let Some(heading) = line.strip_prefix("## ") {
            of_the_formatter = heading == "The formatter table";
        } else if let Some(key) = line.strip_prefix("### ") {
            keys.push((of_the_formatter, key.to_owned(), None));
        } else if let Some(default) = line.strip_prefix("- **Default:** `")
            && let Some((_, _, of_the_key)) = keys.last_mut()
        {
            *of_the_key = default.split('`').next().map(str::to_owned);
        }
    }
    keys
}

/// The numbers in the form of a version that are not the version of Ferrocup, with their lines. The
/// guide names no version of anything else. Where it shows what another version does, it writes 0.0.0,
/// which no `ferr` has.
fn other_versions(text: &str) -> Vec<Problem> {
    let mut others = Vec::new();
    for (at, line) in text.lines().enumerate() {
        for word in line.split(|c: char| !c.is_ascii_digit() && c != '.') {
            let word = word.trim_matches('.');
            let is_known = [env!("CARGO_PKG_VERSION"), "0.0.0"].contains(&word);
            if word.split('.').count() == 3 && !is_known {
                others.push((at + 1, format!("{word} is not the version of Ferrocup")));
            }
        }
    }
    others
}

#[test]
fn every_example_does_what_its_page_shows() {
    let above = settings_above(&Folder::new().0);
    assert_eq!(above, None, "`ferr` would read this file");
    let mut found: Vec<String> = fs::read_dir(GUIDE)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    found.sort_unstable();
    assert_eq!(
        found, PAGES,
        "the files of the guide are not the ones named here"
    );
    let mut problems = Vec::new();
    let (mut commands, mut held, mut not_run) = (0, 0, 0);
    for name in PAGES {
        let text = fs::read_to_string(Path::new(GUIDE).join(name)).unwrap();
        let mut wrong = other_versions(&text);
        let result = read(&text).and_then(|page| {
            for reason in &page.not_run {
                println!("not run in {name}: {reason}");
            }
            not_run += page.not_run.len();
            wrong.extend(mistakes(&page));
            run(&page)
        });
        match result {
            Ok((run, compared)) => {
                commands += run;
                held += compared;
            }
            Err(problem) => wrong.push(problem),
        }
        for (line, problem) in wrong {
            problems.push(format!("docs/guide/{name}:{line}: {problem}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert_eq!(
        (commands, held, not_run),
        (RUN, HELD, NOT_RUN),
        "commands run, files compared after them, and blocks not run"
    );
}

#[test]
fn the_configuration_page_has_every_key_with_its_default() {
    let text = concat!(
        "java-version = 21\nferrocup-version = \"",
        env!("CARGO_PKG_VERSION"),
        "\"\n"
    );
    // Written out, settings name every key, and say which of them the file did not set.
    let mut known = Vec::new();
    let mut of_the_formatter = false;
    for line in settings(text).unwrap().to_toml().lines() {
        if line.starts_with('[') {
            assert_eq!(line, "[formatter]", "the page has no part for this table");
            of_the_formatter = true;
        } else if let Some((key, value)) = line.split_once(" = ") {
            let default = value.strip_suffix(" # default").map(str::to_owned);
            known.push((of_the_formatter, key.to_owned(), default));
        }
    }
    let page = fs::read_to_string(Path::new(GUIDE).join("configuration.md")).unwrap();
    let mut described = keys(&page);
    // The page has the required keys first.
    known.sort_unstable();
    described.sort_unstable();
    assert_eq!(described, known);
}

/// The examples of the reader and the runner themselves.
mod made_up {
    use super::*;

    const PAGE: &str = "\
# A page

`ferrocup.toml`:

```toml
ferrocup-version = \"VERSION\"
java-version = 21
```

`src/Hello.java`:

```java
class Hello{}
```

Text between.

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
$ ferr --version
ferr VERSION
```

`src/Hello.java` afterwards:

```java
class Hello {}
```

## Standard input

`ferrocup.toml`:

```toml
ferrocup-version = \"VERSION\"
java-version = 21
```

`other.txt`:

```java
class Hello{}
```

```console
$ ferr fmt --stdin-filepath Hello.java < other.txt
class Hello {}
```

## Without the files of the section above

<!-- example: exits 2 -->

```console
$ ferr config
...
```

<!-- example: not run, it needs a release -->

```console
$ ferr fmt
```
";

    /// The result of the page once `from` is `to` in it.
    fn changed(from: &str, to: &str) -> Result<((usize, usize), Vec<String>), Problem> {
        assert!(PAGE.contains(from), "{from}");
        let text = PAGE.replacen(from, to, 1);
        let page = read(&text.replace("VERSION", env!("CARGO_PKG_VERSION")))?;
        run(&page).map(|counts| (counts, page.not_run))
    }

    #[test]
    fn a_page_that_is_right_passes() {
        let not_run = vec!["it needs a release".to_owned()];
        assert_eq!(changed("", ""), Ok(((4, 1), not_run)));
    }

    #[test]
    fn what_a_page_shows_wrongly_is_found() {
        for (from, to, line, problem) in [
            (
                "1 file written",
                "2 files written",
                19,
                "it prints something else",
            ),
            ("ferr VERSION\n", "", 21, "it prints something else"),
            (
                "class Hello {}\n",
                "class Hello { }\n",
                27,
                "src/Hello.java holds something else",
            ),
            (
                "`src/Hello.java` after",
                "`src/Other.java` after",
                27,
                "src/Other.java: ",
            ),
            ("exits 2", "exits 1", 56, "it exits with Some(2)"),
            (
                "<!-- example: exits 2 -->\n",
                "\n",
                56,
                "it exits with Some(2)",
            ),
            ("< other.txt", "< another.txt", 47, "another.txt: "),
        ] {
            let (at, said) = changed(from, to).unwrap_err();
            assert_eq!(at, line, "{to}: {said}");
            assert!(said.starts_with(problem), "{to}: {said}");
        }
    }

    #[test]
    fn an_example_that_would_be_missed_is_found() {
        for (from, to, problem) in [
            (
                "```console\n$ ferr fmt\n1",
                "```sh\n$ ferr fmt\n1",
                "a command is outside a `console` block",
            ),
            (
                "Text between.",
                "$ ferr fmt",
                "a command is outside a `console` block",
            ),
            (
                "$ ferr config\n",
                "ferr config\n",
                "the block does not start with a command",
            ),
            (
                "$ ferr config\n",
                "$ cargo build\n",
                "only `ferr` can be run",
            ),
            (
                "$ ferr config\n",
                "$ ferr config | less\n",
                "the command needs a shell",
            ),
            (
                "$ ferr config\n",
                "$ ferr  config\n",
                "the command needs a shell",
            ),
            ("< other.txt", "<", "one path has to follow `<`"),
            ("...\n", "...\na\n...\n", "a second `...` for one command"),
            ("exits 2 -->", "exit 2 -->", "this is no mark of an example"),
            (
                "example: not run, it needs a release",
                "example: not run",
                "this is no mark of an example",
            ),
            (
                "example: exits",
                "example exits",
                "this is no mark of an example",
            ),
            ("$ ferr fmt\n```\n", "$ ferr fmt\n", "the block has no end"),
            (
                "Text between.",
                "`A.java`:",
                "the label of A.java is for no `console` block",
            ),
            (
                "Text between.",
                "`A.java`:\n\nText.",
                "no block follows the label of A.java",
            ),
            (
                "Text between.",
                "<!-- example: any order -->\n\nText.",
                "no `console` block follows",
            ),
            (
                "Text between.",
                "<!-- example: any order -->\n\n```sh\n```",
                "no `console` block follows",
            ),
            (
                "`other.txt`:",
                "`../other.txt`:",
                "../other.txt is not a path inside",
            ),
        ] {
            // The last block is at the end, so a change to its own text has to find it.
            let result = if from.starts_with("$ ferr fmt\n```") {
                read(&PAGE.replace(from, to)).map(|_| ((0, 0), Vec::new()))
            } else {
                changed(from, to)
            };
            let (_, said) = result.unwrap_err();
            assert!(said.starts_with(problem), "{to}: {said}");
        }
        let (line, said) = read("# A page\n\n`A.java`:\n").unwrap_err();
        assert_eq!(
            (line, said.as_str()),
            (3, "no block follows the label of A.java")
        );
    }

    #[test]
    fn a_mistake_in_settings_has_to_be_shown() {
        let page = |printed: &str| {
            let version = env!("CARGO_PKG_VERSION");
            read(&format!(
                "# A\n\n```toml\nferrocup-version = \"{version}\"\njava-version = 7\n```\n\n\
                 ```console\n$ ferr fmt\n{printed}\n```\n\n# B\n\n```toml\njava-version = 21\n```\n"
            ))
        };
        let lines = |printed: &str| -> Vec<usize> {
            let problems = mistakes(&page(printed).unwrap());
            problems.into_iter().map(|(line, _)| line).collect()
        };
        assert_eq!(lines("..."), [3, 15]);
        let page = page("...").unwrap();
        let (_, _, text) = page.settings.first().unwrap();
        let said = settings(text).unwrap_err().join("");
        assert_eq!(lines(&format!("a.toml:2:16: error: {said}")), [15]);
    }

    #[test]
    fn the_sections_of_keys_are_read() {
        let page = "### a\n\n- **Default:** none.\n\n```toml\n### b\n```\n\n## The formatter table\n\n\
                    ### c\n\n- **Default:** `\"x\"`, always.\n\n## More\n\n### d\n";
        assert_eq!(
            keys(page),
            [
                (false, "a".to_owned(), None),
                (true, "c".to_owned(), Some("\"x\"".to_owned())),
                (false, "d".to_owned(), None),
            ]
        );
    }

    #[test]
    fn lines_are_compared_whole() {
        let shown = |lines: &[&str], any_order| {
            let lines: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
            is_shown("a\nb\nc\n", &lines, any_order)
        };
        for lines in [
            &["a", "b", "c"][..],
            &["..."],
            &["a", "..."],
            &["a", "...", "c"],
        ] {
            assert!(shown(lines, false), "{lines:?}");
            assert!(shown(lines, true), "{lines:?}");
        }
        for lines in [&["c", "b", "a"][..], &["c", "...", "a"]] {
            assert!(!shown(lines, false), "{lines:?}");
            assert!(shown(lines, true), "{lines:?}");
        }
        for lines in [
            &["a", "b"][..],
            &["a", "b", "...", "b", "c"],
            &["d", "..."],
            &[],
        ] {
            assert!(!shown(lines, false), "{lines:?}");
            assert!(!shown(lines, true), "{lines:?}");
        }
        assert!(is_shown("", &[], false));
        for printed in ["a", "a\r\n", "a \n", "a\n\n"] {
            assert!(!is_shown(printed, &["a".to_owned()], false), "{printed:?}");
        }
    }

    #[test]
    fn a_settings_file_above_the_folder_is_found() {
        let folder = Folder::new();
        let below = folder.0.join("a/b");
        assert_eq!(settings_above(&below), None);
        folder.write("ferrocup.toml", "");
        assert_eq!(settings_above(&below), Some(folder.0.join("ferrocup.toml")));
        // The folder's own is the project's.
        assert_eq!(settings_above(&folder.0), None);
    }

    #[test]
    fn another_version_is_found() {
        let version = env!("CARGO_PKG_VERSION");
        let text = format!(
            "ferr-{version}-x86_64.zip, v{version}/ and {version}.\nJava 21, 1.8, 1.2.3.4, 0.0.0\n"
        );
        assert_eq!(other_versions(&text), []);
        for text in ["a\nferr 9.8.7\n", "a\nv9.8.7/docs\n", "a\nIt is 9.8.7.\n"] {
            let problem = (2, "9.8.7 is not the version of Ferrocup".to_owned());
            assert_eq!(other_versions(text), [problem], "{text}");
        }
    }
}
