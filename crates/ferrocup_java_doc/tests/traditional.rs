//! What the parser of traditional comments promises of any comment, its limit on nesting, and the
//! problems that it lists.
#![expect(
    clippy::unwrap_used,
    clippy::string_slice,
    reason = "a test stops at a comment that has no tree"
)]

mod shared;

use std::sync::Arc;

use expect_test::expect;
use ferrocup_java_doc::{
    DocComment, DocError, DocProblemKind, NESTING_LIMIT, check, parse_traditional,
};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};
use proptest::prelude::*;
use proptest::sample::select;

use crate::shared::{check_promises, on_a_small_stack};

/// What matters in a comment. A `%` is the backslash of a Unicode escape.
const PARTS: &[&str] = &[
    "{@code ",
    "{@literal",
    "{@link ",
    "{@link A",
    "{@linkplain A#b ",
    "{@value #a",
    "{@value %d ",
    "{@index a",
    "{@index \"a b\" ",
    "{@summary ",
    "{@return ",
    "{@snippet ",
    "{@snippet a=b :\n * ",
    "{@systemProperty a.b",
    "{@inheritDoc",
    "{@docRoot}",
    "{@foo ",
    "{@",
    "{@@",
    "{",
    "}",
    "@",
    "@@",
    "@param a",
    "@param <T>",
    "@see A",
    "@see \"a",
    "@see <",
    "@throws A",
    "@since",
    "@return",
    "@serialField a B",
    "@spec a",
    "@code",
    "@foo ",
    "\n",
    "\r",
    "\r\n",
    "\n * ",
    "\n *",
    "\n ",
    " ",
    "\t",
    "\u{C}",
    "*",
    "**",
    "/",
    "a",
    "b.",
    "é",
    "𝒳",
    "\0",
    "A#b(int, C d)",
    "A<",
    "(",
    "a/",
    "##",
    "\"",
    "'",
    "`",
    "=",
    ":",
    ";",
    ",",
    ".",
    "#",
    "&",
    "&amp;",
    "&#1",
    "&#x",
    "<",
    ">",
    "/>",
    "</",
    "<b>",
    "</b>",
    "<p",
    "<a b=\"",
    "<a b='c'",
    "<a b=",
    "<!--",
    "-->",
    "<!",
    "<![CDATA[",
    "]]>",
    "<!doctype ",
    "%u007b",
    "%u007d",
    "%uu0040",
    "%u000a",
    "%u002a",
    "%u003c",
    "%ud835%udcb3",
    "%ud835",
    "%u00",
    "%%",
];

fn version() -> impl Strategy<Value = JavaVersion> {
    select(JavaVersion::all().collect::<Vec<_>>())
}

/// The inside of a comment, without what would end it.
fn content() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => prop::collection::vec(select(PARTS), 0..40)
            .prop_map(|parts| parts.concat().replace('%', "\\")),
        1 => prop::collection::vec(any::<char>(), 0..40).prop_map(String::from_iter),
    ]
}

/// A text with a comment in the middle, and where the comment is.
fn framed(content: &str) -> (Arc<SourceText>, TextRange) {
    let before = "class A {} ";
    let text = format!("{before}/**{content}*/ class B {{}}");
    let start = Offset::from_usize(before.len()).unwrap();
    let end = Offset::from_usize(text.len() - " class B {}".len()).unwrap();
    let text = SourceText::from_string(text).unwrap();
    (Arc::new(text), TextRange::new(start, end).unwrap())
}

fn parsed(content: &str, version: JavaVersion) -> DocComment {
    let (text, range) = framed(content);
    let comment = parse_traditional(&text, range, version).unwrap();
    assert_eq!(check(&comment), Ok(()));
    comment
}

proptest! {
    #[test]
    fn every_byte_of_any_comment_is_in_exactly_one_piece(content in content(), version in version()) {
        let (text, range) = framed(&content);
        let comment = match parse_traditional(&text, range, version) {
            Ok(comment) => comment,
            // An odd backslash before the `*/` makes something else of it, which is no comment.
            Err(DocError::NotAComment(_)) => return Ok(()),
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        };
        check_promises(&comment, range)?;
        let again = parse_traditional(&text, range, version).unwrap();
        prop_assert_eq!(format!("{comment:#?}"), format!("{again:#?}"));
    }
}

