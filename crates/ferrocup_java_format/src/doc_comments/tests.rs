use ferrocup_java_parser::parse;

use super::*;
use crate::format::print_tree;
use ferrocup_config::FormatterSettings;

/// Comments in which a word, a tag or an element could be read as something else in another place.
/// `§` stands for a backslash and a `u`, so that no Unicode escape is written here.
const COMMENTS: [&str; 37] = [
    "/** one two three */",
    "/** one\n * two\n *\n * three four\n *\n *\n * <p>five\n */",
    "/**\n * one two @return three @param four @deprecated five, @ @x and a@b\n */",
    "/**\n * one <br>two<br/>three<BR>\n * four\n */",
    "/**\n * <p>one</p>\n * <p class=\"a  b\">two <em>three</em> four</p>\n */",
    "/**\n * <ul><li>one two three<li>four<ol><li>five</li></ol></li></ul>six seven\n */",
    "/**\n * <dl><dt>one two<dd>three four five</dl><li>six seven\n */",
    "/**\n * <h2>one two three\n *\n * </h2>\n * four */",
    "/**\n * <h2>one two three</h2>four five<blockquote>six seven</blockquote>\n */",
    "/**\n * one <pre>\n *   two   three\n *\n * four</pre>five six\n */",
    "/**\n * one <table><tr><td>  two\n * </table> three\n */",
    "/**\n * one <!-- two   three\n *   four --> five\n */",
    "/**\n * one <code>two   three\n *   four</code> five <code>six</code>seven eight\n */",
    "/**\n * one {@code two   three\n *   four} five {@code six}, seven {@code } eight\n */",
    "/**\n * one {@code\n * two   three} four {@code\n *   five\n *   six} ({@code\n * seven})eight\n */",
    "/**\n * {@code\n * one}<p>{@code\n * two}<li>{@code  \n * three}<pre>{@code\n * a}</pre>{@code\n * b}\n */",
    "/**\n * {@literal one} two({@literal three four}, {@literal\n * five}, {@literal  six}) {@code\n *\n * a}\n */",
    "/**\n * {@link A {@code\n * a}} {@return {@code\n * b} c}\n * @return {@code\n *   d} {@code\n * }\n */",
    "/**\n * one {@link A#b(int, C) two three}, four {@literal five <b> six} {@inheritDoc}\n */",
    "/**\n * one {@value #A} {@index \"two  three\" four} {@unknown five  six}\n */",
    "/**\n * one {@snippet lang=java : \n * two}\n */",
    "/**\n * one two\n * {@snippet :\n *   a  b\n * }\n * three four\n */",
    "/**\n * {@return one two three} four\n */",
    "/**\n * {@summary one two. three} four\n */",
    "/**\n * one &lt; two & three < four > five {six} seven} {eight\n */",
    "/**\n * one - two * three / four // five */",
    "/**\n * one\n * @param a two three four\n *\n * five six\n * @param b\n * @return seven\n */",
    "/**\n * @param <T> one two\n * @throws A three four\n * @see A#b(int, C) five six\n */",
    "/**\n * @see \"one two three\"\n * @see <a href=\"a\">four five</a>\n */",
    "/**\n * @deprecated one two\n * <ul>\n * <li>three four\n * </ul>\n * five\n */",
    "/**\n * @deprecated\n * @deprecated one\n * @since 1\n */",
    "/**\n * @serialField one Two three four\n * @unknown.tag five six\n * @see 1 2\n */",
    "/**one**/",
    "/** ** one two\n *** three\n four */",
    "/** one§0061 two §uu0062three §d83d§de00 four */",
    "/** 😀 é one\t\ttwo three */",
    "/** one {@link A two @three four} {@return five {@linkplain B @six} seven} */",
];

/// The versions between which the reading of a comment changes.
const VERSIONS: [JavaVersion; 7] = [
    JavaVersion::JAVA_8,
    JavaVersion::JAVA_11,
    JavaVersion::JAVA_16,
    JavaVersion::JAVA_17,
    JavaVersion::JAVA_21,
    JavaVersion::JAVA_25,
    JavaVersion::NEWEST,
];

