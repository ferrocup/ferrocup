//! The text form, held in snapshots. They are the same on every platform.
#![expect(
    clippy::unwrap_used,
    clippy::needless_raw_string_hashes,
    reason = "a helper that can't build its input fails the test, and expect-test writes every snapshot with hashes"
)]

use expect_test::{Expect, expect};
use ferrocup_diagnostics::{Diagnostic, Part, Severity, ShowError, Subject, to_text};
use ferrocup_text::{Offset, PositionError, SourceText, TextRange};

fn range(start: usize, end: usize) -> TextRange {
    let offset = |at| Offset::from_usize(at).unwrap();
    TextRange::new(offset(start), offset(end)).unwrap()
}

/// The text that `marked` describes, and the range between its `«` and its `»`.
fn source(marked: &str) -> (SourceText, TextRange) {
    let start = marked.find('«').unwrap();
    let end = marked.find('»').unwrap() - '«'.len_utf8();
    let text = SourceText::from_string(marked.replace(['«', '»'], "")).unwrap();
    (text, range(start, end))
}

/// Shows `diagnostic` at the marked range of the text.
#[track_caller]
fn check(marked: &str, diagnostic: Diagnostic, expected: &Expect) {
    let (text, range) = source(marked);
    let path = "src/Main.java";
    let subject = Subject::Text { path, text: &text };
    let shown = to_text(subject, &[diagnostic.at(range)], 0).unwrap();
    expected.assert_eq(&shown.text);
}

/// Shows an error at the marked range of the text.
#[track_caller]
fn check_marker(marked: &str, expected: &Expect) {
    check(marked, Diagnostic::error("an example message"), expected);
}

/// Shows diagnostics that have no range.
#[track_caller]
fn check_whole(subject: Subject<'_>, diagnostics: &[Diagnostic], expected: &Expect) {
    expected.assert_eq(&to_text(subject, diagnostics, 0).unwrap().text);
}