#[test]
fn what_is_not_a_traditional_comment_has_no_tree() {
    for text in [
        "",
        "/",
        "/* a */",
        "/**/",
        "/** a",
        "// a */",
        "/// a",
        "a",
        "/** a */ ",
    ] {
        let source = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
        let end = Offset::from_usize(text.len()).unwrap();
        let range = TextRange::new(Offset::new(0), end).unwrap();
        let error = parse_traditional(&source, range, JavaVersion::NEWEST).err();
        assert_eq!(error, Some(DocError::NotAComment(range)), "{text}");
    }
    // A range that ends after the text, and one that starts inside a character.
    let source = Arc::new(SourceText::from_string("é/** */".to_owned()).unwrap());
    for (start, end) in [(2, 90), (1, 9)] {
        let range = TextRange::new(Offset::new(start), Offset::new(end)).unwrap();
        let error = parse_traditional(&source, range, JavaVersion::NEWEST).err();
        assert_eq!(error, Some(DocError::NotAComment(range)));
    }
}

#[test]
fn a_tag_deeper_than_the_limit_is_erroneous() {
    on_a_small_stack(|| {
        for (open, close) in [
            ("{@return ", "}"),
            ("{@link A ", "}"),
            ("<a b=\"{@return ", "}\">"),
            ("{@index a <b c={@summary ", "}>}"),
        ] {
            let tags_of_one = open.matches("{@").count();
            for levels in [
                NESTING_LIMIT / tags_of_one,
                NESTING_LIMIT / tags_of_one + 1,
                5_000,
            ] {
                let content = open.repeat(levels) + "x" + &close.repeat(levels);
                let comment = parsed(&content, JavaVersion::NEWEST);
                let too_deep = comment.problems().iter();
                let too_deep = too_deep.filter(|it| it.kind == DocProblemKind::NestingTooDeep);
                let is_too_deep = levels * tags_of_one > NESTING_LIMIT;
                assert_eq!(too_deep.count() > 0, is_too_deep, "{levels} times {open}");
            }
        }
    });
}

#[test]
fn a_reference_that_nests_too_deep_is_a_problem() {
    on_a_small_stack(|| {
        for (levels, problems) in [(32, 0), (33, 1), (50_000, 1)] {
            let content = format!("{{@link {}A{}}}", "A<".repeat(levels), ">".repeat(levels));
            let comment = parsed(&content, JavaVersion::NEWEST);
            let kinds: Vec<_> = comment
                .problems()
                .iter()
                .map(|problem| problem.kind)
                .collect();
            assert_eq!(kinds, vec![DocProblemKind::NestingTooDeep; problems]);
        }
    });
}