/// A copy that is read back has one space before most of its lines, however far its column is. It
/// is read as the same comment as one with as many spaces as the column has before each.
#[test]
fn a_copy_with_less_indent_is_read_the_same() {
    let markdown = [
        "/// one two three\n/// four",
        "/// - one two\n///   three\n///\n///       four five\n/// > six\n/// seven",
        "/// one `two   three` [four five][A] six\n///\n/// ```\n///   a  b\n/// ```\n/// @param a b c",
        "/// | a | b |\n/// |---|---|\n///\n/// # one two\n/// @return three {@code\n/// four}",
    ];
    // So many places where reading HTML fails that the parser's work limit decides how the last
    // element is read, which counts the spaces before `*/`.
    let wasteful = format!("/** {}<b>x</b> */", "<a b=\" <!--{@code --> ".repeat(110));
    let traditional = COMMENTS.iter().copied().chain([wasteful.as_str()]);
    let traditional = traditional.map(|text| (Form::Traditional, text));
    let markdown = markdown.iter().map(|&text| (Form::Markdown, text));
    for (form, text) in traditional.chain(markdown) {
        let text = text.replace('§', "\\u");
        for version in VERSIONS {
            let comment = form.read(&text, version).unwrap();
            let Some(filled) = form.lay_out(&comment, version, false) else {
                // The comment that the work limit is in must not drop out unseen.
                assert_ne!(text, wasteful, "{version:?}");
                continue;
            };
            for column in TRIED_COLUMNS {
                let indent = " ".repeat(usize::try_from(column).unwrap());
                let whole = filled
                    .lines(comment.source(), column, TRIED_WIDTH)
                    .join(&format!("\n{indent}"));
                let [copy, whole] = [filled.text(comment.source(), column, TRIED_WIDTH), whole]
                    .map(|tried| {
                        let again = form.read(&tried, version).expect(&tried);
                        let filled = form.lay_out(&again, version, false);
                        (
                            form.content(&again, version, false),
                            filled.map(|filled| filled.lines(again.source(), column, TRIED_WIDTH)),
                        )
                    });
                assert_eq!(copy, whole, "{text:?} {version:?} {column}");
            }
        }
    }
}

/// A layout is read back only when it changes what the file has.
#[test]
fn a_comment_that_stays_as_it_is_is_not_read_back() {
    let formatted = "class A {\n  /** One two. */\n  int a;\n\n  /**\n   * Three.\n   *\n   * @return four\n   */\n  int b() {}\n\n  /// Five six.\n  int c;\n}\n";
    let changed = formatted.replace("One two.", "One    two.");
    for (text, expected) in [(formatted, 0), (changed.as_str(), 1)] {
        let source = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
        let tree = parse(&source, JavaVersion::NEWEST).unwrap().tree;
        read_backs::take();
        let printed = print_tree(&tree, &FormatterSettings::default()).unwrap();
        assert_eq!(printed.text(), formatted);
        assert_eq!(read_backs::take(), expected, "{text}");
    }
}

fn comment(text: &str, version: JavaVersion) -> DocComment {
    let text = text.replace('§', "\\u");
    Form::Traditional.read(&text, version).unwrap()
}

/// The layout by the rules alone.
fn lay_out(comment: &DocComment, version: JavaVersion, sorts_tags: bool) -> TraditionalLayout {
    match Form::Traditional.lay_out(comment, version, sorts_tags) {
        Some(FilledComment::Traditional(layout)) => layout,
        layout => panic!("{layout:?}"),
    }
}

fn planned(comment: &DocComment, version: JavaVersion) -> Option<FilledComment> {
    plan(comment.source(), comment.range(), version, false)
}

/// The layout is read back at two columns only, so here it is at each.
#[test]
fn a_comment_says_the_same_at_each_column_and_is_laid_out_the_same_again() {
    let mut refused = Vec::new();
    for (text, version) in COMMENTS
        .iter()
        .flat_map(|text| VERSIONS.map(|version| (text, version)))
    {
        let comment = comment(text, version);
        let Some(filled) = planned(&comment, version) else {
            refused.push((*text, version.number()));
            continue;
        };
        let content = content::content(&comment, version, false);
        for column in 0..=TRIED_WIDTH {
            let result = filled.text(comment.source(), column, TRIED_WIDTH);
            let again = Form::Traditional.read(&result, version).unwrap();
            assert_eq!(
                content::content(&again, version, false),
                content,
                "{result}"
            );
            let filled = planned(&again, version).unwrap();
            let again = filled.text(again.source(), column, TRIED_WIDTH);
            assert_eq!(again, result);
        }
    }
    assert_eq!(refused, []);
}

