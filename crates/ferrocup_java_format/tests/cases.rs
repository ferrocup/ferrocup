//! Formats the input of every case in `cases/`, and compares the result with the file beside it that
//! says what is right.
//!
//! `docs/design/formatter.md` says what the files of a case are, under "Expected outputs are the
//! reference tool's output on Ferrocup's inputs".
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose files are in the repository"
)]
#![expect(
    clippy::disallowed_methods,
    reason = "a test may read the files of its own crate"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ferrocup_config::{FERROCUP_VERSION, FormatterSettings, LineEnding, read};
use ferrocup_java_format::{format, print_tree};
use ferrocup_java_format_check::kept;
use ferrocup_java_parser::parse;
use ferrocup_java_syntax::SyntaxTree;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, apply_edits};

/// One case. Its name in the list of them is `<folder>/<name>`.
#[derive(Debug)]
struct Case {
    input: String,
    reference: Option<String>,
    expected: Option<String>,
    version: JavaVersion,
    settings: FormatterSettings,
}

impl Case {
    /// The text that Ferrocup has to give.
    fn right(&self) -> Option<&str> {
        self.expected.as_deref().or(self.reference.as_deref())
    }
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// The options and the Java version of a folder of cases. The file names no version of Ferrocup,
/// which it would have to follow at each release.
fn options(folder: &Path) -> (JavaVersion, FormatterSettings) {
    let text = fs::read_to_string(folder.join("ferrocup.toml")).unwrap();
    let text = format!("ferrocup-version = \"{FERROCUP_VERSION}\"\n{text}");
    let file = read(&SourceText::from_string(text).unwrap());
    assert_eq!(file.problems(), [], "{}", folder.display());
    let settings = file.settings().unwrap();
    (
        *settings.java_version().value(),
        settings.formatter().clone(),
    )
}

/// The names in a folder, without the files that a system leaves there, which start with a dot.
fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.starts_with('.'))
        .collect()
}

/// Every case. A file that is no part of one is an error, so that none is passed over.
fn cases() -> BTreeMap<String, Case> {
    let mut cases = BTreeMap::new();
    let root = folder().join("cases");
    for folder in names(&root) {
        let path = root.join(&folder);
        let (version, settings) = options(&path);
        let mut files: BTreeMap<String, String> = names(&path)
            .into_iter()
            .filter(|file| file != "ferrocup.toml")
            .map(|file| {
                let text = fs::read_to_string(path.join(&file)).unwrap();
                (file, text)
            })
            .collect();
        let inputs: Vec<String> = files
            .keys()
            .filter_map(|file| file.strip_suffix(".java"))
            .filter(|name| !name.contains('.'))
            .map(str::to_owned)
            .collect();
        assert!(!inputs.is_empty(), "{folder} has no case");
        for name in inputs {
            let case = Case {
                input: files.remove(&format!("{name}.java")).unwrap(),
                reference: files.remove(&format!("{name}.reference.java")),
                expected: files.remove(&format!("{name}.expected.java")),
                version,
                settings: settings.clone(),
            };
            cases.insert(format!("{folder}/{name}"), case);
        }
        let rest: Vec<_> = files.into_keys().collect();
        assert!(rest.is_empty(), "{folder} has files of no case: {rest:?}");
    }
    assert!(!cases.is_empty());
    cases
}