#[test]
fn an_error_at_a_place() {
    check(
        "class Main {\n  void run() {\n    int x = 1«»\n  }\n}\n",
        Diagnostic::error("expected `;`"),
        &expect![[r#"
            src/Main.java:3:14: error: expected `;`
              |
            3 |     int x = 1
              |              ^
        "#]],
    );
}

#[test]
fn a_warning_about_a_file() {
    check_whole(
        Subject::File {
            path: "src/Main.java",
        },
        &[Diagnostic::warning("an example message").with_help("an example of a help note")],
        &expect![[r#"
            src/Main.java: warning: an example message
              = help: an example of a help note
        "#]],
    );
}

#[test]
fn an_error_about_no_file() {
    check_whole(
        Subject::Nothing,
        &[Diagnostic::error("unknown option `--fast`")
            .with_help("run `ferr --help` to see the options")
            .with_note("an example of a note")],
        &expect![[r#"
            error: unknown option `--fast`
              = help: run `ferr --help` to see the options
              = note: an example of a note
        "#]],
    );
}

#[test]
fn only_a_finding_shows_its_code() {
    let message = "an example message";
    check(
        "«int» x;",
        Diagnostic::warning(message).as_finding("example-rule"),
        &expect![[r#"
            src/Main.java:1:1: warning[example-rule]: an example message
              |
            1 | int x;
              | ^^^
        "#]],
    );
    check(
        "«int» x;",
        Diagnostic::warning(message).with_code("example-code"),
        &expect![[r#"
            src/Main.java:1:1: warning: an example message
              |
            1 | int x;
              | ^^^
        "#]],
    );
    check_whole(
        Subject::File {
            path: "src/Main.java",
        },
        &[Diagnostic::warning(message).as_finding("example-rule")],
        &expect![[r#"
            src/Main.java: warning[example-rule]: an example message
        "#]],
    );
}

#[test]
fn notes_follow_an_excerpt_in_the_order_they_were_added() {
    check(
        "\n\n\n\n\n\n\tString s = «\"日本\"»;",
        Diagnostic::warning("an example message")
            .with_note("an example of a note")
            .with_help("an example of a help note"),
        &expect![[r#"
            src/Main.java:7:13: warning: an example message
              |
            7 |     String s = "日本";
              |                ^^^^^^
              = note: an example of a note
              = help: an example of a help note
        "#]],
    );
}

#[test]
fn a_note_may_have_several_lines() {
    let note = "one\ntwo\r\nthree\rfour\n\n   \n  five  \n";
    check(
        &format!("{}«x»", "\n".repeat(9)),
        Diagnostic::error("an example message").with_note(note),
        &expect![[r#"
            src/Main.java:10:1: error: an example message
               |
            10 | x
               | ^
               = note: one
                       two
                       three
                       four
                         five
        "#]],
    );
    check_whole(
        Subject::Nothing,
        &[Diagnostic::error("an example message").with_help(note)],
        &expect![[r#"
            error: an example message
              = help: one
                      two
                      three
                      four
                        five
        "#]],
    );
}

#[test]
fn a_text_with_nothing_in_it_leaves_no_space_at_the_end_of_a_line() {
    check_whole(
        Subject::Nothing,
        &[Diagnostic::error("  ").with_help("").with_note("\n \n")],
        &expect![[r#"
            error:
              = help:
              = note:
        "#]],
    );
}

#[test]
fn the_gutter_is_as_wide_as_the_line_number() {
    let (text, _) = source(&format!("{}«»", "x\n".repeat(10)));
    let at =
        |line: usize| Diagnostic::error("an example message").at(range(line * 2, line * 2 + 1));
    let subject = Subject::Text {
        path: "src/Main.java",
        text: &text,
    };
    check_whole(
        subject,
        &[at(9).with_help("ten"), at(8).with_help("nine")],
        &expect![[r#"
            src/Main.java:9:1: error: an example message
              |
            9 | x
              | ^
              = help: nine

            src/Main.java:10:1: error: an example message
               |
            10 | x
               | ^
               = help: ten
        "#]],
    );
}

#[test]
fn the_marker_is_at_the_start_in_the_middle_or_one_past_the_end() {
    check_marker(
        "«int» x = 1;",
        &expect![[r#"
        src/Main.java:1:1: error: an example message
          |
        1 | int x = 1;
          | ^^^
    "#]],
    );
    check_marker(
        "int «x» = 1;",
        &expect![[r#"
        src/Main.java:1:5: error: an example message
          |
        1 | int x = 1;
          |     ^
    "#]],
    );
    check_marker(
        "int x = 1;«»\n",
        &expect![[r#"
        src/Main.java:1:11: error: an example message
          |
        1 | int x = 1;
          |           ^
    "#]],
    );
    check_marker(
        "int «»x = 1;",
        &expect![[r#"
        src/Main.java:1:5: error: an example message
          |
        1 | int x = 1;
          |     ^
    "#]],
    );
    // The line ending alone is marked, which is past the end of its line too.
    check_marker(
        "int x = 1;«\n»",
        &expect![[r#"
        src/Main.java:1:11: error: an example message
          |
        1 | int x = 1;
          |           ^
    "#]],
    );
}

#[test]
fn an_empty_line() {
    check_marker(
        "a\n«»\nb",
        &expect![[r#"
        src/Main.java:2:1: error: an example message
          |
        2 |
          | ^
    "#]],
    );
    check_marker(
        "«»",
        &expect![[r#"
        src/Main.java:1:1: error: an example message
          |
        1 |
          | ^
    "#]],
    );
}

#[test]
fn a_range_that_spans_lines_is_marked_to_the_end_of_its_first() {
    check_marker(
        "void run() «{\r\n  stop();\r\n}»\r\n",
        &expect![[r#"
        src/Main.java:1:12: error: an example message
          |
        1 | void run() {
          |            ^
    "#]],
    );
}

#[test]
fn a_tab_is_four_cells_and_one_column() {
    check_marker(
        "\t\tint «x»;",
        &expect![[r#"
        src/Main.java:1:7: error: an example message
          |
        1 |         int x;
          |             ^
    "#]],
    );
    check_marker(
        "int«\tx»;",
        &expect![[r#"
        src/Main.java:1:4: error: an example message
          |
        1 | int    x;
          |    ^^^^^
    "#]],
    );
}

#[test]
fn spaces_and_tabs_at_the_end_of_a_line_are_marked_and_not_printed() {
    check_marker(
        "int x;« \t »",
        &expect![[r#"
        src/Main.java:1:7: error: an example message
          |
        1 | int x;
          |       ^^^^^^
    "#]],
    );
    check_marker(
        "  «  »",
        &expect![[r#"
        src/Main.java:1:3: error: an example message
          |
        1 |
          |   ^^
    "#]],
    );
}

#[test]
fn the_marker_counts_the_cells_of_wide_characters_and_combining_marks() {
    check_marker(
        "\"日本\" + «\"語\"»;",
        &expect![[r#"
        src/Main.java:1:8: error: an example message
          |
        1 | "日本" + "語";
          |          ^^^^
    "#]],
    );
    check_marker(
        "q\u{301} = «q\u{301}q\u{301}»;",
        &expect![[r#"
        src/Main.java:1:6: error: an example message
          |
        1 | q́ = q́q́;
          |     ^^
    "#]],
    );
    // The column counts UTF-16 code units, and this character takes two of them.
    check_marker(
        "\"😀\" + «x»;",
        &expect![[r#"
        src/Main.java:1:8: error: an example message
          |
        1 | "😀" + x;
          |        ^
    "#]],
    );
    // A combining mark by itself takes no cell, and is marked with one.
    check_marker(
        "q«\u{301}» = 1;",
        &expect![[r#"
        src/Main.java:1:2: error: an example message
          |
        1 | q́ = 1;
          |  ^
    "#]],
    );
}

/// `len` ASCII characters that show where in the line each one is.
fn ruler(len: usize) -> String {
    "1234567890".chars().cycle().take(len).collect()
}

#[test]
fn a_line_of_120_cells_is_shown_whole() {
    let (before, after) = (ruler(58), ruler(60));
    check_marker(
        &format!("{before}«日»{after}"),
        &expect![[r#"
        src/Main.java:1:59: error: an example message
          |
        1 | 1234567890123456789012345678901234567890123456789012345678日123456789012345678901234567890123456789012345678901234567890
          |                                                           ^^
    "#]],
    );
    // The marker is one past the end of the line, so it is not part of the 120.
    check_marker(
        &format!("{}«»", ruler(120)),
        &expect![[r#"
        src/Main.java:1:121: error: an example message
          |
        1 | 123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890
          |                                                                                                                         ^
    "#]],
    );
}

#[test]
fn a_long_line_is_cut_at_its_end() {
    check_marker(
        &format!("int «x»{}", ruler(200)),
        &expect![[r#"
        src/Main.java:1:5: error: an example message
          |
        1 | int x123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234…
          |     ^
    "#]],
    );
    check_marker(
        &format!("«»{}", ruler(121)),
        &expect![[r#"
        src/Main.java:1:1: error: an example message
          |
        1 | 12345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789…
          | ^
    "#]],
    );
}

#[test]
fn a_long_line_is_cut_at_its_start() {
    check_marker(
        &format!("{}«x» = 1;", ruler(200)),
        &expect![[r#"
        src/Main.java:1:201: error: an example message
          |
        1 | …89012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890x = 1;
          |                                                                                                                   ^
    "#]],
    );
    check_marker(
        &format!("{}«»", ruler(121)),
        &expect![[r#"
        src/Main.java:1:122: error: an example message
          |
        1 | …34567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901
          |                                                                                                                         ^
    "#]],
    );
}

#[test]
fn a_long_line_is_cut_on_both_sides_of_the_marked_text() {
    check_marker(
        &format!("{}«int»{}", ruler(200), ruler(200)),
        &expect![[r#"
            src/Main.java:1:201: error: an example message
              |
            1 | …456789012345678901234567890123456789012345678901234567890int1234567890123456789012345678901234567890123456789012345678…
              |                                                           ^^^
        "#]],
    );
}

#[test]
fn long_marked_text_is_cut_and_the_marker_stops_there() {
    check_marker(
        &format!("{}«{}»{}", ruler(50), ruler(81), ruler(50)),
        &expect![[r#"
            src/Main.java:1:51: error: an example message
              |
            1 | …3456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890…
              |                                        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
        "#]],
    );
    check_marker(
        &format!("{}«{}»", ruler(10), ruler(200)),
        &expect![[r#"
        src/Main.java:1:11: error: an example message
          |
        1 | 123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890…
          |           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    "#]],
    );
}

#[test]
fn a_cut_leaves_out_a_whole_character_and_never_a_part_of_one() {
    check_marker(
        &format!("{}«x»{}", "日".repeat(80), "日".repeat(80)),
        &expect![[r#"
            src/Main.java:1:81: error: an example message
              |
            1 | …日日日日日日日日日日日日日日日日日日日日日日日日日日日日日x日日日日日日日日日日日日日日日日日日日日日日日日日日日日日…
              |                                                            ^
        "#]],
    );
    let replaced = "\u{202E}".repeat(20);
    check_marker(
        &format!("{replaced}«x»{replaced}"),
        &expect![[r#"
        src/Main.java:1:21: error: an example message
          |
        1 | …<U+202E><U+202E><U+202E><U+202E><U+202E><U+202E><U+202E>x<U+202E><U+202E><U+202E><U+202E><U+202E><U+202E><U+202E>…
          |                                                          ^
    "#]],
    );
    // A combining mark goes with the character it is on.
    let combined = "日\u{301}".repeat(80);
    check_marker(
        &format!("{combined}«x»{combined}"),
        &expect![[r#"
        src/Main.java:1:161: error: an example message
          |
        1 | …日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́x日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́日́…
          |                                                            ^
    "#]],
    );
}

/// The marks take no cell, so the line has 5 cells however many there are.
#[test]
fn a_line_is_cut_where_too_many_characters_take_no_cell() {
    let shown = |marks: usize, before: &str, marked: &str, after: &str| {
        let marks = "\u{301}".repeat(marks);
        let parts = [before, marked, after].map(|part| part.replace('*', &marks));
        let (source, range) = source(&format!("{}«{}»{}", parts[0], parts[1], parts[2]));
        let subject = Subject::Text {
            path: "A.java",
            text: &source,
        };
        let text = to_text(subject, &[Diagnostic::error("x").at(range)], 0)
            .unwrap()
            .text;
        // The marks that are printed, as their number.
        let lines: Vec<&str> = text.lines().skip(2).collect();
        let count = lines[0].matches('\u{301}').count();
        let line = lines[0].replace('\u{301}', "");
        (line, lines[1].to_owned(), count)
    };
    let expected =
        |line: &str, marks: &str, count| (format!("1 | {line}"), format!("  | {marks}"), count);
    // As many as are shown of one part.
    assert_eq!(shown(479, "ab", "c*", "d"), expected("abcd", "  ^", 479));
    for many in [480, 100_000] {
        assert_eq!(shown(many, "ab*", "c", "d"), expected("…cd", " ^", 0));
        assert_eq!(shown(many, "ab", "c*", "d"), expected("abc…", "  ^", 479));
        assert_eq!(shown(many, "ab", "c", "d*"), expected("abcd…", "  ^", 479));
    }
}

#[test]
fn spaces_at_the_end_of_a_line_do_not_make_it_too_long() {
    let spaces = " \t".repeat(100);
    check_marker(
        &format!("int «x»;{spaces}"),
        &expect![[r#"
        src/Main.java:1:5: error: an example message
          |
        1 | int x;
          |     ^
    "#]],
    );
    check_marker(
        &format!("int x;{spaces}«  »{spaces}"),
        &expect![[r#"
        src/Main.java:1:207: error: an example message
          |
        1 | …
          |                                                                                                                     ^^
    "#]],
    );
}

/// One character of each range in the table of replaced characters.
const REPLACED: [char; 10] = [
    '\0', '\u{1B}', '\u{7F}', '\u{9F}', '\u{2028}', '\u{61C}', '\u{202E}', '\u{2066}', '\u{200B}',
    '\u{FEFF}',
];

#[test]
fn a_character_that_cannot_be_shown_is_replaced_in_a_line_of_source() {
    check_marker(
        "String role = \"user«\u{202E}»\";",
        &expect![[r#"
        src/Main.java:1:20: error: an example message
          |
        1 | String role = "user<U+202E>";
          |                    ^^^^^^^^
    "#]],
    );
    let all: String = REPLACED.iter().collect();
    check_marker(
        &format!("a«{all}»b"),
        &expect![[r#"
        src/Main.java:1:2: error: an example message
          |
        1 | a<U+0000><U+001B><U+007F><U+009F><U+2028><U+061C><U+202E><U+2066><U+200B><U+FEFF>b
          |  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    "#]],
    );
}

#[test]
fn a_character_that_cannot_be_shown_is_replaced_in_a_header_and_in_a_note() {
    let all: String = REPLACED.iter().collect();
    let path = format!("src/{all}\n\t.java");
    check_whole(
        Subject::File { path: &path },
        &[Diagnostic::error(format!("unexpected `{all}\r\n\t`"))
            .with_note(format!("a note with `{all}\t`"))],
        &expect![[r#"
            src/<U+0000><U+001B><U+007F><U+009F><U+2028><U+061C><U+202E><U+2066><U+200B><U+FEFF><U+000A><U+0009>.java: error: unexpected `<U+0000><U+001B><U+007F><U+009F><U+2028><U+061C><U+202E><U+2066><U+200B><U+FEFF><U+000D><U+000A><U+0009>`
              = note: a note with `<U+0000><U+001B><U+007F><U+009F><U+2028><U+061C><U+202E><U+2066><U+200B><U+FEFF><U+0009>`
        "#]],
    );
}

#[test]
fn diagnostics_are_sorted_and_have_an_empty_line_between_them() {
    let (text, first) = source("«a» b");
    let subject = Subject::Text {
        path: "A.java",
        text: &text,
    };
    check_whole(
        subject,
        &[
            Diagnostic::error("the last").at(range(2, 3)),
            Diagnostic::warning("the second").at(first),
            Diagnostic::warning("the second").at(first),
            Diagnostic::warning("the first"),
        ],
        &expect![[r#"
            A.java: warning: the first

            A.java:1:1: warning: the second
              |
            1 | a b
              | ^

            A.java:1:1: warning: the second
              |
            1 | a b
              | ^

            A.java:1:3: error: the last
              |
            1 | a b
              |   ^
        "#]],
    );
}

/// Shows some diagnostics of a text and how many syntax errors were left out.
#[track_caller]
fn check_left_out(diagnostics: &[Diagnostic], left_out: u32, expected: &Expect) {
    let (text, _) = source("«a» b");
    let path = "src/Main.java";
    let subject = Subject::Text { path, text: &text };
    let shown = to_text(subject, diagnostics, left_out).unwrap();
    expected.assert_eq(&shown.text);
}

#[test]
fn a_last_header_says_how_many_syntax_errors_are_not_shown() {
    // One with no range comes first in the order, and the number still comes last.
    let diagnostics = [
        Diagnostic::error("an example message").at(range(2, 3)),
        Diagnostic::warning("a warning about the file").with_note("an example of a note"),
    ];
    check_left_out(
        &diagnostics,
        50,
        &expect![[r#"
        src/Main.java: warning: a warning about the file
          = note: an example of a note

        src/Main.java:1:3: error: an example message
          |
        1 | a b
          |   ^

        src/Main.java: error: 50 more syntax errors are not shown
    "#]],
    );
    check_left_out(
        &diagnostics,
        1,
        &expect![[r#"
        src/Main.java: warning: a warning about the file
          = note: an example of a note

        src/Main.java:1:3: error: an example message
          |
        1 | a b
          |   ^

        src/Main.java: error: 1 more syntax error is not shown
    "#]],
    );
    check_left_out(
        &diagnostics,
        0,
        &expect![[r#"
        src/Main.java: warning: a warning about the file
          = note: an example of a note

        src/Main.java:1:3: error: an example message
          |
        1 | a b
          |   ^
    "#]],
    );
}

#[test]
fn errors_that_are_left_out_are_shown_with_no_diagnostic_too() {
    check_left_out(
        &[],
        u32::MAX,
        &expect![[r#"
        src/Main.java: error: 4294967295 more syntax errors are not shown
    "#]],
    );
    let shown = to_text(Subject::File { path: "A.java" }, &[], 2).unwrap();
    expect![[r#"
        A.java: error: 2 more syntax errors are not shown
    "#]]
    .assert_eq(&shown.text);
    let shown = to_text(Subject::Nothing, &[], 2).unwrap();
    expect![[r#"
        error: 2 more syntax errors are not shown
    "#]]
    .assert_eq(&shown.text);
    assert_eq!(shown.parts, [(0..5, Part::Severity(Severity::Error))]);
}

#[test]
fn no_diagnostics_are_no_text() {
    let shown = to_text(Subject::Nothing, &[], 0).unwrap();
    assert_eq!((shown.text.as_str(), shown.parts.len()), ("", 0));
}

#[test]
fn the_colored_parts_are_the_severity_and_the_marks() {
    let (text, marked) = source("String «error» = \"^^\";");
    let subject = Subject::Text {
        path: "error/A.java",
        text: &text,
    };
    let diagnostics = [
        Diagnostic::error("error").at(marked),
        Diagnostic::warning("^ warning")
            .at(range(0, 6))
            .as_finding("error"),
        Diagnostic::warning("warning"),
    ];
    let shown = to_text(subject, &diagnostics, 0).unwrap();
    let parts: Vec<_> = shown
        .parts
        .into_iter()
        .map(|(range, part)| (shown.text.get(range).unwrap(), part))
        .collect();
    assert_eq!(
        parts,
        [
            ("warning", Part::Severity(Severity::Warning)),
            ("warning", Part::Severity(Severity::Warning)),
            ("^^^^^^", Part::Marks(Severity::Warning)),
            ("error", Part::Severity(Severity::Error)),
            ("^^^^^", Part::Marks(Severity::Error)),
        ]
    );
}

#[test]
fn a_range_without_its_text_is_refused() {
    let no_text = Err(ShowError::NoText { range: range(0, 1) });
    let diagnostics = [
        Diagnostic::error("an example message"),
        Diagnostic::error("an example message").at(range(0, 1)),
    ];
    assert_eq!(to_text(Subject::Nothing, &diagnostics, 0), no_text);
    assert_eq!(
        to_text(Subject::File { path: "A" }, &diagnostics, 0),
        no_text
    );
}

#[test]
fn a_range_that_is_not_in_the_text_is_refused() {
    let text = SourceText::from_string("é\r\n".to_owned()).unwrap();
    let show = |range| {
        let diagnostic = Diagnostic::error("an example message").at(range);
        to_text(
            Subject::Text {
                path: "A",
                text: &text,
            },
            &[diagnostic],
            0,
        )
        .unwrap_err()
    };
    let offset = |at| Offset::from_usize(at).unwrap();
    let cases = [
        (
            range(1, 2),
            PositionError::InsideACharacter { offset: offset(1) },
        ),
        (
            range(0, 3),
            PositionError::InsideALineEnding { offset: offset(3) },
        ),
        (
            range(0, 5),
            PositionError::PastTheEnd {
                offset: offset(5),
                len: 4,
            },
        ),
    ];
    for (range, error) in cases {
        assert_eq!(show(range), ShowError::NotAPlace { range, error });
    }
}