#[test]
fn a_comment_that_cannot_be_laid_out_safely_has_no_plan() {
    for text in [
        // An end tag that text follows, which would come to be in what it ended.
        "/** <p>a</p> b */",
        "/** <ul><li>a</li> b</ul> */",
        "/** <p>a</p><br>b */",
        // An HTML comment that text is right beside.
        "/** a<!-- b --> */",
        "/** <!-- a -->b */",
        // A word that would start a line and be a block tag.
        "/** a<br>@return */",
        "/** <ul>@return</ul> */",
        // What has no end, or no start.
        "/** {@code a */",
        "/** {@link A */",
        "/** <pre>a */",
        "/** <code>a */",
        "/** a</pre> */",
        "/** a</code> */",
        "/** <table>\n * @return a</table> */",
        "/** {@link A <code>b}</code> */",
        "/** <code>{@link A b</code>}</code> */",
        // Elements whose text is no text of the page, or in a place that they cannot be in.
        "/** <script>a  b</script> */",
        "/** <textarea>a  b</textarea> */",
        "/** {@link A <pre>b</pre>} */",
        // Escapes: a space, an `@` and a star.
        "/** a§0020b */",
        "/** a§000db */",
        "/** a§000d§000ab */",
        "/** §0040return */",
        "/** a\n §002a b */",
        "/** @@a */",
        // What is read as something else when a line of it ends elsewhere.
        "/**\n * @see \"a\n */",
        "/**\n * @throws 1 {@snippet a : b}\n */",
        // A snippet has lines of its own, which the value of an attribute cannot have.
        "/**\n * <a x={@snippet :\n * b\n * }>c</a>\n */",
        "/** <a x=b{@snippet : c}>d</a> */",
        // A block tag that is wrong, with more than words in it.
        "/**\n * @throws A: b\n * <pre>\n *   c\n * </pre>\n */",
        "/**\n * @throws A, B\n *\n * <p>c\n */",
        "/**\n * @throws A: b\n *\n * c\n */",
        "/**\n * @see a-b <code>c  d</code>\n */",
        // White space that is taken from the start of a line.
        "/**\n * \u{3000}a\n */",
        "/**\n * a \u{2003}b\n */",
        "/**\n * a\n *\u{B}@deprecated b\n */",
    ] {
        let comment = comment(text, JavaVersion::NEWEST);
        assert_eq!(planned(&comment, JavaVersion::NEWEST), None, "{text}");
    }
    // Before Java 25, no space is put before the slash, and moving the comment can put some there.
    for text in [
        "/** <pre>\n * a\n/b</pre> */",
        "/** <pre>\n * a\n  /b</pre> */",
    ] {
        for (version, is_laid_out) in [(JavaVersion::JAVA_24, false), (JavaVersion::JAVA_25, true)]
        {
            let comment = comment(text, version);
            assert_eq!(planned(&comment, version).is_some(), is_laid_out);
        }
    }
    for text in [
        "/** <pre>\n * a\n * /b</pre> */",
        "/**\n * @throws A: b c\n *     d\n */",
        "/**\n * \u{A0}a \u{A0}b\u{3000}c\n */",
        "/** <code>a\n\u{C}</code>*/",
        "/** <pre>a\n \u{C}  b</pre>*/",
        // Half of a line terminator.
        "/** a §000d\n * b */",
        "/** <pre>\n * a\r§000a * b</pre> */",
    ] {
        for version in VERSIONS {
            let comment = comment(text, version);
            assert!(planned(&comment, version).is_some(), "{text}");
        }
    }
    // White space that some JDKs take from the start of a line, or with which they start a tag.
    for text in [
        "/** a \u{C}@since x */",
        "/** a\u{C}b */",
        "/**\n * @param b\n *\n * \u{2003}@since x\n */",
        "/**\n * @param b \u{2003}@since x\n */",
        "/**\n * a\n * \u{B}@deprecated b\n */",
        "/** a<br>\u{2003}@since x */",
        "/**\r * @throws A: b\r *\r * c\r */",
        "/**\r * @uses } x\r *\r * @@\r */",
        "/** @throws }\n * @@  x */",
        "/** @uses } x\n * @* */",
    ] {
        for version in VERSIONS {
            let comment = comment(text, version);
            assert_eq!(planned(&comment, version), None, "{text}");
        }
    }
    // Before Java 16, the value is an error when a line ends before it in the element.
    let text = "/** <a href=\"b\"\n * id=\"@c\"> z */";
    for (version, is_laid_out) in [(JavaVersion::JAVA_15, false), (JavaVersion::JAVA_16, true)] {
        let comment = comment(text, version);
        assert_eq!(planned(&comment, version).is_some(), is_laid_out);
    }
    // Before Java 21, javac with an annotation processor sees no tag before a tab.
    for text in ["/** @deprecated\ta */", "/**\n * @deprecated\t*\n * a\n */"] {
        for (version, is_laid_out) in [(JavaVersion::JAVA_20, false), (JavaVersion::JAVA_21, true)]
        {
            let comment = comment(text, version);
            assert_eq!(planned(&comment, version).is_some(), is_laid_out);
        }
    }
}

