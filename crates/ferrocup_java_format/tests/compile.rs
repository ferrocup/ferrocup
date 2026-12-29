//! Compiles programs as they are written and as the formatter leaves them, and compares the class
//! files.
//!
//! `compile/` has a folder for each rewrite, with the name of the option that turns it off. Each
//! folder in it is a program. It is compiled by the JDK of each compared version of Java that its
//! files are valid at. To add a rewrite, or something that one must not change, add a folder.
//!
//! The compiling needs JDKs, so it runs only when it is asked for, with `just compile-rewrites`.
//! What javac gave is kept below `target/`, and is used again for the same input.
//! `docs/design/formatter.md` says what the check is for and what is kept, under "Each rewrite beyond
//! layout is one module and one allowance, and most have an option".
#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a helper of tests, whose files are in the repository"
)]
#![expect(
    clippy::print_stdout,
    reason = "a run says what it compiled, so that one that compiled too little is seen"
)]
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "a test may read the files of its own crate, and this one runs a JDK"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, thread};

use ferrocup_config::{FERROCUP_VERSION, FormatterSettings, read};
use ferrocup_java_format::format;
use ferrocup_java_parser::parse;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, apply_edits};

mod kept_results;
use kept_results::{Compiled, Input, Kept, empty_folder};

/// The rewrites that are built, by the options that turn them off. A folder of each has to be there.
/// The change that builds a rewrite moves its option here from [`NOT_BUILT`].
const BUILT: [&str; 12] = [
    "add-braces",
    "format-doc-comments",
    "reflow-long-strings",
    "remove-empty-annotation-parentheses",
    "remove-lambda-parameter-parentheses",
    "remove-redundant-semicolons",
    "remove-unused-imports",
    "reorder-modifiers",
    "sort-doc-tags",
    "sort-imports",
    "sort-module-directives",
    "uppercase-long-suffix",
];

/// The options of the rewrites that are not built. A folder of one is a mistake until it is built.
const NOT_BUILT: [&str; 0] = [];

/// Files by their paths in a folder, with a `/` between the parts.
type Files<T> = BTreeMap<String, T>;

/// The arguments of javac before the files. The class files have no debugging information, because the
/// lines change with the layout.
const ARGUMENTS: [&str; 7] = [
    "-g:none",
    "-proc:none",
    "-nowarn",
    "-encoding",
    "UTF-8",
    "-d",
    "../classes",
];

/// The JDK of one version.
struct Jdk {
    version: JavaVersion,
    home: PathBuf,
    /// What the JDK says it is.
    build: String,
}

impl Jdk {
    /// The JDK of a version, which has to be the build that `tools/jdks.txt` names.
    fn of(version: &str) -> Self {
        let variables = ["X64", "ARM64"].map(|machine| format!("JAVA_HOME_{version}_{machine}"));
        let home = variables.iter().find_map(env::var_os);
        let home =
            home.unwrap_or_else(|| panic!("set {} to a JDK {version}", variables.join(" or ")));
        let mut jdk = Self {
            version: JavaVersion::new(version.parse().unwrap()).unwrap(),
            home: PathBuf::from(home),
            build: String::new(),
        };
        jdk.build = jdk.asked_build();
        let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/jdks.txt");
        let list = fs::read_to_string(list).unwrap();
        let build = list
            .lines()
            .find_map(|line| line.strip_prefix(version)?.strip_prefix(' '))
            .unwrap_or_else(|| panic!("tools/jdks.txt has no JDK for Java {version}"));
        assert_eq!(jdk.build, build, "the JDK {version} of tools/jdks.txt");
        jdk
    }

