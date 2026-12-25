//! The `formatter` table of a `ferrocup.toml`: its keys, the values each takes, and its defaults.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a text that can't be read fails the test"
)]

use ferrocup_config::{
    FERROCUP_VERSION, FormatterSettings, LineEnding, Origin, Problem, Settings, read, toml_string,
};
use ferrocup_text::{SourceText, TextRange};

/// A file with these lines in its `formatter` table.
fn file(lines: &str) -> String {
    format!("ferrocup-version = \"{FERROCUP_VERSION}\"\njava-version = 17\n[formatter]\n{lines}\n")
}

fn try_settings(lines: &str) -> Result<Settings, Vec<&'static str>> {
    let source = SourceText::from_string(file(lines)).unwrap();
    let file = read(&source);
    file.settings()
        .cloned()
        .ok_or_else(|| file.problems().iter().map(Problem::code).collect())
}

/// What the `formatter` table with these lines sets.
fn formatter(lines: &str) -> FormatterSettings {
    let settings = try_settings(lines);
    let settings = settings.unwrap_or_else(|codes| panic!("{lines:?}: {codes:?}"));
    settings.formatter().clone()
}

/// The lines of the `formatter` table that the settings are written as, without their marks.
fn written(settings: &Settings) -> Vec<String> {
    let text = settings.to_toml();
    let (_, table) = text.split_once("\n\n[formatter]\n").unwrap();
    table
        .lines()
        .map(|line| line.trim_end_matches(" # default").to_owned())
        .collect()
}

/// The key and the default in each row of the table of options of a document.
fn documented(document: &str) -> Vec<String> {
    let rows = document
        .lines()
        .map(str::trim)
        .skip_while(|line| !line.starts_with("| `indent-width`"));
    rows.take_while(|line| line.starts_with('|'))
        .map(|row| {
            let cells: Vec<&str> = row
                .split('|')
                .map(|cell| cell.trim().trim_matches('`'))
                .collect();
            let [_, key, _, default, ..] = cells.as_slice() else {
                panic!("{row}");
            };
            format!("{key} = {default}")
        })
        .collect()
}

#[test]
fn the_keys_their_order_and_their_defaults_are_the_documented_ones() {
    let written = written(&try_settings("").unwrap());
    assert_eq!(written.len(), 17);
    for document in [
        include_str!("../../../docs/product.md"),
        include_str!("../../../docs/design/format-style.md"),
    ] {
        assert_eq!(written, documented(document));
    }
}

#[test]
fn a_table_that_sets_nothing_gives_the_defaults() {
    assert_eq!(formatter(""), FormatterSettings::default());
    let settings = try_settings("").unwrap();
    assert!(
        settings
            .formatter_origins()
            .all(|(_, origin)| origin == Origin::Default)
    );
}

/// A key, a value for it, and what the value changes in the defaults.
type Case = (&'static str, &'static str, fn(&mut FormatterSettings));

#[test]
fn each_key_sets_its_own_field_and_keeps_its_place() {
    let cases: [Case; 17] = [
        ("indent-width", "16", |set| {
            set.indent_width = 16;
        }),
        ("line-width", "0x78", |set| {
            set.line_width = 120;
        }),
        ("line-ending", "'cr'", |set| {
            set.line_ending = LineEnding::Cr;
        }),
        ("sort-imports", "false", |set| {
            set.sort_imports = false;
        }),
        ("remove-unused-imports", "false", |set| {
            set.remove_unused_imports = false;
        }),
        ("reorder-modifiers", "false", |set| {
            set.reorder_modifiers = false;
        }),
        ("reflow-long-strings", "false", |set| {
            set.reflow_strings = false;
        }),
        ("format-doc-comments", "false", |set| {
            set.format_doc_comments = false;
        }),
        ("remove-redundant-semicolons", "false", |set| {
            set.remove_redundant_semicolons = false;
        }),
        ("remove-empty-annotation-parentheses", "false", |set| {
            set.remove_empty_annotation_parentheses = false;
        }),
        ("remove-lambda-parameter-parentheses", "false", |set| {
            set.remove_lambda_parameter_parentheses = false;
        }),
        ("sort-module-directives", "false", |set| {
            set.sort_module_directives = false;
        }),
        ("add-braces", "false", |set| {
            set.add_braces = false;
        }),
        ("uppercase-long-suffix", "false", |set| {
            set.uppercase_long_suffix = false;
        }),
        ("sort-doc-tags", "false", |set| {
            set.sort_doc_tags = false;
        }),
        ("off-marker", "\"é \\\" off\"", |set| {
            set.off_marker = "é \" off".to_owned();
        }),
        ("on-marker", "'format on'", |set| {
            set.on_marker = "format on".to_owned();
        }),
    ];
    for (name, value, change) in cases {
        let line = format!("{name} = {value}");
        let settings = try_settings(&line).unwrap();
        let mut expected = FormatterSettings::default();
        change(&mut expected);
        assert_ne!(expected, FormatterSettings::default());
        assert_eq!(*settings.formatter(), expected, "{line}");
        let text = file(&line);
        let at = |range: TextRange| text.get(range.to_usize()).unwrap();
        let set: Vec<_> = settings
            .formatter_origins()
            .filter_map(|(name, origin)| match origin {
                Origin::File { key, value } => Some((name, at(key), at(value))),
                Origin::Default => None,
            })
            .collect();
        assert_eq!(set, [(name, name, value)]);
    }
}