/// Before Java 21, an `@` in a label can end its tag when a line ends between the `{@` and it, also in
/// the middle of a line, so the two stay on one line. javac of JDKs 8 to 20 was run on such forms.
#[test]
fn an_at_sign_in_a_label_stays_on_the_line_of_its_tag() {
    for (text, tag, at_sign) in [
        (
            "/** one two {@link A three @four} five six */",
            "{@link",
            "@four",
        ),
        (
            "/** one two ({@linkplain A @four}) five six */",
            "{@linkplain",
            "@four",
        ),
        (
            "/** one two {@link A @four three @five} six */",
            "{@link",
            "@five",
        ),
        (
            "/** {@return one two {@link A @four} six} */",
            "{@link",
            "@four",
        ),
        (
            "/** one two {@literal a three @four} five */",
            "{@literal",
            "@four",
        ),
        (
            "/**\n * one\n * @param a two {@link A three @four} five\n */",
            "{@link",
            "@four",
        ),
    ] {
        for version in [
            JavaVersion::JAVA_8,
            JavaVersion::JAVA_17,
            JavaVersion::JAVA_20,
        ] {
            let comment = comment(text, version);
            let filled = planned(&comment, version).expect(text);
            for column in 0..=TRIED_WIDTH {
                let result = filled.text(comment.source(), column, TRIED_WIDTH);
                let line = result.lines().find(|line| line.contains(at_sign)).unwrap();
                assert!(line.contains(tag), "{result}");
            }
        }
    }
}

/// A line that starts with the tag would say something else to a reader, and to a later JDK.
#[test]
fn a_comment_with_a_block_tag_inside_a_line_has_no_plan() {
    // JDKs before 21 read a tag right after the name of another.
    for text in [
        "/** @author @jdoe */",
        "/**\n * @return @see \"a  b\"\n */",
        "/**\n * a\n * @param b @Nullable the c\n * @return @NonNull d\n */",
        "/**\n * @return @throws A: b\n */",
    ] {
        for version in VERSIONS {
            for sorts_tags in [false, true] {
                let comment = comment(text, version);
                let plan = plan(comment.source(), comment.range(), version, sorts_tags);
                if version < JavaVersion::JAVA_21 {
                    assert_eq!(plan, None, "{text} at {}", version.number());
                }
            }
        }
    }
    // From Java 21 it is text.
    let comment_of_21 = comment("/** @author   @jdoe */", JavaVersion::JAVA_21);
    assert!(planned(&comment_of_21, JavaVersion::JAVA_21).is_some());
    // All read one after an element that a line ends in.
    for text in [
        "/**\n * a <b\n * id=c>@since 1\n */",
        "/**\n * a <b\n * id=c> @since 1\n */",
    ] {
        for version in VERSIONS {
            let comment = comment(text, version);
            assert_eq!(planned(&comment, version), None, "{text}");
        }
    }
}

