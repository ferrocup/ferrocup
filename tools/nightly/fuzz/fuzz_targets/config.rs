//! Fuzzes the reading of a `ferrocup.toml`. No text may make it panic or hang, and for every text:
//!
//! - each place in the settings is in the text and on the boundaries of characters;
//! - there are settings, or problems, and never both;
//! - the problems are in order, and each can be shown at its place;
//! - the expression that other readers use finds the version in a file that is accepted;
//! - each option of the formatter has a value that its key takes, and the two markers differ;
//! - settings that are written as a file and read again have the same values.
//!
//! The first byte of an input says how the rest is read. An odd one makes it the text itself. An
//! even one makes each byte of the rest pick a line from a list, because a change to a byte of a
//! text nearly always breaks its TOML, and few inputs would get past the parser. The next bit puts
//! a line with the running version, which no file is accepted without, at the start.
#![no_main]
#![expect(
    clippy::disallowed_types,
    reason = "`fuzz_target!` expands to code that opens a file"
)]

use ferrocup_config::{
    ConfigFile, Entry, FERROCUP_VERSION, FERROCUP_VERSION_EXPRESSION, FormatterSettings, Origin,
    PatternList, Problem, Setting, Settings, read,
};
use ferrocup_diagnostics::{Diagnostic, Severity, Subject, to_text};
use ferrocup_text::{SourceText, TextRange};
use libfuzzer_sys::fuzz_target;

/// The lines that a byte picks from. `VERSION` stands for the running version.
const LINES: &[&str] = &[
    "ferrocup-version = \"VERSION\"",
    " ferrocup-version\t=\"VERSION\"# x",
    "ferrocup-version = 'VERSION'",
    "\"ferrocup-version\" = \"VERSION\"",
    "ferrocup-version = \"9.9.9\"",
    "ferrocup-version = \"1.x\"",
    "ferrocup-version = 1",
    "java-version = 17",
    "java-version = 0x1_1",
    "java-version = 7",
    "java-version = 99999999999999999999999999999999999999999999",
    "java-version = \"17\"",
    "java-version.a = 17",
    "include = [\"*.java\", '*.jav']",
    "include = []",
    "exclude = [\"gen/\", \"!gen/keep/\", \"/é\"]",
    "exclude = [1, \"\", \"#\", \"[\", \"\\\\\", \"a\\nb\"]",
    "exclude = \"gen/\"",
    "exclude = [\"\"\"",
    "exclude = [\"\"\"\\",
    "ferrocup-version = \"9.9.9\" # \\",
    "\"\"\"]",
    "include = ['''",
    "''']",
    "[formatter]",
    "[[formatter]]",
    "[linter]",
    "[linter.rules]",
    "[jav-version]",
    "formatter = { java-version = 17, x = 1 }",
    "includ = 1",
    "indent-width = 4",
    "indent-width = 0x11",
    "line-width = 1_000",
    "line-width = 1001",
    "line-width = -99999999999999999999999999999999999999999999",
    "line-width = \"100\"",
    "line-ending = \"crlf\"",
    "line-ending = 'LF'",
    "sort-imports = false",
    "remove-unused-imports = true",
    "reorder-modifiers = false",
    "reflow-long-strings = false",
    "format-doc-comments = false",
    "remove-redundant-semicolons = false",
    "remove-empty-annotation-parentheses = false",
    "remove-lambda-parameter-parentheses = false",
    "sort-module-directives = false",
    "add-braces = false",
    "add-braces = 0",
    "uppercase-long-suffix = false",
    "sort-doc-tags = false",
    "off-marker = \"@formatter:on\"",
    "off-marker = \"é \\\" \\u202E\"",
    "off-marker = \"\"",
    "on-marker = \"@formatter:off\"",
    "on-marker = \"@formatter:on\"",
    "on-marker = \" */\\n\"",
    "line-length = 100",
    "# a comment",
    "",
    "=",
];

/// The text that an input describes.
fn text(data: &[u8]) -> Option<SourceText> {
    let (&mode, rest) = data.split_first()?;
    let mut text = Vec::new();
    if mode & 2 != 0 {
        text.extend_from_slice(format!("ferrocup-version = \"{FERROCUP_VERSION}\"\n").as_bytes());
    }
    if mode & 1 != 0 {
        text.extend_from_slice(rest);
    } else {
        for &byte in rest {
            let line = LINES
                .get(usize::from(byte >> 1) % LINES.len())
                .copied()
                .unwrap_or_default();
            text.extend_from_slice(line.replace("VERSION", FERROCUP_VERSION).as_bytes());
            let ending: &[u8] = if byte & 1 == 0 { b"\n" } else { b"\r\n" };
            text.extend_from_slice(ending);
        }
    }
    SourceText::from_bytes(text).ok()
}