#[test]
fn a_default_that_the_file_sets_is_not_marked() {
    let settings = try_settings("line-width = 100").unwrap();
    assert_eq!(*settings.formatter(), FormatterSettings::default());
    let written = settings.to_toml();
    assert!(written.contains("\nline-width = 100\n"));
    assert!(written.contains("\nindent-width = 2 # default\n"));
}

#[test]
fn a_width_is_read_within_its_bounds_alone() {
    let refused = || vec!["invalid-value"];
    for number in -2..=70_000_i64 {
        let within = |most| {
            if (1..=most).contains(&number) {
                Ok(number)
            } else {
                Err(refused())
            }
        };
        let indent = try_settings(&format!("indent-width = {number}"));
        let indent = indent.map(|set| i64::from(set.formatter().indent_width));
        assert_eq!(indent, within(16));
        let line = try_settings(&format!("line-width = {number}"));
        let line = line.map(|set| i64::from(set.formatter().line_width));
        assert_eq!(line, within(1000));
    }
    let huge = "indent-width = 99999999999999999999999999";
    assert_eq!(try_settings(huge), Err(refused()));
}

#[test]
fn a_line_ending_is_one_of_three_names() {
    for (name, text) in [("lf", "\n"), ("crlf", "\r\n"), ("cr", "\r")] {
        let settings = formatter(&format!("line-ending = \"{name}\""));
        assert_eq!(settings.line_ending.as_str(), text);
    }
    for name in ["", "LF", "CRLF", " lf", "\\n", "auto", "native"] {
        let settings = try_settings(&format!("line-ending = '{name}'"));
        assert_eq!(settings, Err(vec!["invalid-value"]), "{name:?}");
    }
}

#[test]
fn a_marker_is_any_text_that_a_comment_on_one_line_can_hold() {
    for text in [
        "x",
        "a  b",
        "// off",
        "/* off",
        "* /",
        "é🦀",
        "\"\\",
        "a\tb",
        // Escapes of other characters, and an escape that a backslash turns off (JLS 3.3).
        "\\u0041",
        "\\\\u000a",
        "\\ud83d",
        "*\\u0041/",
        "*\\ud83d/",
    ] {
        let settings = formatter(&format!("off-marker = {}", toml_string(text)));
        assert_eq!(settings.off_marker, text);
    }
    for (text, mistakes) in [
        ("", 1),
        (" ", 1),
        ("a ", 1),
        ("\ta", 1),
        ("\u{3000}a", 1),
        ("a\u{a0}", 1),
        ("\u{b}", 1),
        ("a\nb", 1),
        ("a\rb", 1),
        ("a*/b", 1),
        ("a\n", 2),
        (" a\nb*/", 3),
        // The same, with Unicode escapes.
        ("a\\u000ab", 1),
        ("a\\uuu000D", 1),
        ("a\\u002a/b", 1),
        ("*\\u002F", 1),
        ("\u{feff}a\\u000a", 1),
        ("\\u002a\\u002f\\u000d", 2),
    ] {
        for key in ["off-marker", "on-marker"] {
            let settings = try_settings(&format!("{key} = {}", toml_string(text)));
            assert_eq!(settings, Err(vec!["invalid-value"; mistakes]), "{text:?}");
        }
    }
}

#[test]
fn the_two_markers_differ() {
    let same = Err(vec!["invalid-value"]);
    for lines in [
        "off-marker = 'x'\non-marker = 'x'",
        "on-marker = 'x'\noff-marker = \"\\u0078\"",
        "off-marker = '@formatter:on'",
        "on-marker = '@formatter:off'",
    ] {
        assert_eq!(try_settings(lines), same, "{lines}");
    }
    // The two may change places, and case counts.
    let swapped = formatter("off-marker = '@formatter:on'\non-marker = '@formatter:off'");
    assert_eq!(swapped.off_marker, "@formatter:on");
    assert_eq!(swapped.on_marker, "@formatter:off");
    assert_eq!(
        formatter("off-marker = 'x'\non-marker = 'X'").on_marker,
        "X"
    );
}

#[test]
fn the_table_can_be_written_in_line() {
    let text = format!(
        "ferrocup-version = \"{FERROCUP_VERSION}\"\njava-version = 17\n\
         formatter = {{ indent-width = 4, add-braces = false }}\n"
    );
    let source = SourceText::from_string(text).unwrap();
    let file = read(&source);
    let settings = file.settings().unwrap().formatter();
    assert_eq!((settings.indent_width, settings.add_braces), (4, false));
}