#[test]
fn an_end_tag_before_an_html_comment_is_left_out_when_no_text_is_next() {
    for (text, laid_out) in [
        (
            "/** <p>a</p> <!-- b --> */",
            "/**\n * a\n * <!-- b -->\n */",
        ),
        (
            "/** <ul><li>a</li> <!-- b --> <li>c</li></ul> */",
            "/**\n * <ul>\n *   <li>a\n *       <!-- b -->\n *   <li>c\n * </ul>\n */",
        ),
        (
            "/** <p>a</p> <!-- b --> <p>c</p> */",
            "/**\n * a\n * <!-- b -->\n *\n * <p>c\n */",
        ),
    ] {
        let comment = comment(text, JavaVersion::NEWEST);
        let filled = planned(&comment, JavaVersion::NEWEST).unwrap();
        assert_eq!(filled.text(comment.source(), 0, 100), laid_out);
    }
    // The comment between the two ends nothing, so the text would come to be in what the tag ended.
    for text in [
        "/** <p>a</p> <!-- b --> c */",
        "/** <p>a</p>\n * <!-- b -->\n *\n * <!-- c -->\n *\n * d */",
        "/** <p>a</p> <!-- b --><br>c */",
        "/** <dl><dt>a</dt> <!-- b --> c</dl> */",
        "/** <ul><li>a</li> <!-- b --> c</ul> */",
    ] {
        let comment = comment(text, JavaVersion::NEWEST);
        assert_eq!(planned(&comment, JavaVersion::NEWEST), None, "{text}");
    }
    // The text that a layout is read back as has the end tag too.
    let [with, without] =
        ["/** <p>a</p> <!-- b --> c */", "/** <p>a <!-- b --> c */"].map(|text| {
            content::content(
                &comment(text, JavaVersion::NEWEST),
                JavaVersion::NEWEST,
                false,
            )
        });
    assert_ne!(with, without);
}

/// Each level goes further in than the one around it, and past the limit no text would have room.
#[test]
fn a_comment_whose_text_would_be_too_far_in_has_no_plan() {
    let nested = |start: &str, count| format!("/** {}a b */", start.repeat(count));
    let wide = |width| format!("/** <ul><li id=\"{}\">a b</ul> */", "c".repeat(width));
    for (text, is_laid_out) in [
        (nested("<ul><li>", 8), true),
        (nested("<ul><li>", 9), false),
        (nested("<dl><dd>", 8), true),
        (nested("<dl><dd>", 9), false),
        (nested("<ul>", 24), true),
        (nested("<ul>", 25), false),
        // One list after another, and items that are in none.
        (nested("<ul><li>c</ul>", 100), true),
        (nested("<li>", 100), true),
        // The text of an item goes past its tag, which `<li id="` and `">` start and end.
        (wide(36), true),
        (wide(37), false),
    ] {
        for version in VERSIONS {
            let comment = comment(&text, version);
            assert_eq!(planned(&comment, version).is_some(), is_laid_out, "{text}");
        }
    }
}

