//! What a `ferrocup.toml` sets, and which ones set nothing.

use ferrocup_config::{FERROCUP_VERSION, Origin, Problem, Settings, read};
use ferrocup_diagnostics::{Severity, Subject, to_text};
use ferrocup_text::{SourceText, TextRange};
use proptest::prelude::*;
use proptest::test_runner::Config;

/// The settings of a text in which `VERSION` stands for the running version.
fn settings(text: &str) -> Option<Settings> {
    let text = text.replace("VERSION", FERROCUP_VERSION);
    let source = SourceText::from_string(text).ok()?;
    read(&source).settings().cloned()
}

/// The settings of a file whose other keys are right.
fn with_required(text: &str) -> Option<Settings> {
    settings(&format!(
        "ferrocup-version = \"VERSION\"\njava-version = 17\n{text}"
    ))
}

fn texts(list: &ferrocup_config::PatternList) -> Vec<&str> {
    list.entries()
        .iter()
        .map(ferrocup_config::Entry::text)
        .collect()
}

#[test]
fn every_key_is_read_with_its_place() {
    let text = "\
java-version = 0x11
include = [\"*.java\", '*.jav']
exclude = [\"gen/\"]
ferrocup-version = \"VERSION\" # the one we use

[formatter]
[linter]
"
    .replace("VERSION", FERROCUP_VERSION);
    let settings = settings(&text).unwrap();
    let at = |range: TextRange| text.get(range.to_usize()).unwrap();
    let places = |origin: Origin| match origin {
        Origin::File { key, value } => (at(key), at(value)),
        Origin::Default => ("", ""),
    };

    assert_eq!(settings.java_version().value().number(), 17);
    let java_version = settings.java_version().origin();
    assert_eq!(places(java_version), ("java-version", "0x11"));

    let include = settings.include();
    assert_eq!(texts(include.value()), ["*.java", "*.jav"]);
    let whole = "[\"*.java\", '*.jav']";
    assert_eq!(places(include.origin()), ("include", whole));
    let entries: Vec<_> = include
        .value()
        .entries()
        .iter()
        .map(|entry| at(entry.range().unwrap()))
        .collect();
    assert_eq!(entries, ["\"*.java\"", "'*.jav'"]);

    let exclude = settings.exclude();
    assert_eq!(texts(exclude.value()), ["gen/"]);
    assert_eq!(places(exclude.origin()), ("exclude", "[\"gen/\"]"));

    let version = settings.ferrocup_version();
    assert_eq!(version.value(), FERROCUP_VERSION);
    let written = format!("\"{FERROCUP_VERSION}\"");
    assert_eq!(
        places(version.origin()),
        ("ferrocup-version", written.as_str())
    );
}

#[test]
fn a_key_that_is_not_set_has_its_default() {
    let settings = with_required("").unwrap();
    assert_eq!(texts(settings.include().value()), ["*.java"]);
    assert_eq!(settings.include().value().entries()[0].range(), None);
    assert_eq!(settings.include().origin(), Origin::Default);
    assert_eq!(settings.exclude().value().entries(), []);
    assert_eq!(settings.exclude().origin(), Origin::Default);
}

#[test]
fn an_empty_list_is_not_the_default() {
    let settings = with_required("include = []\n").unwrap();
    assert_eq!(settings.include().value().entries(), []);
    assert_ne!(settings.include().origin(), Origin::Default);
}

#[test]
fn every_known_java_version_is_read() {
    for number in 0..=300 {
        let settings = settings(&format!(
            "ferrocup-version = \"VERSION\"\njava-version = {number}\n"
        ));
        let read = settings.map(|settings| settings.java_version().value().number());
        assert_eq!(
            read,
            u8::try_from(number).ok().filter(|n| (8..=27).contains(n))
        );
    }
}

#[test]
fn a_whole_number_is_read_in_every_form_that_toml_has() {
    for number in [
        "17", "+17", "1_7", "0x11", "0x1_1", "0x1B", "0x1b", "0o21", "0b1_0001",
    ] {
        let read = settings(&format!(
            "ferrocup-version = \"VERSION\"\njava-version = {number}\n"
        ));
        assert!(read.is_some(), "{number}");
    }
}

#[test]
fn a_file_with_a_mistake_sets_nothing() {
    for text in [
        "",
        "java-version = 17\n",
        "ferrocup-version = \"VERSION\"\n",
        "ferrocup-version = \"VERSION\"\njava-version = \"17\"\n",
        "ferrocup-version = \"VERSION\"\njava-version = 1.8\n",
        "ferrocup-version = \"VERSION\"\njava-version = -17\n",
        "ferrocup-version = \"VERSION\"\njava-version = 99999999999999999999999999\n",
        "ferrocup-version = \"99999.0.0\"\njava-version = 17\n",
        "ferrocup-version = \"0.3\"\njava-version = 17\n",
        "ferrocup-version = 1\njava-version = 17\n",
        "[formatter]\nferrocup-version = \"VERSION\"\njava-version = 17\n",
    ] {
        assert_eq!(settings(text), None, "{text:?}");
    }
    for text in [
        "jav-version = 17\n",
        "java-version = 17\n",
        "include = \"*.java\"\n",
        "include = [1]\n",
        "exclude = [\"a\", [\"b\"]]\n",
        "formatter = 1\n",
        "[[linter]]\n",
        "[formatter]\nline-length = 100\n",
        "[linter]\njava-version = 17\n",
        "[other]\n",
        "=\n",
    ] {
        assert_eq!(with_required(text), None, "{text:?}");
    }
}

/// The parser limits how deep values are inside each other and how many parts one key has, and not
/// the two together. The first file has 6,480 tables inside each other. The others set a key twice,
/// so the parser itself lets go of as many.
#[test]
fn tables_inside_each_other_by_the_thousand_are_read_on_a_small_stack() {
    let key = ["a"; 80].join(".");
    let open = format!("{key}={{").repeat(79);
    let deep = format!("{open}{key}=1{}\n", "}".repeat(79));
    let missing_and_unknown = vec!["missing-key", "missing-key", "unknown-key"];
    for (text, expected) in [
        (format!("[{key}]\n{deep}"), missing_and_unknown),
        (format!("[{key}]\n{deep}{deep}"), vec!["invalid-toml"]),
        (
            format!("a = {{ {deep} }}\na = {{ {deep} }}"),
            vec!["invalid-toml"],
        ),
    ] {
        // The first thread of a program on Windows has a megabyte. An optimized parser overflows less
        // than that, so the stack here is smaller.
        let reading = std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || {
                let source = SourceText::from_string(text).unwrap();
                let file = read(&source);
                let codes: Vec<_> = file.problems().iter().map(Problem::code).collect();
                (file.settings().is_some(), codes)
            });
        assert_eq!(reading.unwrap().join().unwrap(), (false, expected));
    }
}

/// Files where a reader with the expression alone would find another version, or none.
#[test]
fn the_key_is_refused_where_the_expression_does_not_find_it() {
    let line = "ferrocup-version = \"VERSION\"\n";
    for text in [
        "java-version = 17\n\"ferrocup-version\" = \"VERSION\"\n".to_owned(),
        "java-version = 17\nferrocup-version = 'VERSION'\n".to_owned(),
        "java-version = 17\nferrocup-version = \"\"\"VERSION\"\"\"\n".to_owned(),
        "java-version = 17\nferrocup-version = \"\"\"\nVERSION\"\"\"\n".to_owned(),
        format!("java-version = 17\nexclude = [\"\"\"\n{line}\"\"\"]\n{line}"),
        format!("java-version = 17\nexclude = ['''\n{line}''']\n{line}"),
        "java-version = 17\nexclude = [\"\"\"\nferrocup-version = \"9.9.9\"\n\"\"\"]\nferrocup-version = \"VERSION\"\n".to_owned(),
        "java-version = 17\nexclude = [\"\"\"\nferrocup-version = \"VERSION\" #\"\"\"]\nferrocup-version = \"VERSION\"\n".to_owned(),
    ] {
        assert_eq!(settings(&text), None, "{text:?}");
    }
    // A line of the form after the key does no harm. A backslash at the end of a line takes the line
    // break out of the string, which would be a mistake.
    let after = with_required("exclude = [\"\"\"\\\nferrocup-version = \"9.9.9\" # \\\n\"\"\"]\n");
    assert_eq!(after.unwrap().ferrocup_version().value(), FERROCUP_VERSION);
}

/// A line that some reader could take for the key's, or that changes what the lines after it mean.
fn line() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "ferrocup-version = \"VERSION\"",
        "\tferrocup-version=\"VERSION\" # x",
        "ferrocup-version = \"9.9.9\"",
        "ferrocup-version = 'VERSION'",
        "\"ferrocup-version\" = \"VERSION\"",
        "java-version = 17",
        "include = [\"*.java\"]",
        "exclude = [\"\"\"",
        "exclude = [\"\"\"\\",
        "ferrocup-version = \"9.9.9\" # \\",
        "\"\"\"]",
        "include = ['''",
        "''']",
        "# ferrocup-version = \"9.9.9\"",
        "[formatter]",
        "line-width = 80",
        "off-marker = \"@formatter:on\"",
        "on-marker = \"@formatter:on\"",
        "[linter]",
        "",
    ])
}

