//! Compiles programs as they are written and as the formatter leaves them, and compares the class
//! files.
//!
//! `compile/` has a folder for each rewrite, with the name of the option that turns it off. Each
//! folder in it is a program. It is compiled by the JDK of each compared version of Java that its
//! files are valid at. To add a rewrite, or something that one must not change, add a folder.
//!
//! The compiling needs JDKs, so it runs only when it is asked for, with `just compile-rewrites`.
//! `docs/design/formatter.md` says what the check is for, under "Each rewrite beyond layout is one
//! module and one allowance, and most have an option".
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
    reason = "a test may read the files of its own crate, and this one runs a JDK"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::{env, fs};

use ferrocup_config::{FERROCUP_VERSION, FormatterSettings, read};
use ferrocup_java_format::format;
use ferrocup_java_parser::parse;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, apply_edits};

/// The rewrites that are built, by the options that turn them off. A folder of each has to be there.
/// The change that builds a rewrite moves its option here from [`NOT_BUILT`].
const BUILT: [&str; 7] = [
    "remove-empty-annotation-parentheses",
    "remove-redundant-semicolons",
    "remove-unused-imports",
    "reorder-modifiers",
    "sort-imports",
    "sort-module-directives",
    "uppercase-long-suffix",
];

/// The options of the rewrites that are not built. A folder of one is a mistake until it is built.
const NOT_BUILT: [&str; 5] = [
    "add-braces",
    "format-doc-comments",
    "reflow-long-strings",
    "remove-lambda-parameter-parentheses",
    "sort-doc-tags",
];

/// Files by their paths in a folder, with a `/` between the parts.
type Files<T> = BTreeMap<String, T>;

/// The JDK of one version.
struct Jdk {
    version: JavaVersion,
    home: PathBuf,
}

impl Jdk {
    /// The JDK of a version, which has to be the build that `tools/jdks.txt` names.
    fn of(version: &str) -> Self {
        let variables = ["X64", "ARM64"].map(|machine| format!("JAVA_HOME_{version}_{machine}"));
        let home = variables.iter().find_map(env::var_os);
        let home =
            home.unwrap_or_else(|| panic!("set {} to a JDK {version}", variables.join(" or ")));
        let jdk = Self {
            version: JavaVersion::new(version.parse().unwrap()).unwrap(),
            home: PathBuf::from(home),
        };
        let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/jdks.txt");
        let list = fs::read_to_string(list).unwrap();
        let build = list
            .lines()
            .find_map(|line| line.strip_prefix(version)?.strip_prefix(' '))
            .unwrap_or_else(|| panic!("tools/jdks.txt has no JDK for Java {version}"));
        assert_eq!(jdk.build(), build, "the JDK {version} of tools/jdks.txt");
        jdk
    }

    /// What the JDK says it is, as `tools/jdks.txt` has it.
    fn build(&self) -> String {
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
    /// refuses them with. No debugging information is in the class files, because the lines change
    /// with the layout. What javac 8 makes of imports can depend on the order that it is given the
    /// files in, so `is_reversed` gives them from the last to the first.
    fn compile(
        &self,
        files: &Files<String>,
        folder: &Path,
        is_reversed: bool,
    ) -> Result<Files<Vec<u8>>, String> {
        let [sources, classes] = ["sources", "classes"].map(|part| folder.join(part));
        if folder.exists() {
            fs::remove_dir_all(folder).unwrap();
        }
        fs::create_dir_all(&classes).unwrap();
        for (path, text) in files {
            let path = sources.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let mut paths: Vec<&String> = files.keys().collect();
        if is_reversed {
            paths.reverse();
        }
        let output = self
            .command("javac")
            .current_dir(&sources)
            .args([
                "-g:none",
                "-proc:none",
                "-nowarn",
                "-encoding",
                "UTF-8",
                "-d",
            ])
            .arg(&classes)
            .args(paths)
            .output()
            .unwrap();
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned());
        }
        let classes = read_folder(&classes);
        assert!(!classes.is_empty(), "no class file in {}", folder.display());
        Ok(classes)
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
                    && layout != formatted(files, version, &settings(&[option]))
                    && formatted(files, version, &settings(&without))
                        != formatted(files, version, &all)
            });
            assert!(is_changed, "{option} does not change {option}/{name}");
        }
    }
}

#[test]
#[ignore = "it needs JDKs, which `just compile-rewrites` finds"]
fn each_rewrite_gives_the_same_class_files() {
    let versions = env::var("FERROCUP_COMPARED_VERSIONS").unwrap();
    let jdks: Vec<Jdk> = versions.split_whitespace().map(Jdk::of).collect();
    assert!(!jdks.is_empty());
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("compile");
    let mut wrong = Vec::new();
    for (option, programs) in programs() {
        for (name, files) in programs {
            let name = format!("{option}/{name}");
            let mut compiled = Vec::new();
            for jdk in &jdks {
                let number = jdk.version.number();
                let folder = root.join(&name).join(number.to_string());
                // The layout alone, the one rewrite, and all of them.
                let kinds = [&[][..], &[option.as_str()], &BUILT];
                let results = kinds.map(|on| formatted(&files, jdk.version, &settings(on)));
                let [Some(layout), Some(rewritten), Some(all)] = results else {
                    // A program that only Ferrocup refuses would be passed over at this version.
                    if jdk.compile(&files, &folder.join("before"), false).is_ok() {
                        wrong.push(format!("{name}, Java {number}: only Ferrocup refuses it"));
                    }
                    continue;
                };
                // Two of them can be the same text, such as where a rewrite leaves the file alone.
                let kinds =
                    BTreeMap::from([(all, "all"), (rewritten, "rewrite"), (layout, "layout")]);
                for (order, is_reversed) in [("forward", false), ("reversed", true)] {
                    let folder = folder.join(order);
                    let compile = |files: &Files<String>, kind: &str| {
                        jdk.compile(files, &folder.join(kind), is_reversed)
                    };
                    let place = format!("{name}, Java {number}, {order}");
                    let before = match compile(&files, "before") {
                        Ok(classes) => classes,
                        Err(error) => {
                            wrong.push(format!("{place}, as written: {error}"));
                            continue;
                        }
                    };
                    for (after, kind) in &kinds {
                        match compile(after, kind) {
                            Ok(after) => {
                                let paths: BTreeSet<_> =
                                    before.keys().chain(after.keys()).collect();
                                wrong.extend(
                                    paths
                                        .into_iter()
                                        .filter(|path| before.get(*path) != after.get(*path))
                                        .map(|path| format!("{place}, {kind}: {path}")),
                                );
                            }
                            Err(error) => wrong.push(format!("{place}, {kind}: {error}")),
                        }
                    }
                }
                compiled.push(number.to_string());
            }
            if compiled.is_empty() {
                wrong.push(format!("{name} is valid at no compared version"));
            }
            println!("{name}: compiled at Java {}", compiled.join(", "));
        }
    }
    assert!(
        wrong.is_empty(),
        "the class files are not all the same, and are in {}:\n{}",
        root.display(),
        wrong.join("\n")
    );
}