/// The lines of a list beside `cases/`, without the comments.
fn list(file: &str) -> Vec<String> {
    let list = fs::read_to_string(folder().join(file)).unwrap();
    list.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// The cases whose right result Ferrocup does not give yet.
fn not_built() -> BTreeSet<String> {
    list("not-built.txt").into_iter().collect()
}

/// The names in the first column of the style's table of departures.
fn departures(style: &str) -> Vec<&str> {
    let (_, section) = style
        .split_once("\n### Departures from google-java-format\n")
        .unwrap();
    let rows = section
        .lines()
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'));
    // The first two are the heading and the line under it.
    rows.skip(2)
        .map(|row| row.split('|').nth(1).unwrap().trim().trim_matches('`'))
        .collect()
}

/// What is wrong with the list of departures: `entries` has the lines of it, `table` the names in
/// the style, and `cases` the name of each case and whether it has to be in the list.
fn faults(entries: &[String], table: &[&str], cases: &BTreeMap<&str, bool>) -> Vec<String> {
    let mut faults = Vec::new();
    let mut entered: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut listed = BTreeSet::new();
    for entry in entries {
        let words: Vec<&str> = entry.split_whitespace().collect();
        let &[departure, case] = words.as_slice() else {
            faults.push(format!("`{entry}` is not a departure and a case"));
            continue;
        };
        if !table.contains(&departure) {
            faults.push(format!("the style has no departure `{departure}`"));
        }
        entered.entry(departure).or_default().push(case);
        if case == NOT_BUILT {
            continue;
        }
        match cases.get(case) {
            None => faults.push(format!("{case} is no case")),
            Some(false) => faults.push(format!("{case} shows no departure")),
            Some(true) => {}
        }
        if !listed.insert(case) {
            faults.push(format!("{case} is listed twice"));
        }
    }
    for &departure in table {
        match entered.get(departure).map(Vec::as_slice) {
            None => faults.push(format!("`{departure}` has no case and no mark")),
            Some(cases) if cases.len() > 1 && cases.contains(&NOT_BUILT) => {
                faults.push(format!("`{departure}` has a mark beside another entry"));
            }
            Some(_) => {}
        }
    }
    for (case, _) in cases.iter().filter(|&(_, is_departure)| *is_departure) {
        if !listed.contains(case) {
            faults.push(format!("{case} shows a departure and is not listed"));
        }
    }
    faults
}

/// What stands for a case of a departure that is not built.
const NOT_BUILT: &str = "not-built";

fn tree(name: &str, text: &str, version: JavaVersion) -> SyntaxTree {
    let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
    let parsed = parse(&text, version).unwrap();
    assert_eq!(parsed.errors, [], "{name}");
    parsed.tree
}

/// The result for a text, once it is known to be the same program, to stay as it is, and to be what
/// the edits give.
fn formatted(name: &str, text: &str, version: JavaVersion, settings: &FormatterSettings) -> String {
    let before = tree(name, text, version);
    let result = apply_edits(text, &format(&before, settings).unwrap()).unwrap();
    let printed = print_tree(&before, settings).unwrap();
    assert_eq!(printed.text(), result, "{name}, {settings:?}");
    let after = tree(name, &result, version);
    assert_eq!(
        kept(&before, &after, settings),
        Ok(()),
        "{name}, {settings:?}"
    );
    assert_eq!(
        format(&after, settings),
        Ok(Vec::new()),
        "{name}, {settings:?}"
    );
    result
}

#[test]
fn each_case_has_its_right_result_unless_it_is_listed_as_not_built() {
    let (cases, not_built) = (cases(), not_built());
    let mut wrong = Vec::new();
    for (name, case) in &cases {
        let result = formatted(name, &case.input, case.version, &case.settings);
        let right = case.right();
        match (right == Some(result.as_str()), not_built.contains(name)) {
            (true, false) | (false, true) => {}
            (true, true) => wrong.push(format!(
                "{name} has its right result. Take it out of `tests/not-built.txt`."
            )),
            (false, false) => wrong.push(match right {
                Some(right) => format!("{name} has to be:\n{right}\nand is:\n{result}"),
                None => format!("{name} has no file that says what is right"),
            }),
        }
    }
    let gone = not_built.iter().filter(|&name| !cases.contains_key(name));
    wrong.extend(gone.map(|name| format!("{name}, in `tests/not-built.txt`, is no case")));
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// A right result has to be one that formatting can give: a file with no error, which is the program
/// of its input and stays as it is.
///
/// The last two are not known for a case that is not built. The check of property 5 has no allowance
/// for a rewrite before the rewrite is.
#[test]
fn each_right_result_is_the_program_of_its_input() {
    let not_built = not_built();
    for (name, case) in cases() {
        let right = case.right().unwrap_or_default();
        let [before, after] = [&case.input, right].map(|text| tree(&name, text, case.version));
        if not_built.contains(&name) {
            continue;
        }
        assert_eq!(kept(&before, &after, &case.settings), Ok(()), "{name}");
        let again = formatted(&name, right, case.version, &case.settings);
        assert_eq!(again, right, "{name}");
    }
}

/// An expected file is written by hand, and only where the reference file is not what Ferrocup gives.
#[test]
fn an_expected_file_is_there_where_the_reference_file_is_not_right() {
    for (name, case) in cases() {
        assert!(
            case.right().is_some(),
            "{name} has no file that says what is right"
        );
        assert_ne!(case.reference, case.expected, "{name}");
        // The reference formatter makes none of these rewrites.
        let settings = &case.settings;
        let is_off = !settings.sort_module_directives
            && !settings.add_braces
            && !settings.uppercase_long_suffix
            && !settings.sort_doc_tags;
        assert!(is_off || case.expected.is_some(), "{name}");
    }
}

/// A case shows a departure when it has an expected file, in a folder that has reference files. A
/// folder with none has options that the reference formatter does not have.
#[test]
fn each_departure_of_the_style_has_a_case_or_is_marked_as_not_built() {
    let style = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/format-style.md");
    let style = fs::read_to_string(style).unwrap();
    let all = cases();
    let folder = |name: &str| name.split('/').next().unwrap().to_owned();
    let with_reference: BTreeSet<String> = all
        .iter()
        .filter(|(_, case)| case.reference.is_some())
        .map(|(name, _)| folder(name))
        .collect();
    let cases = all.iter().map(|(name, case)| {
        let is_departure = case.expected.is_some() && with_reference.contains(&folder(name));
        (name.as_str(), is_departure)
    });
    let faults = faults(
        &list("departures.txt"),
        &departures(&style),
        &cases.collect(),
    );
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_list_of_departures_that_does_not_fit_the_table_and_the_cases_is_wrong() {
    let style = "a\n### Departures from google-java-format\n\nb\n\n| Name | Input |\n| --- | --- |\n\
                 | `one` | c |\n| `two`   | d |\n\ne\n\n| `three` | f |\n";
    let table = departures(style);
    assert_eq!(table, ["one", "two"]);
    let cases = BTreeMap::from([("a/shown", true), ("a/plain", false)]);
    for (entries, wrong) in [
        (&["one a/shown", "two not-built"][..], &[][..]),
        (
            &["one a/shown", "two"],
            &[
                "`two` is not a departure and a case",
                "`two` has no case and no mark",
            ],
        ),
        (
            &["one a/shown", "two not-built", "three not-built"],
            &["the style has no departure `three`"],
        ),
        (&["one a/shown", "two a/gone"], &["a/gone is no case"]),
        (
            &["one a/shown", "two a/plain"],
            &["a/plain shows no departure"],
        ),
        (
            &["one a/shown", "two a/shown"],
            &["a/shown is listed twice"],
        ),
        (
            &["one a/shown", "one not-built", "two not-built"],
            &["`one` has a mark beside another entry"],
        ),
        (
            &["one not-built", "two not-built"],
            &["a/shown shows a departure and is not listed"],
        ),
    ] {
        let entries: Vec<String> = entries.iter().map(|&entry| entry.to_owned()).collect();
        assert_eq!(faults(&entries, &table, &cases), wrong, "{entries:?}");
    }
}

/// An editor or Git could change the line endings of these files, and the other tests would pass.
#[test]
fn a_case_that_shows_a_line_ending_has_it() {
    let cases = cases();
    for (name, endings) in [
        ("file/crlf", [true, false, false]),
        ("file/carriage-returns", [false, false, true]),
        ("file/mixed-line-endings", [true, true, true]),
        ("line-ending-cr/line-feeds", [false, true, false]),
        ("line-ending-crlf/line-feeds", [false, true, false]),
    ] {
        let input = &cases[name].input;
        let rest = input.replace("\r\n", "");
        let found = [
            input.contains("\r\n"),
            rest.contains('\n'),
            rest.contains('\r'),
        ];
        assert_eq!(found, endings, "{name}");
    }
}

/// The options of the other cases, narrow widths above all, are options for each input too.
#[test]
fn each_input_is_kept_and_stable_with_other_options() {
    let default = FormatterSettings::default;
    let off = FormatterSettings {
        sort_imports: false,
        remove_unused_imports: false,
        reorder_modifiers: false,
        reflow_strings: false,
        format_doc_comments: false,
        remove_redundant_semicolons: false,
        remove_empty_annotation_parentheses: false,
        remove_lambda_parameter_parentheses: false,
        sort_module_directives: false,
        add_braces: false,
        uppercase_long_suffix: false,
        sort_doc_tags: false,
        ..default()
    };
    let all = [
        default(),
        off,
        FormatterSettings {
            line_width: 1,
            ..default()
        },
        FormatterSettings {
            line_width: 40,
            line_ending: LineEnding::CrLf,
            ..default()
        },
        FormatterSettings {
            indent_width: 4,
            line_ending: LineEnding::Cr,
            ..default()
        },
    ];
    for (name, case) in cases() {
        for settings in &all {
            formatted(&name, &case.input, case.version, settings);
        }
    }
}