/// Lines, each with a line ending.
fn text() -> impl Strategy<Value = String> {
    let ending = prop::sample::select(vec!["\n", "\r\n"]);
    prop::collection::vec((line(), ending), 0..=9).prop_map(|lines| {
        let text: String = lines
            .into_iter()
            .flat_map(|(line, ending)| [line, ending])
            .collect();
        text.replace("VERSION", FERROCUP_VERSION)
    })
}

/// A character that means something in TOML, or that is hard to place.
fn character() -> impl Strategy<Value = char> {
    prop::sample::select(
        "a1é😀 \t\r\n\"'=.,#\\-_[]{}\u{2028}\u{7}"
            .chars()
            .collect::<Vec<_>>(),
    )
}

proptest! {
    #![proptest_config(Config { cases: 4_000, failure_persistence: None, ..Config::default() })]

    #[test]
    fn the_expression_gives_the_version_of_every_file_that_is_accepted(
        text in text(),
    ) {
        if let Some(settings) = settings(&text) {
            let expression = regex::Regex::new(ferrocup_config::FERROCUP_VERSION_EXPRESSION).unwrap();
            let found = expression.captures(&text).map(|captures| captures[1].to_owned());
            prop_assert_eq!(found.as_ref(), Some(settings.ferrocup_version().value()));
        }
    }

    #[test]
    fn a_file_has_settings_or_problems_and_each_problem_has_a_place(
        start in text(),
        end in prop::collection::vec(character(), 0..=12),
    ) {
        let text = start + &end.into_iter().collect::<String>();
        let source = SourceText::from_string(text).unwrap();
        let file = read(&source);
        let has_error = file.problems().iter().any(|problem| problem.severity() == Severity::Error);
        prop_assert_eq!(file.settings().is_none(), has_error);
        prop_assert!(file.problems().is_sorted_by_key(Problem::range));
        prop_assert!(file.problems().windows(2).all(|pair| pair[0] != pair[1]));
        let diagnostics: Vec<_> = file.problems().iter().map(Problem::to_diagnostic).collect();
        let subject = Subject::Text { path: "ferrocup.toml", text: &source };
        prop_assert!(to_text(subject, &diagnostics, 0).is_ok());
        for problem in file.problems() {
            if let Some(range) = problem.range() {
                prop_assert!(source.as_str().get(range.to_usize()).is_some());
            }
        }
    }
}