fn check_range(range: TextRange, text: &str) {
    assert!(text.get(range.to_usize()).is_some(), "{range} is no place");
}

fn check_origin(origin: Origin, text: &str) {
    if let Origin::File { key, value } = origin {
        check_range(key, text);
        check_range(value, text);
    }
}

fn check_list(list: &Setting<PatternList>, text: &str) {
    check_origin(list.origin(), text);
    for entry in list.value().entries() {
        assert_eq!(entry.range().is_none(), list.origin() == Origin::Default);
        if let Some(range) = entry.range() {
            check_range(range, text);
        }
    }
}

fn check_formatter(settings: &Settings, text: &str) {
    for (_, origin) in settings.formatter_origins() {
        check_origin(origin, text);
    }
    let formatter = settings.formatter();
    assert!((1..=16).contains(&formatter.indent_width));
    assert!((1..=1000).contains(&formatter.line_width));
    for marker in [&formatter.off_marker, &formatter.on_marker] {
        assert!(!marker.is_empty() && marker.trim() == marker);
        assert!(!marker.contains(['\n', '\r']) && !marker.contains("*/"));
    }
    assert_ne!(formatter.off_marker, formatter.on_marker);
}

fn check_settings(settings: &Settings, text: &str) {
    check_origin(settings.java_version().origin(), text);
    check_origin(settings.ferrocup_version().origin(), text);
    check_list(settings.include(), text);
    check_list(settings.exclude(), text);
    check_formatter(settings, text);

    let found = regex::Regex::new(FERROCUP_VERSION_EXPRESSION)
        .ok()
        .and_then(|expression| Some(expression.captures(text)?.get(1)?.as_str().to_owned()));
    assert_eq!(found.as_ref(), Some(settings.ferrocup_version().value()));
}

/// What `settings` hold, without where it was written.
fn values(settings: &Settings) -> (u8, Vec<&str>, Vec<&str>, &str, &FormatterSettings) {
    let texts =
        |list| -> Vec<&str> { PatternList::entries(list).iter().map(Entry::text).collect() };
    (
        settings.java_version().value().number(),
        texts(settings.include().value()),
        texts(settings.exclude().value()),
        settings.ferrocup_version().value(),
        settings.formatter(),
    )
}

fn check_written(settings: &Settings) {
    let written = settings.to_toml();
    assert!(!written.lines().any(|line| line.contains(char::is_control)));
    let is_default = |origin| origin == Origin::Default;
    let marked: Vec<bool> = written
        .lines()
        .map(|line| line.ends_with(" # default"))
        .collect();
    let include = is_default(settings.include().origin());
    let exclude = is_default(settings.exclude().origin());
    // The last two are the empty line and the header of the table.
    let mut expected = vec![false, include, exclude, false, false, false];
    expected.extend(
        settings
            .formatter_origins()
            .map(|(_, origin)| is_default(origin)),
    );
    assert_eq!(marked, expected);
    let file = SourceText::from_string(written).map(|text| read(&text));
    let again = file.as_ref().ok().and_then(ConfigFile::settings);
    assert_eq!(again.map(values), Some(values(settings)));
}

fn check_problems(file: &ConfigFile, text: &SourceText) {
    let problems = file.problems();
    let has_error = problems
        .iter()
        .any(|problem| problem.severity() == Severity::Error);
    assert_eq!(file.settings().is_none(), has_error);
    assert!(problems.is_sorted_by_key(Problem::range));
    assert!(problems.iter().is_sorted_by(|one, next| one != next));
    for problem in problems {
        if let Some(range) = problem.range() {
            check_range(range, text.as_str());
        }
    }
    let diagnostics: Vec<Diagnostic> = problems.iter().map(Problem::to_diagnostic).collect();
    let subject = Subject::Text {
        path: "ferrocup.toml",
        text,
    };
    assert!(to_text(subject, &diagnostics, 0).is_ok());
}

fuzz_target!(|data: &[u8]| {
    if let Some(text) = text(data) {
        let file = read(&text);
        check_problems(&file, &text);
        if let Some(settings) = file.settings() {
            check_settings(settings, text.as_str());
            check_written(settings);
        }
    }
});
