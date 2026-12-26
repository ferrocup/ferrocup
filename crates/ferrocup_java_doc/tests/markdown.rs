//! What the parser of Markdown comments promises of any comment, its limit on nesting, and what is not
//! the lines of one comment.
#![expect(
    clippy::unwrap_used,
    clippy::string_slice,
    reason = "a test stops at a comment that has no tree"
)]

mod shared;

use std::sync::Arc;

use expect_test::expect;
use ferrocup_java_doc::{DocComment, DocError, DocProblemKind, NESTING_LIMIT, parse_markdown};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};
use proptest::prelude::*;
use proptest::sample::select;

use crate::shared::{check_promises, on_a_small_stack};

/// What matters in a comment. A `%` is the backslash of a Unicode escape. A line feed ends a line, and
/// the next one starts with `///`.
const PARTS: &[&str] = &[
    "{@code ",
    "{@code a}",
    "{@link A",
    "{@return ",
    "{@snippet a=b :\n",
    "{@foo ",
    "{@",
    "{@@",
    "{",
    "}",
    "@",
    "@@",
    "@*",
    "*@/",
    "@param a",
    "@param <T>",
    "@see A",
    "@see \"a\" ",
    "@throws A",
    "@return",
    "@code",
    "@foo ",
    "\n",
    "\n",
    "\n\n",
    "\n    ",
    "\n  ",
    "\n- ",
    "\n> ",
    "\n```\n",
    "\n@",
    " ",
    "  ",
    "    ",
    "\t",
    "\u{C}",
    "`",
    "``",
    "```",
    "````",
    "~~~",
    "- ",
    "* ",
    "+ ",
    "-",
    "*",
    "_",
    "1. ",
    "12) ",
    "0123456789. ",
    ">",
    "> ",
    "#",
    "# ",
    "===",
    "---",
    "***",
    "\\",
    "\\\\",
    "/",
    "//",
    "a",
    "b.",
    "é",
    "𝒳",
    "\0",
    "\u{2003}",
    "A#b(int, C d)",
    "(",
    "[a](b)",
    "[A]",
    "| a |",
    "&amp;",
    "<b>",
    "<!--",
    "%u007b",
    "%u007d",
    "%uu0040",
    "%u0060",
    "%u002d",
    "%u0020",
    "%u003e",
    "%u005c",
    "%ud835%udcb3",
    "%ud835",
    "%u00",
    "%%",
];

fn version() -> impl Strategy<Value = JavaVersion> {
    select(JavaVersion::all().collect::<Vec<_>>())
}

/// What is after the `///` of each line.
fn content() -> impl Strategy<Value = String> {
    let any_text = prop::collection::vec(any::<char>(), 0..40).prop_map(String::from_iter);
    prop_oneof![
        4 => prop::collection::vec(select(PARTS), 0..40)
            .prop_map(|parts| parts.concat().replace('%', "\\")),
        1 => any_text.prop_map(|text| text.replace('\r', "\n")),
    ]
}

/// A text with a comment in the middle, whose lines end with `line_end`, and where its lines are.
fn framed(content: &str, line_end: &str) -> (Arc<SourceText>, Vec<TextRange>) {
    let mut text = "class A {}".to_owned();
    let mut lines = Vec::new();
    for line in content.split('\n') {
        text.push_str(line_end);
        text.push_str("  ");
        let start = Offset::from_usize(text.len()).unwrap();
        text.push_str("///");
        text.push_str(line);
        let end = Offset::from_usize(text.len()).unwrap();
        lines.push(TextRange::new(start, end).unwrap());
    }
    text.push_str(line_end);
    text.push_str("class B {}");
    (Arc::new(SourceText::from_string(text).unwrap()), lines)
}

fn parsed(content: &str) -> DocComment {
    let (text, lines) = framed(content, "\n");
    let comment = parse_markdown(&text, &lines, JavaVersion::NEWEST).unwrap();
    check_promises(&comment, comment.range()).unwrap();
    comment
}

proptest! {
    #[test]
    fn every_byte_of_any_comment_is_in_exactly_one_piece(
        content in content(),
        line_end in select(vec!["\n", "\r", "\r\n", "\\u000a", "\\u000d\n"]),
        version in version(),
    ) {
        let (text, lines) = framed(&content, line_end);
        let comment = match parse_markdown(&text, &lines, version) {
            Ok(comment) => comment,
            // A backslash at the end of a line makes something else of a line terminator's escape.
            Err(DocError::NotAComment(_)) if line_end.starts_with('\\') => return Ok(()),
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        };
        let range = TextRange::new(lines[0].start(), lines[lines.len() - 1].end()).unwrap();
        check_promises(&comment, range)?;
        let again = parse_markdown(&text, &lines, version).unwrap();
        prop_assert_eq!(format!("{comment:#?}"), format!("{again:#?}"));
    }
}