/// What is between two items is in neither, and without the end tag it would be in the first.
#[test]
fn a_comment_with_a_block_after_the_end_of_an_item_has_no_plan() {
    let reads = |text: &str| comment(text, JavaVersion::NEWEST);
    for (with, without) in [
        (
            "<ul><li>a</li> <ul><li>b</li></ul> <li>c</li></ul>",
            "<ul><li>a <ul><li>b</li></ul> <li>c</li></ul>",
        ),
        (
            "<ul><li>a</li> <!-- b --> <ul><li>c</ul></ul>",
            "<ul><li>a <!-- b --> <ul><li>c</ul></ul>",
        ),
        (
            "<ul><li>a</li></p><ul><li>b</ul></ul>",
            "<ul><li>a<ul><li>b</ul></ul>",
        ),
        ("<ul><li>a</li>\n *\n * b</ul>", "<ul><li>a\n *\n * b</ul>"),
        ("<ul><li>a</li><p>b</ul>", "<ul><li>a<p>b</ul>"),
        (
            "<ul><li>a</li><pre>b</pre></ul>",
            "<ul><li>a<pre>b</pre></ul>",
        ),
        (
            "<ul><li>a<ul><li>b</ul></li>c</ul>",
            "<ul><li>a<ul><li>b</ul>c</ul>",
        ),
        (
            "<dl><dt>a</dt><blockquote>b</blockquote></dl>",
            "<dl><dt>a<blockquote>b</blockquote></dl>",
        ),
        ("<dl><dd>a</dd><h2>b</h2></dl>", "<dl><dd>a<h2>b</h2></dl>"),
        (
            "<ul><li>a</li>{@snippet :\n * b}</ul>",
            "<ul><li>a{@snippet :\n * b}</ul>",
        ),
    ] {
        let [with, without] = [with, without].map(|text| reads(&format!("/** {text} */")));
        assert_eq!(planned(&with, JavaVersion::NEWEST), None, "{with:?}");
        assert!(planned(&without, JavaVersion::NEWEST).is_some());
        let [with, without] =
            [with, without].map(|comment| content::content(&comment, JavaVersion::NEWEST, false));
        assert_ne!(with, without);
    }
    // Nothing is in what the tag ended, and a list ends a paragraph too.
    for text in [
        "/** <ul><li>a</li><li>b</li></ul>c */",
        "/** <dl><dt>a</dt><dd>b</dd></dl>\n * @return c */",
        "/** <ul><li>a<p>b</p></li></ul> */",
        "/** <p>a</p><ul><li>b</li></ul> */",
        "/** <p>a</p><pre>b</pre> */",
    ] {
        assert!(
            planned(&reads(text), JavaVersion::NEWEST).is_some(),
            "{text}"
        );
    }
}

/// JDK 21 and 22 were seen to read an escape anywhere in a tag once a line has ended in it.
#[test]
fn a_comment_with_a_possible_escape_in_an_inline_tag_has_no_plan_at_java_21_and_22() {
    for text in [
        "/**\n * {@summary\n * a @@}\n */",
        "/** {@link A b @@} */",
        "/** {@linkplain A b@@c} */",
        "/** {@link A b @*} */",
        "/** {@index a b @@} */",
    ] {
        for (version, is_laid_out) in [
            (JavaVersion::JAVA_21, false),
            (JavaVersion::JAVA_22, false),
            (JavaVersion::JAVA_23, true),
            (JavaVersion::NEWEST, true),
        ] {
            let comment = comment(text, version);
            let is_planned = planned(&comment, version).is_some();
            assert_eq!(is_planned, is_laid_out, "{text} at {}", version.number());
        }
    }
    // It is none in code, nor outside of a tag.
    let text = "/** a @@ {@code b @@} <code>{@link A b @@}</code> */";
    let comment = comment(text, JavaVersion::JAVA_21);
    assert!(planned(&comment, JavaVersion::JAVA_21).is_some());
}

/// What a rule that is wrong would give is not used.
#[test]
fn a_layout_that_says_something_else_does_not_read_back() {
    let version = JavaVersion::NEWEST;
    let reads_back_after = |text: &str, change: &dyn Fn(&mut TraditionalLayout)| {
        let comment = comment(text, version);
        let mut filled = lay_out(&comment, version, false);
        change(&mut filled);
        let filled = FilledComment::Traditional(filled);
        Form::Traditional.reads_back(&comment, &filled, version, false)
    };
    let text = "/**\n * a @return b <br>c\n *\n * d-e {@code f  g} h\n */";
    assert!(reads_back_after(text, &|_| {}));
    let words = lay_out(&comment(text, version), version, false);
    for (at, paragraph) in words.paragraphs.iter().enumerate() {
        for index in 0..paragraph.words.len() {
            let is_kept = reads_back_after(text, &|filled| {
                filled.paragraphs[at].words.remove(index);
            });
            assert!(!is_kept, "without word {index} of paragraph {at}");
            let is_kept = reads_back_after(text, &|filled| {
                let word = filled.paragraphs[at].words[index].clone();
                filled.paragraphs[at].words.insert(index, word);
            });
            assert!(!is_kept, "with word {index} of paragraph {at} twice");
        }
    }
    // A line that starts with the word, and two words that are one.
    for glue in [Glue::Space, Glue::Tight] {
        assert!(!reads_back_after(text, &|filled| {
            filled.paragraphs[0].words[1].glue = glue;
        }));
    }
    assert!(!reads_back_after(text, &|filled| {
        filled.paragraphs.swap(0, 1);
    }));
    assert!(!reads_back_after(
        "/**\n * a\n * @return b\n */",
        &|filled| {
            let tag = filled.paragraphs.pop().unwrap();
            filled.paragraphs[0].words.extend(tag.words);
        }
    ));
    // The indent of preformatted text.
    let text = "/**\n * a\n * <pre>\n *   b\n * </pre>\n */";
    assert!(reads_back_after(text, &|_| {}));
    assert!(!reads_back_after(text, &|filled| {
        let WordText::Source(lines) = &mut filled.paragraphs[1].words[0].text else {
            panic!("no text of the comment");
        };
        lines[1].start += 1;
    }));
}