    /// What the JDK says it is, as `tools/jdks.txt` has it.
    fn asked_build(&self) -> String {
        let output = self
            .command("java")
            .args(["-XshowSettings:properties", "-version"])
            .output()
            .unwrap();
        let text = String::from_utf8(output.stderr).unwrap();
        let property = |name: &str| {
            text.lines()
                .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix(" = "))
                .unwrap_or_else(|| panic!("{name} is not in:\n{text}"))
                .to_owned()
        };
        format!(
            "{} {}",
            property("java.runtime.version"),
            property("java.vendor")
        )
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(self.home.join("bin").join(program));
        // Options that nobody sees would be a part of what is compared.
        for variable in [
            "JAVA_TOOL_OPTIONS",
            "_JAVA_OPTIONS",
            "JDK_JAVA_OPTIONS",
            "JDK_JAVAC_OPTIONS",
            "CLASSPATH",
        ] {
            command.env_remove(variable);
        }
        command
    }

    /// The class files that javac makes of some files, which are written to `folder`, or what it
    /// refuses them with. What javac 8 makes of imports can depend on the order that it is given the
    /// files in, so `is_reversed` gives them from the last to the first.
    ///
    /// A result that is kept for the same input is taken, and written to `folder` as well.
    fn compile(
        &self,
        files: &Files<String>,
        folder: &Path,
        is_reversed: bool,
        kept: &Kept,
    ) -> Compiled {
        let [sources, classes] = ["sources", "classes"].map(|part| folder.join(part));
        if folder.exists() {
            fs::remove_dir_all(folder).unwrap();
        }
        fs::create_dir_all(&classes).unwrap();
        write_folder(&sources, files);
        let mut paths: Vec<&String> = files.keys().collect();
        if is_reversed {
            paths.reverse();
        }
        let input = input(&self.build, &self.home, &ARGUMENTS, &paths, files);
        if let Some(result) = kept.get(&input) {
            if let Ok(files) = &result {
                write_folder(&classes, files);
            }
            return result;
        }
        let output = self
            .command("javac")
            .current_dir(&sources)
            .args(ARGUMENTS)
            .args(paths)
            .output()
            .unwrap();
        let result = if output.status.success() {
            let classes = read_folder(&classes);
            assert!(!classes.is_empty(), "no class file in {}", folder.display());
            Ok(classes)
        } else {
            Err(String::from_utf8_lossy(&output.stderr).into_owned())
        };
        // A doubtful one is compiled again the next time.
        let is_doubtful = |error: &String| !is_refusal(error, files);
        if !result.as_ref().is_err_and(is_doubtful) {
            kept.keep(&input, &result);
        }
        result
    }
}

/// What is wrong with what javac gave for a program that Ferrocup refuses, unless javac refuses it too.
fn problem_with_refused(result: &Compiled, files: &Files<String>) -> Option<String> {
    match result {
        Ok(_) => Some("only Ferrocup refuses it".to_owned()),
        // It says nothing of the program.
        Err(error) if !is_refusal(error, files) => Some(format!("javac could not say: {error}")),
        Err(_) => None,
    }
}

/// Whether javac says that something is wrong in the files, and nothing else. Its exit code is the same
/// when it cannot start or cannot write a class file, which can go well the next time.
fn is_refusal(error: &str, files: &Files<String>) -> bool {
    let mut errors = error
        .lines()
        .filter(|line| line.contains("error: "))
        .peekable();
    let is_of_a_file = |line: &str| {
        let place = line.split_once(": error: ").map(|(place, _)| place);
        let path = place.and_then(|place| place.rsplit_once(':'));
        path.is_some_and(|(path, _)| files.contains_key(path)) && !line.contains(" error while ")
    };
    errors.peek().is_some() && errors.all(is_of_a_file)
}

/// All that a result of javac depends on. The environment is not in it: [`Jdk::command`] takes out the
/// variables that javac reads options from.
fn input(
    build: &str,
    home: &Path,
    arguments: &[&str],
    paths: &[&String],
    files: &Files<String>,
) -> Input {
    let mut input = Input::default();
    input.add(build);
    input.add(home.to_str().unwrap());
    input.add(&arguments.len().to_string());
    for argument in arguments {
        input.add(argument);
    }
    for path in paths {
        input.add(path);
        input.add(&files[*path]);
    }
    input
}

