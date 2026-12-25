//! Settings written as the text of a `ferrocup.toml`, and read again.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a text that can't be read fails the test"
)]

use expect_test::expect;
use ferrocup_config::{Entry, FERROCUP_VERSION, Origin, PatternList, Settings, read, toml_string};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;
use proptest::prelude::*;
use proptest::test_runner::Config;
use toml::de::DeValue;

fn settings(text: &str) -> Settings {
    let source = SourceText::from_string(text.to_owned()).unwrap();
    let file = read(&source);
    file.settings()
        .unwrap_or_else(|| panic!("{text:?}: {:?}", file.problems()))
        .clone()
}

/// What `settings` hold, without where it was written.
fn values(settings: &Settings) -> (u8, Vec<&str>, Vec<&str>, &str) {
    fn texts(list: &PatternList) -> Vec<&str> {
        list.entries().iter().map(Entry::text).collect()
    }
    (
        settings.java_version().value().number(),
        texts(settings.include().value()),
        texts(settings.exclude().value()),
        settings.ferrocup_version().value(),
    )
}

/// The settings of `text`, written, with the running version hidden.
fn written(text: &str) -> String {
    let text = text.replace("VERSION", FERROCUP_VERSION);
    settings(&text)
        .to_toml()
        .replace(FERROCUP_VERSION, "VERSION")
}

#[test]
fn a_default_is_marked_and_a_value_that_is_set_is_not() {
    let text = "ferrocup-version = \"VERSION\"\njava-version = 0x11\n";
    expect![[r#"
        java-version = 17
        include = ["*.java"] # default
        exclude = [] # default
        ferrocup-version = "VERSION"
    "#]]
    .assert_eq(&written(text));
    // The same values are no defaults when the file sets them.
    let text = format!("{text}include = ['*.java']\nexclude = []\n[formatter]\n[linter]\n");
    expect![[r#"
        java-version = 17
        include = ["*.java"]
        exclude = []
        ferrocup-version = "VERSION"
    "#]]
    .assert_eq(&written(&text));
}

#[test]
fn the_order_is_fixed_and_a_string_is_on_one_line() {
    // A backslash, quotation marks, a character that shows nothing and a tab.
    let text = "exclude = ['a\\ \"b\"', \"é/🦀/\\uFEFF\", 'x[!\t]', '!b']
java-version = 8
ferrocup-version = \"VERSION\"
include = ['*.java', '*.jsh']
";
    expect![[r#"
        java-version = 8
        include = ["*.java", "*.jsh"]
        exclude = ["a\\ \"b\"", "é/🦀/\uFEFF", "x[!\u0009]", "!b"]
        ferrocup-version = "VERSION"
    "#]]
    .assert_eq(&written(text));
}

/// The value that the parser of TOML gives for a string.
fn read_string(written: &str) -> String {
    let value = DeValue::parse(written).unwrap();
    value.get_ref().as_str().unwrap().to_owned()
}

#[test]
fn every_character_is_the_same_when_its_string_is_read_again() {
    // The characters that the design document for diagnostics replaces, and those of TOML.
    let mut escaped = 0;
    for character in '\0'..=char::MAX {
        let text = character.to_string();
        let written = toml_string(&text);
        assert_eq!(read_string(&written), text, "{written}");
        if written == format!("\"{character}\"") {
            assert!(!character.is_control());
        } else {
            assert!(written.is_ascii());
            escaped += 1;
        }
    }
    // 65 control characters, the quotation mark, the backslash, 2 line separators, 12 characters
    // that change a direction, and 2 that show nothing.
    assert_eq!(escaped, 65 + 2 + 2 + 12 + 2);
}

/// Text in which most characters mean something in TOML or in a pattern, or are hard to show.
fn text() -> impl Strategy<Value = String> {
    let special: Vec<char> = "\"'\\#=[]{},\n\r\t\u{7f}\u{202e}\u{feff}uU0*?!/. aé🦀"
        .chars()
        .collect();
    let character = prop_oneof![4 => prop::sample::select(special), 1 => any::<char>()];
    prop::collection::vec(character, 0..12).prop_map(String::from_iter)
}

/// Text that most often is a pattern.
fn entry() -> impl Strategy<Value = String> {
    prop_oneof![3 => "[a-z*é\"]{1,4}(/[a-z*é ]{1,4}b)?/?", 1 => text()]
}

proptest! {
    #![proptest_config(Config { cases: 2_000, failure_persistence: None, ..Config::default() })]

    #[test]
    fn any_string_is_the_same_when_it_is_read_again(text in text()) {
        let written = toml_string(&text);
        prop_assert!(!written.chars().any(char::is_control));
        prop_assert_eq!(read_string(&written), text);
    }

    #[test]
    fn settings_are_the_same_when_they_are_read_again(
        java_version in JavaVersion::OLDEST.number()..=JavaVersion::NEWEST.number(),
        include in prop::option::of(prop::collection::vec(entry(), 0..3)),
        exclude in prop::option::of(prop::collection::vec(entry(), 0..3)),
    ) {
        use std::fmt::Write as _;
        let mut file = format!(
            "ferrocup-version = \"{FERROCUP_VERSION}\"\njava-version = {java_version}\n"
        );
        for (key, list) in [("include", include), ("exclude", exclude)] {
            if let Some(list) = list {
                let list: Vec<String> = list.iter().map(|text| toml_string(text)).collect();
                writeln!(file, "{key} = [{}]", list.join(", ")).unwrap();
            }
        }
        let source = SourceText::from_string(file).unwrap();
        // Some of the texts are no pattern.
        if let Some(before) = read(&source).settings() {
            let written = before.to_toml();
            let marked: Vec<bool> = written.lines().map(|line| line.ends_with(" # default")).collect();
            let is_default = |origin| origin == Origin::Default;
            prop_assert_eq!(marked, [
                false,
                is_default(before.include().origin()),
                is_default(before.exclude().origin()),
                false,
            ]);
            let after = settings(&written);
            prop_assert_eq!(values(&after), values(before));
            // Now every key is set, so nothing is marked.
            prop_assert_eq!(after.to_toml(), written.replace(" # default\n", "\n"));
        }
    }
}