#[test]
fn the_tree_of_a_comment_with_each_kind_of_node() {
    let comment = parsed(
        "* First &amp; {@link A#b(int) c}.\n     * <a href='d'>e</a><br/> @@\n     * @@ {@snippet x=y :\n  z }\n * @param <T> f\n * @since\n ",
        JavaVersion::NEWEST,
    );
    expect![[r##"
        Comment@11..142
          Open@11..15 "/***"
          Whitespace@15..16 " "
          Description@16..112
            Text@16..21 "First"
            Whitespace@21..22 " "
            Entity@22..27
              Mark@22..23 "&"
              Name@23..26 "amp"
              Mark@26..27 ";"
            Whitespace@27..28 " "
            InlineTag@28..46
              Mark@28..30 "{@"
              Name@30..34 "link"
              Whitespace@34..35 " "
              Reference@35..43
                Name@35..36 "A"
                Mark@36..37 "#"
                Name@37..38 "b"
                Mark@38..39 "("
                Mark@39..42 "int"
                Mark@42..43 ")"
              Whitespace@43..44 " "
              Description@44..45
                Text@44..45 "c"
              Mark@45..46 "}"
            Text@46..47 "."
            LineBreak@47..48 "\n"
            Margin@48..54 "     *"
            Whitespace@54..55 " "
            HtmlStartTag@55..67
              Mark@55..56 "<"
              Name@56..57 "a"
              Whitespace@57..58 " "
              Attribute@58..66
                Name@58..62 "href"
                Mark@62..63 "="
                Mark@63..64 "'"
                Text@64..65 "d"
                Mark@65..66 "'"
              Mark@66..67 ">"
            Text@67..68 "e"
            HtmlEndTag@68..72
              Mark@68..70 "</"
              Name@70..71 "a"
              Mark@71..72 ">"
            HtmlStartTag@72..77
              Mark@72..73 "<"
              Name@73..75 "br"
              Mark@75..76 "/"
              Mark@76..77 ">"
            Whitespace@77..78 " "
            Text@78..80 "@@"
            LineBreak@80..81 "\n"
            Margin@81..87 "     *"
            Whitespace@87..88 " "
            Escape@88..90
              Mark@88..90 "@@"
            Whitespace@90..91 " "
            InlineTag@91..112
              Mark@91..93 "{@"
              Name@93..100 "snippet"
              Whitespace@100..101 " "
              Attribute@101..104
                Name@101..102 "x"
                Mark@102..103 "="
                Text@103..104 "y"
              Whitespace@104..105 " "
              Mark@105..106 ":"
              Snippet@106..111
                LineBreak@106..107 "\n"
                Whitespace@107..109 "  "
                Text@109..110 "z"
                Whitespace@110..111 " "
              Mark@111..112 "}"
          LineBreak@112..113 "\n"
          Margin@113..115 " *"
          Whitespace@115..116 " "
          BlockTag@116..132
            Mark@116..117 "@"
            Name@117..122 "param"
            Whitespace@122..123 " "
            Mark@123..124 "<"
            Name@124..125 "T"
            Mark@125..126 ">"
            Whitespace@126..127 " "
            Description@127..128
              Text@127..128 "f"
            LineBreak@128..129 "\n"
            Margin@129..131 " *"
            Whitespace@131..132 " "
          BlockTag@132..140
            Mark@132..133 "@"
            Name@133..138 "since"
            LineBreak@138..139 "\n"
            Whitespace@139..140 " "
          Close@140..142 "*/"

    "##]]
    .assert_debug_eq(&comment);
}

#[test]
fn each_problem_is_listed_where_it_is() {
    let problems = |content: &str| {
        let comment = parsed(content, JavaVersion::NEWEST);
        let text = comment.source().as_str().to_owned();
        let problems = comment.problems().iter();
        let problems = problems.map(|it| format!("{:?} {:?}", it.kind, &text[it.range.to_usize()]));
        problems.collect::<Vec<_>>().join("\n")
    };
    expect![[r#"UnclosedInlineTag "b <c {@code d\n * @x""#]]
        .assert_eq(&problems(" a {@link A b <c {@code d\n * @x "));
    expect![[r#"
        MissingTagName "{@"
        MissingArgument "{@index"
        UnexpectedContent "{@value #a b"
        MalformedReference "{@link 1"
        MalformedHtml "<"
        MalformedEntity "&a"
        MalformedEntity "&#x"
        MissingTagName "@"
        MissingArgument "@param"
        UnexpectedContent "@param 1"
        UnexpectedContent "@see \"a\" b"
        MisplacedTag "@code a\n * b"
        MalformedReference "@throws A#b c {@foo""#]].assert_eq(&problems(
        " {@ a} {@index} {@value #a b} {@link 1} < &a &#x;\n * @\n * @param\n * @param 1\n * @see \"a\" b\n * @code a\n * b\n * @throws A#b c {@foo",
    ));
}

#[test]
fn a_tag_that_ends_at_a_block_tag_is_one_problem() {
    // Before Java 21 an `@` at the start of a line ends a tag that takes a label.
    for (content, tag) in [
        (" {@index a\n * @param b c ", "{@"),
        (" {@link A\n * @param b c ", "{@"),
        (" {@return\n * @param b c ", "{@"),
        (" {@index a b\n * @param b c ", "b"),
    ] {
        let comment = parsed(content, JavaVersion::JAVA_17);
        let text = comment.source().as_str();
        let problems = comment.problems().iter();
        let problems: Vec<_> = problems
            .map(|it| (it.kind, &text[it.range.to_usize()]))
            .collect();
        assert_eq!(
            problems,
            [(DocProblemKind::UnclosedInlineTag, tag)],
            "{content:?}"
        );
    }
}