#[test]
fn what_is_not_the_lines_of_one_comment_has_no_tree() {
    let line_ranges = |text: &str| {
        let mut lines = Vec::new();
        for (start, _) in text.match_indices("//") {
            if text[..start].ends_with('/') {
                continue;
            }
            let end = text[start..]
                .find(['\n', '|'])
                .map_or(text.len(), |end| start + end);
            let offset = |at| Offset::from_usize(at).unwrap();
            lines.push(TextRange::new(offset(start), offset(end)).unwrap());
        }
        lines
    };
    for (text, is_comment) in [
        ("///", true),
        ("/// a\n/// b", true),
        ("/// a\n \t ///", true),
        ("// a", false),
        ("/// a\n// b", false),
        ("/// a\n\n/// b", false),
        ("/// a\n;/// b", false),
        ("/// a|/// b", false),
        ("/// a|  /// b", false),
    ] {
        let source = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
        let result = parse_markdown(&source, &line_ranges(text), JavaVersion::NEWEST);
        assert_eq!(result.is_ok(), is_comment, "{text:?}");
    }

    let source = Arc::new(SourceText::from_string("/// a\n/// é".to_owned()).unwrap());
    let range = |start, end| TextRange::new(Offset::new(start), Offset::new(end)).unwrap();
    for lines in [
        // None, the wrong order, a line twice, one that goes on into the next, one that ends inside a
        // character, and one that ends after the text.
        vec![],
        vec![range(6, 12), range(0, 5)],
        vec![range(0, 5), range(0, 5)],
        vec![range(0, 12)],
        vec![range(0, 5), range(6, 11)],
        vec![range(0, 5), range(6, 90)],
    ] {
        let result = parse_markdown(&source, &lines, JavaVersion::NEWEST);
        assert!(matches!(result, Err(DocError::NotAComment(_))), "{lines:?}");
    }
}

#[test]
fn a_tag_deeper_than_the_limit_is_erroneous() {
    on_a_small_stack(|| {
        for (open, close) in [("{@return ", "}"), ("{@link A\n- ", "}")] {
            for levels in [NESTING_LIMIT, NESTING_LIMIT + 1, 5_000] {
                let comment = parsed(&(open.repeat(levels) + "x" + &close.repeat(levels)));
                let too_deep = comment.problems().iter();
                let too_deep = too_deep.filter(|it| it.kind == DocProblemKind::NestingTooDeep);
                let is_too_deep = levels > NESTING_LIMIT;
                assert_eq!(too_deep.count() > 0, is_too_deep, "{levels} times {open}");
            }
        }
    });
}

#[test]
fn an_older_version_reads_a_comment_as_java_24_does() {
    let (text, lines) = framed("a\n\n    {@code b}\n@param c d {@snippet e}", "\n");
    let trees = JavaVersion::all().map(|version| {
        let comment = parse_markdown(&text, &lines, version).unwrap();
        format!("{comment:#?}")
    });
    let trees: Vec<_> = trees.collect();
    assert!(trees.iter().all(|tree| *tree == trees[0]));
}

#[test]
fn the_tree_of_a_comment_with_each_part_of_the_form() {
    let comment = parsed(
        "   A `{@code a}`\n\n  - {@code b}\n\n        {@code c}\n  - @param d e\n    ```\n  @f\n  ```\n  @@",
    );
    expect![[r#"
        Comment@13..150
          LineMarker@13..16 "///"
          Margin@16..18 "  "
          Description@18..86
            Whitespace@18..19 " "
            Text@19..20 "A"
            Whitespace@20..21 " "
            Text@21..28 "`{@code"
            Whitespace@28..29 " "
            Text@29..32 "a}`"
            LineBreak@32..33 "\n"
            Margin@33..35 "  "
            LineMarker@35..38 "///"
            LineBreak@38..39 "\n"
            Margin@39..41 "  "
            LineMarker@41..44 "///"
            Margin@44..46 "  "
            Text@46..47 "-"
            Whitespace@47..48 " "
            InlineTag@48..57
              Mark@48..50 "{@"
              Name@50..54 "code"
              Whitespace@54..55 " "
              Text@55..56 "b"
              Mark@56..57 "}"
            LineBreak@57..58 "\n"
            Margin@58..60 "  "
            LineMarker@60..63 "///"
            LineBreak@63..64 "\n"
            Margin@64..66 "  "
            LineMarker@66..69 "///"
            Margin@69..71 "  "
            Whitespace@71..77 "      "
            Text@77..83 "{@code"
            Whitespace@83..84 " "
            Text@84..86 "c}"
          LineBreak@86..87 "\n"
          Margin@87..89 "  "
          LineMarker@89..92 "///"
          Margin@92..94 "  "
          Mark@94..95 "-"
          Whitespace@95..96 " "
          BlockTag@96..127
            Mark@96..97 "@"
            Name@97..102 "param"
            Whitespace@102..103 " "
            Name@103..104 "d"
            Whitespace@104..105 " "
            Description@105..119
              Text@105..106 "e"
              LineBreak@106..107 "\n"
              Margin@107..109 "  "
              LineMarker@109..112 "///"
              Margin@112..114 "  "
              Whitespace@114..116 "  "
              Text@116..119 "```"
            LineBreak@119..120 "\n"
            Margin@120..122 "  "
            LineMarker@122..125 "///"
            Margin@125..127 "  "
          BlockTag@127..150
            Mark@127..128 "@"
            Name@128..129 "f"
            LineBreak@129..130 "\n"
            Margin@130..132 "  "
            LineMarker@132..135 "///"
            Margin@135..137 "  "
            Description@137..150
              Text@137..140 "```"
              LineBreak@140..141 "\n"
              Margin@141..143 "  "
              LineMarker@143..146 "///"
              Margin@146..148 "  "
              Text@148..150 "@@"

    "#]]
    .assert_debug_eq(&comment);
}