#[test]
fn a_mark_that_javac_reads_is_counted_as_it_reads_it() {
    for (text, count) in [
        ("/** @deprecated */", 1),
        ("/**@deprecated*/", 1),
        (
            "/**\n@deprecated\n * @deprecated a\n ** \t@deprecated\tb\n */",
            3,
        ),
        ("/** {@code\n * @deprecated } */", 1),
        ("/** §0040deprecated */", 1),
        (
            "/** a @deprecated\n * @deprecated.\n * @Deprecated\n * * @deprecated */",
            0,
        ),
    ] {
        let comment = comment(text, JavaVersion::NEWEST);
        let content = content::content(&comment, JavaVersion::NEWEST, false);
        assert!(
            content.ends_with(&format!("\0{count}")),
            "{text}: {content}"
        );
    }
}

/// Each tag is written with its number in the comment.
#[test]
fn the_block_tags_of_the_four_kinds_are_put_together_in_their_order() {
    for (tags, sorted) in [
        ("@deprecated @throws @return @param", "4 3 2 1"),
        ("@param @return @throws @deprecated", "1 2 3 4"),
        // Tags of one kind keep their order, and `@exception` is of the kind of `@throws`.
        ("@throws @param @exception @param @throws", "2 4 1 3 5"),
        // They go where the first of them stood, and any other tag after that one follows them.
        ("@see @return @since @param @unknown", "1 4 2 3 5"),
        ("@Param @throws @paramx @param @returns", "1 4 2 3 5"),
        ("@since @see @author", "1 2 3"),
        ("@param @see @param @since @author", "1 3 2 4 5"),
    ] {
        let tags = tags.split(' ').zip(1..);
        let lines: Vec<String> = tags
            .map(|(tag, at)| format!(" * {tag} A{at} <ul><li>b</ul>"))
            .collect();
        let text = format!("/**\n * a\n *\n{}\n */", lines.join("\n"));
        for version in VERSIONS {
            let comment = comment(&text, version);
            let filled = plan(comment.source(), comment.range(), version, true).unwrap();
            let result = filled.text(comment.source(), 0, 100);
            let order: Vec<&str> = result
                .lines()
                .filter_map(|line| line.strip_prefix(" * @")?.split_once(" A"))
                .map(|(_, at)| at)
                .collect();
            assert_eq!(order.join(" "), sorted, "{result}");
        }
    }
}

#[test]
fn a_layout_with_the_tags_in_another_order_does_not_read_back() {
    let version = JavaVersion::NEWEST;
    let comment = comment(
        "/**\n * @return a\n * @param b c\n * @param d e\n */",
        version,
    );
    let reads_back = |layout: &TraditionalLayout, sorts_tags| {
        let filled = FilledComment::Traditional(layout.clone());
        Form::Traditional.reads_back(&comment, &filled, version, sorts_tags)
    };
    let mut sorted = lay_out(&comment, version, true);
    let written = lay_out(&comment, version, false);
    assert!(reads_back(&sorted, true));
    assert!(!reads_back(&sorted, false));
    assert!(!reads_back(&written, true));
    sorted.paragraphs.swap(0, 1);
    assert!(!reads_back(&sorted, true));
}