/// Writes files into a folder.
fn write_folder<T: AsRef<[u8]>>(folder: &Path, files: &Files<T>) {
    for (path, bytes) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

/// The files of a folder and of the folders in it, without those that a system leaves there, which
/// start with a dot.
fn read_folder(folder: &Path) -> Files<Vec<u8>> {
    let mut files = Files::new();
    let mut folders = vec![(String::new(), folder.to_owned())];
    while let Some((start, folder)) = folders.pop() {
        for (name, path) in entries(&folder) {
            if path.is_dir() {
                folders.push((format!("{start}{name}/"), path));
            } else {
                files.insert(format!("{start}{name}"), fs::read(path).unwrap());
            }
        }
    }
    files
}

fn entries(folder: &Path) -> BTreeMap<String, PathBuf> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap())
        .map(|entry| (entry.file_name().into_string().unwrap(), entry.path()))
        .filter(|(name, _)| !name.starts_with('.'))
        .collect()
}

/// The programs of each rewrite, by the name of its option and then by their own.
fn programs() -> BTreeMap<String, BTreeMap<String, Files<String>>> {
    let text = |(path, bytes): (String, Vec<u8>)| {
        let is_java = Path::new(&path).extension() == Some("java".as_ref());
        assert!(is_java, "{path} is no Java file");
        (path, String::from_utf8(bytes).unwrap())
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compile");
    let programs = |path: &Path| {
        entries(path)
            .into_iter()
            .map(|(name, path)| (name, read_folder(&path).into_iter().map(text).collect()))
            .collect()
    };
    entries(&root)
        .into_iter()
        .map(|(option, path)| (option, programs(&path)))
        .collect()
}

/// The options that are on to show the rewrite of one. Block tags are only sorted in a comment that is
/// laid out.
fn alone(option: &str) -> Vec<&str> {
    let needed = (option == "sort-doc-tags").then_some("format-doc-comments");
    needed.into_iter().chain([option]).collect()
}

/// The settings with the rewrites of some options on, and all others off.
fn settings(on: &[&str]) -> FormatterSettings {
    let options = BUILT.iter().chain(&NOT_BUILT);
    let lines = options.map(|option| format!("{option} = {}\n", on.contains(option)));
    let text = format!(
        "ferrocup-version = \"{FERROCUP_VERSION}\"\njava-version = 8\n[formatter]\n{}",
        lines.collect::<String>()
    );
    let file = read(&SourceText::from_string(text).unwrap());
    assert_eq!(file.problems(), []);
    file.settings().unwrap().formatter().clone()
}

/// Each file as the formatter leaves it, or `None` when one has a syntax error at the version.
fn formatted(
    files: &Files<String>,
    version: JavaVersion,
    settings: &FormatterSettings,
) -> Option<Files<String>> {
    let formatted = |text: &String| {
        let text = Arc::new(SourceText::from_string(text.clone()).unwrap());
        let parsed = parse(&text, version).unwrap();
        let edits = parsed
            .errors
            .is_empty()
            .then(|| format(&parsed.tree, settings).unwrap())?;
        Some(apply_edits(text.as_str(), &edits).unwrap())
    };
    files
        .iter()
        .map(|(path, text)| Some((path.clone(), formatted(text)?)))
        .collect()
}

#[test]
fn each_rewrite_that_is_built_has_programs() {
    let programs = programs();
    let options: BTreeSet<&str> = programs.keys().map(String::as_str).collect();
    assert_eq!(options, BTreeSet::from(BUILT));
    for (option, programs) in &programs {
        let all = settings(&BUILT);
        let without: Vec<&str> = BUILT.into_iter().filter(|built| built != option).collect();
        for (name, files) in programs {
            // The rewrite has to change each program at one version or more, or it shows nothing.
            let is_changed = JavaVersion::all().any(|version| {
                let layout = formatted(files, version, &settings(&[]));
                layout.is_some()
                    && layout != formatted(files, version, &settings(&alone(option)))
                    && formatted(files, version, &settings(&without))
                        != formatted(files, version, &all)
            });
            assert!(is_changed, "{option} does not change {option}/{name}");
        }
    }
}

/// What one JDK gave for a program.
struct Outcome {
    /// Whether the program is valid at the version.
    is_compiled: bool,
    wrong: Vec<String>,
}

/// Compiles a program of an option with one JDK, as it is written and as the formatter leaves it.
fn check(
    jdk: &Jdk,
    (option, name): (&str, &str),
    files: &Files<String>,
    root: &Path,
    kept: &Kept,
) -> Outcome {
    let number = jdk.version.number();
    let name = format!("{option}/{name}");
    let folder = root.join(&name).join(number.to_string());
    let mut wrong = Vec::new();
    // The layout alone, the one rewrite, and all of them.
    let kinds = [&[][..], &alone(option), &BUILT];
    let results = kinds.map(|on| formatted(files, jdk.version, &settings(on)));
    let [Some(layout), Some(rewritten), Some(all)] = results else {
        // A program that only Ferrocup refuses would be passed over at this version.
        let before = jdk.compile(files, &folder.join("before"), false, kept);
        let problem = problem_with_refused(&before, files);
        wrong.extend(problem.map(|problem| format!("{name}, Java {number}: {problem}")));
        return Outcome {
            is_compiled: false,
            wrong,
        };
    };
    // Two of them can be the same text, such as where a rewrite leaves the file alone.
    let kinds = BTreeMap::from([(all, "all"), (rewritten, "rewrite"), (layout, "layout")]);
    // One file has one order.
    let orders = [("forward", false), ("reversed", true)];
    for (order, is_reversed) in orders.into_iter().take(files.len()) {
        let folder = folder.join(order);
        let compile = |files: &Files<String>, kind: &str| {
            jdk.compile(files, &folder.join(kind), is_reversed, kept)
        };
        let place = format!("{name}, Java {number}, {order}");
        let before = match compile(files, "before") {
            Ok(classes) => classes,
            Err(error) => {
                wrong.push(format!("{place}, as written: {error}"));
                continue;
            }
        };
        for (after, kind) in &kinds {
            wrong.extend(differences(
                &before,
                &compile(after, kind),
                &format!("{place}, {kind}"),
            ));
        }
    }
    Outcome {
        is_compiled: true,
        wrong,
    }
}

/// How a result differs from the class files of a program as it is written.
fn differences(before: &Files<Vec<u8>>, after: &Compiled, place: &str) -> Vec<String> {
    match after {
        Ok(after) => {
            let paths: BTreeSet<_> = before.keys().chain(after.keys()).collect();
            let paths = paths.into_iter();
            paths
                .filter(|path| before.get(*path) != after.get(*path))
                .map(|path| format!("{place}: {path}"))
                .collect()
        }
        Err(error) => vec![format!("{place}: {error}")],
    }
}

/// What `work` gives for each number below `count`, in their order, on some threads.
fn in_parallel<T: Send>(count: usize, threads: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let take = || {
        let numbers = std::iter::repeat_with(|| next.fetch_add(1, Ordering::Relaxed));
        let numbers = numbers.take_while(|number| *number < count);
        numbers
            .map(|number| (number, work(number)))
            .collect::<Vec<_>>()
    };
    let mut results: Vec<(usize, T)> = thread::scope(|scope| {
        let threads: Vec<_> = (0..threads.max(1)).map(|_| scope.spawn(take)).collect();
        let results = threads
            .into_iter()
            .flat_map(|thread| thread.join().unwrap());
        results.collect()
    });
    results.sort_by_key(|(number, _)| *number);
    results.into_iter().map(|(_, result)| result).collect()
}

#[test]
#[ignore = "it needs JDKs, which `just compile-rewrites` finds"]
fn each_rewrite_gives_the_same_class_files() {
    let versions = env::var("FERROCUP_COMPARED_VERSIONS").unwrap();
    let jdks: Vec<Jdk> = versions.split_whitespace().map(Jdk::of).collect();
    assert!(!jdks.is_empty());
    let target = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let root = target.join("compile");
    // Two runs at the same time would write into the same folders, and could keep a result of the
    // other's files. The system takes the lock back when the run ends in any way.
    let lock = fs::File::create(target.join("compile.lock")).unwrap();
    lock.lock().unwrap();
    let is_afresh = env::var("FERROCUP_COMPILE_AFRESH").is_ok_and(|value| !value.is_empty());
    let kept = Kept::new(target.join("compile-kept"), is_afresh);
    let programs = programs();
    let programs: Vec<(&str, &str, &Files<String>)> = programs
        .iter()
        .flat_map(|(option, programs)| {
            let programs = programs.iter();
            programs.map(move |(name, files)| (option.as_str(), name.as_str(), files))
        })
        .collect();
    // A half of the machine, because one JDK takes more than one thread.
    let threads = thread::available_parallelism().map_or(1, |all| all.get() / 2);
    let mut outcomes = in_parallel(programs.len() * jdks.len(), threads, |number| {
        let (option, name, files) = programs[number / jdks.len()];
        let jdk = &jdks[number % jdks.len()];
        check(jdk, (option, name), files, &root, &kept)
    })
    .into_iter();
    let mut wrong = Vec::new();
    for (option, name, _) in &programs {
        let mut compiled = Vec::new();
        for (jdk, outcome) in jdks.iter().zip(outcomes.by_ref()) {
            wrong.extend(outcome.wrong);
            if outcome.is_compiled {
                compiled.push(jdk.version.number().to_string());
            }
        }
        if compiled.is_empty() {
            wrong.push(format!("{option}/{name} is valid at no compared version"));
        }
        println!("{option}/{name}: compiled at Java {}", compiled.join(", "));
    }
    assert!(
        wrong.is_empty(),
        "the class files are not all the same, and are in {}:\n{}",
        root.display(),
        wrong.join("\n")
    );
}

/// The input of a small program, with one part of it changed by `change`.
fn input_of(change: &str) -> Input {
    let part = |name: &str, value: &str| {
        let is_changed = name == change;
        format!("{value}{}", if is_changed { " " } else { "" })
    };
    let files = Files::from([
        (part("path", "A.java"), part("source", "class A {}")),
        ("B.java".to_owned(), "class B {}".to_owned()),
    ]);
    let mut paths: Vec<&String> = files.keys().collect();
    if change == "order" {
        paths.reverse();
    }
    let home = PathBuf::from(part("home", "/jdk"));
    let arguments = [part("argument", "-nowarn"), "-d".to_owned()];
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    input(&part("build", "27+1"), &home, &arguments, &paths, &files)
}

#[test]
fn a_kept_result_is_used_only_for_the_same_input() {
    let folder = empty_folder("a_kept_result_is_used_only_for_the_same_input");
    let kept = Kept::new(folder.clone(), false);
    let same = input_of("nothing");
    assert_eq!(kept.get(&same), None);
    let classes: Compiled = Ok(Files::from([("A.class".to_owned(), vec![0, 1, 2])]));
    for result in [classes, Err("A.java:1: error".to_owned())] {
        kept.keep(&same, &result);
        assert_eq!(kept.get(&same), Some(result));
        for part in ["build", "home", "argument", "path", "source", "order"] {
            assert_eq!(kept.get(&input_of(part)), None, "another {part}");
        }
        assert_eq!(Kept::new(folder.clone(), true).get(&same), None);
    }
}

#[test]
fn an_entry_that_is_damaged_or_of_another_input_is_not_used() {
    let folder = empty_folder("an_entry_that_is_damaged_or_of_another_input_is_not_used");
    let kept = Kept::new(folder.clone(), false);
    let (one, other) = (input_of("nothing"), input_of("source"));
    let result: Compiled = Ok(Files::from([("A.class".to_owned(), vec![0, 1, 2])]));
    kept.keep(&one, &result);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    let whole = fs::read(kept.path(&one)).unwrap();
    // As if both inputs had one hash.
    fs::write(kept.path(&other), &whole).unwrap();
    assert_eq!(kept.get(&other), None);
    for at in 0..whole.len() {
        fs::write(kept.path(&one), &whole[..at]).unwrap();
        assert_eq!(kept.get(&one), None, "the first {at} bytes");
        let mut damaged = whole.clone();
        damaged[at] ^= 1;
        fs::write(kept.path(&one), damaged).unwrap();
        assert_eq!(kept.get(&one), None, "byte {at}");
    }
    kept.keep(&one, &result);
    assert_eq!(kept.get(&one), Some(result));
}

#[test]
fn only_an_error_in_the_files_is_a_refusal() {
    let files = Files::from([("p/A.java".to_owned(), String::new())]);
    for (error, expected) in [
        (
            "p/A.java:1: error: ';' expected\nint a\n     ^\n1 error\n",
            true,
        ),
        // The JVM cannot start, and says so on the other stream.
        ("", false),
        ("Error occurred during initialization of VM\n", false),
        (
            "p/A.java:1: error: error while writing A: p/A.class\n1 error\n",
            false,
        ),
        (
            "p/A.java:1: error: ';' expected\nerror: error reading a.jar\n2 errors\n",
            false,
        ),
        ("error: file not found: p/A.java\n", false),
        ("p/B.java:1: error: ';' expected\n1 error\n", false),
    ] {
        assert_eq!(is_refusal(error, &files), expected, "{error}");
    }
}

/// A program that Ferrocup refuses at a version is passed over only when javac refuses it too.
#[test]
fn a_program_is_not_passed_over_when_javac_could_not_start() {
    let files = Files::from([("p/A.java".to_owned(), String::new())]);
    let refused = Err("p/A.java:1: error: ';' expected\n1 error\n".to_owned());
    assert_eq!(problem_with_refused(&refused, &files), None);
    for result in [
        Ok(Files::new()),
        Err(String::new()),
        Err("Error occurred during initialization of VM\n".to_owned()),
    ] {
        assert!(
            problem_with_refused(&result, &files).is_some(),
            "{result:?}"
        );
    }
}

#[test]
fn a_kept_class_file_that_is_wrong_is_found() {
    let folder = empty_folder("a_kept_class_file_that_is_wrong_is_found");
    let kept = Kept::new(folder, false);
    let class = |byte| Files::from([("A.class".to_owned(), vec![byte])]);
    kept.keep(&input_of("nothing"), &Ok(class(1)));
    kept.keep(&input_of("source"), &Ok(class(2)));
    let [before, after] = ["nothing", "source"].map(|part| kept.get(&input_of(part)).unwrap());
    let before = before.unwrap();
    assert_eq!(differences(&before, &after, "all"), ["all: A.class"]);
    assert_eq!(
        differences(&before, &Ok(class(1)), "all"),
        Vec::<String>::new()
    );
    assert_eq!(
        differences(&before, &Ok(Files::new()), "all"),
        ["all: A.class"]
    );
    assert_eq!(
        differences(&before, &Err("no".to_owned()), "all"),
        ["all: no"]
    );
}

#[test]
fn work_on_threads_keeps_its_order() {
    for threads in [0, 1, 3, 20] {
        let results = in_parallel(10, threads, |number| {
            // The first ends last.
            thread::sleep(std::time::Duration::from_millis(10 - number as u64));
            number
        });
        assert_eq!(results, (0..10).collect::<Vec<_>>());
    }
}
