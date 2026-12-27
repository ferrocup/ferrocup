//! What the fuzz targets of Ferrocup share.
//!
//! A target is `fuzz_targets/<name>.rs`, with a `[[bin]]` of the same name in `Cargo.toml` that has
//! `test`, `doc` and `bench` off.

use std::fmt::Write as _;

use ferrocup_java_doc::{DocComment, NESTING_LIMIT, NodeKind, check};
use ferrocup_java_version::JavaVersion;

/// The Java version that a byte of a fuzz target's input picks.
///
/// Every byte picks one, and the versions share the bytes as evenly as they can. The lowest seven
/// bits are enough to reach every version, so a target may use the highest for a choice of its own.
pub fn java_version(byte: u8) -> JavaVersion {
    let index = usize::from(byte) % JavaVersion::all().len();
    JavaVersion::all().nth(index).unwrap_or(JavaVersion::NEWEST)
}

/// Pieces of Java that a token starts with, goes on with or ends with, one for each value of the
/// lowest seven bits of a byte.
const FRAGMENTS: [&str; 128] = [
    // Whitespace, line terminators, and characters that start no token.
    " ",
    "\t",
    "\u{C}",
    "\n",
    "\r",
    "\r\n",
    "\u{1A}",
    "\0",
    "#",
    "`",
    "\u{A0}",
    "\u{FEFF}",
    // Comments.
    "/",
    "//",
    "///",
    "/*",
    "/**",
    "*/",
    "*",
    "@",
    "{@code ",
    "TODO",
    // The parts of a literal and of an escape.
    "'",
    "\"",
    "\"\"\"",
    "\"\"\"\n",
    "\\",
    "\\\\",
    "\\'",
    "\\\"",
    "\\n",
    "\\s",
    "\\0",
    "\\377",
    "\\\n",
    "\\u",
    "\\u00",
    concat!("\\", "uu0041"),
    concat!("\\", "ud835"),
    concat!("\\", "udc00"),
    "u",
    "0027",
    "000a",
    // The parts of a number.
    "0",
    "1",
    "7",
    "9",
    "00",
    "0x",
    "0X",
    "0b",
    "0B",
    "_",
    "e",
    "E",
    "p",
    "P",
    "e-",
    "p+",
    "f",
    "F",
    "d",
    "D",
    "l",
    "L",
    "2147483648",
    "0x1.8p1",
    // Names, and characters that go on with one.
    "a",
    "$",
    "é",
    "中",
    "𝐀",
    "\u{301}",
    "\u{AD}",
    "\u{200B}",
    "\u{88F}",
    "😀",
    // Reserved words, and words that are keywords in some places.
    "class",
    "int",
    "new",
    "if",
    "else",
    "for",
    "switch",
    "case",
    "instanceof",
    "return",
    "static",
    "true",
    "false",
    "null",
    "record",
    "sealed",
    "non-sealed",
    "yield",
    "var",
    "when",
    // Separators and operators.
    "(",
    ")",
    "{",
    "}",
    "[",
    "]",
    ";",
    ",",
    ".",
    "...",
    "::",
    "->",
    "=",
    ">",
    "<",
    "!",
    "~",
    "?",
    ":",
    "+",
    "-",
    "&",
    "|",
    "^",
    "%",
    "==",
    ">>>=",
    "<<=",
    "++",
    "&&",
    "||",
];

/// The text that a fuzz target's input makes when each byte of it picks a piece of Java.
///
/// The highest bit of a byte says whether the piece is written as Unicode escapes.
pub fn java_text(bytes: &[u8]) -> String {
    let mut text = String::new();
    for &byte in bytes {
        let fragment = FRAGMENTS.get(usize::from(byte & 0x7F)).unwrap_or(&"");
        if byte < 0x80 {
            text.push_str(fragment);
        } else {
            for unit in fragment.encode_utf16() {
                let _ = write!(text, "\\u{unit:04x}");
            }
        }
    }
    text
}

/// Words and signs that the parser reads, one for each value of the lowest six bits of a byte.
const WORDS: [&str; 64] = [
    "package",
    "import",
    "static",
    "module",
    "a",
    "B",
    "record",
    "_",
    ".",
    ";",
    ",",
    "*",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "<",
    ">",
    ">=",
    "?",
    ":",
    "@",
    "=",
    "+",
    "-",
    "->",
    "::",
    "...",
    "class",
    "interface",
    "enum",
    "public",
    "extends",
    "new",
    "if",
    "else",
    "0",
    "'a'",
    "\"a\"",
    "\"\"\"\na\"\"\"",
    "/*a*/",
    "//a\n",
    "#",
    "this",
    "super",
    "int",
    "void",
    "switch",
    "case",
    "default",
    "yield",
    "var",
    "instanceof",
    "&",
    "++",
    "&&",
    "+=",
    "final",
    "for",
    "while",
    "try",
    "when",
];

/// What a byte can put after its word.
const AFTER_WORDS: [&str; 8] = [
    "\n",
    "/**a*/",
    "///a\n///b\n",
    "//a\n",
    "/*a*/",
    "/*a\n*/",
    "//a\\u000a",
    "\r\n\r\n",
];

/// How many pairs of brackets a byte that asks for deep code makes. The target checks that it is past
/// the parser's limit on nesting.
pub const DEEP: usize = 1_100;

/// The Java that a fuzz target's input makes when each byte of it picks a word or a sign.
///
/// The highest bit of a byte leaves out the space after it. The next one puts a line terminator or a
/// comment after a word, picked by the three lowest bits. With a word that is an opening bracket, it
/// asks for [`DEEP`] pairs of that bracket around what the next byte picks. Only the first four such
/// bytes count, so that a text stays short enough to be parsed often.
pub fn java_words(bytes: &[u8]) -> String {
    let mut text = String::new();
    let mut closers = Vec::new();
    let mut deep = 0;
    for &byte in bytes {
        let word = WORDS.get(usize::from(byte & 0x3F)).unwrap_or(&"");
        let closer = match *word {
            "(" => ")",
            "[" => "]",
            "{" => "}",
            _ => "",
        };
        if byte & 0x40 != 0 && !closer.is_empty() && deep < 4 {
            deep += 1;
            text.push_str(&word.repeat(DEEP));
            closers.push(closer);
            continue;
        }
        text.push_str(word);
        if byte & 0x40 != 0 && closer.is_empty() {
            text.push_str(AFTER_WORDS.get(usize::from(byte & 7)).unwrap_or(&""));
        }
        while let Some(closer) = closers.pop() {
            text.push_str(&closer.repeat(DEEP));
        }
        if byte < 0x80 {
            text.push(' ');
        }
    }
    text
}

/// What a documentation comment is made of, one for each value of the lowest seven bits of a byte. A
/// `%` is the backslash of a Unicode escape.
const DOC_PARTS: [&str; 128] = [
    "{@code ",
    "{@literal ",
    "{@link ",
    "{@link A",
    "{@linkplain A#b ",
    "{@value ",
    "{@value #a",
    "{@index ",
    "{@index \"a b\" ",
    "{@summary ",
    "{@return ",
    "{@snippet ",
    "{@snippet a=b :\n",
    "{@systemProperty ",
    "{@inheritDoc ",
    "{@inheritDoc",
    "{@docRoot",
    "{@foo ",
    "{@",
    "{@@",
    "{",
    "}",
    "} ",
    "@",
    "@@",
    "@*",
    "@/",
    "@param ",
    "@param <T>",
    "@see ",
    "@see A",
    "@see \"a",
    "@see <",
    "@throws ",
    "@exception A",
    "@since",
    "@return",
    "@serialField ",
    "@spec ",
    "@provides ",
    "@uses ",
    "@hidden",
    "@code",
    "@foo ",
    "@deprecated",
    "\n@",
    "\n * @",
    "\n",
    "\r",
    "\r\n",
    "\n * ",
    "\n *",
    "\n ",
    " ",
    "  ",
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
    "0",
    "_",
    "-",
    "$",
    "int",
    "class",
    "record",
    "var",
    "A",
    "A#b(int, C d)",
    "A<",
    "<?",
    "(",
    ")",
    "[]",
    "...",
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
    "&#x1",
    ";&",
    "<",
    ">",
    "/>",
    "</",
    "<b>",
    "</b>",
    "<p",
    "<a b=\"",
    "<a b='",
    "<a b=",
    "<a b=\"{@return ",
    "<!--",
    "--",
    "-->",
    "<!",
    "<![CDATA[",
    "]]>",
    "<!doctype ",
    "<!DOCTYPE",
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
    "%",
    "extends ",
];

/// The inside of a documentation comment that a fuzz target's input makes when each byte of it picks a
/// part. A byte with its highest bit set picks the part and a line terminator.
pub fn doc_text(bytes: &[u8]) -> String {
    let mut text = String::new();
    for &byte in bytes {
        let part = DOC_PARTS.get(usize::from(byte & 0x7F)).unwrap_or(&"");
        text.push_str(&part.replace('%', "\\"));
        if byte >= 0x80 {
            text.push_str("\n * ");
        }
    }
    text
}

/// What the lines of a Markdown documentation comment are made of, one for each value of the lowest six
/// bits of a byte.
const MARKDOWN_PARTS: [&str; 64] = [
    "`",
    "``",
    "```",
    "````",
    "~~~",
    "~~~~",
    "-",
    "- ",
    "-  ",
    "* ",
    "+ ",
    "1. ",
    "12) ",
    "0123456789. ",
    ">",
    "> ",
    ">>",
    "#",
    "# ",
    "#######",
    "=",
    "===",
    "---",
    "***",
    "_ _ _",
    "\\",
    "\\\\",
    " ",
    "  ",
    "    ",
    "\t",
    "      ",
    "a",
    "b.",
    "é",
    "\u{2003}",
    "*",
    "_",
    "**",
    "~",
    "~~",
    "[",
    "]",
    "](",
    ")",
    "![",
    "[a]: b",
    "| a | b |",
    "|---|",
    "|",
    "<b>",
    "<!--",
    "http://a.b",
    "&amp;",
    "}",
    "{@code a}",
    "{@link A ",
    "{@return ",
    "{@snippet :",
    "{@",
    "@",
    "@@",
    "@param a",
    "@foo",
];

/// The lines of a Markdown documentation comment that a fuzz target's input makes. A byte picks one of
/// Markdown's parts, and with its second highest bit set a line terminator too. A byte with its highest
/// bit set picks what [`doc_text`] has for the rest of it.
pub fn markdown_text(bytes: &[u8]) -> String {
    let mut text = String::new();
    for &byte in bytes {
        if byte >= 0x80 {
            text.push_str(&doc_text(&[byte & 0x7F]));
            continue;
        }
        text.push_str(MARKDOWN_PARTS.get(usize::from(byte & 0x3F)).unwrap_or(&""));
        if byte >= 0x40 {
            text.push('\n');
        }
    }
    text
}

/// Checks what each parser of documentation comments promises, on the tree of a comment and on a second
/// tree of the same one.
///
/// # Panics
///
/// Stops when the pieces are not the comment, a piece is empty or cuts anything, nodes do not nest or
/// nest deeper than the limit, a problem is empty, outside the comment or out of order, or the two
/// trees are not the same.
pub fn check_comment(comment: &DocComment, again: &DocComment) {
    assert_eq!(check(comment), Ok(()));
    assert!(
        comment
            .problems()
            .is_sorted_by_key(|problem| problem.range.start())
    );
    for node in comment.nodes() {
        let around = std::iter::successors(Some(node), |node| node.parent());
        let tags = around.filter(|node| node.kind() == NodeKind::InlineTag);
        assert!(tags.count() <= NESTING_LIMIT);
    }
    assert_eq!(comment.problems(), again.problems());
    let nodes = comment.nodes().map(|node| (node.kind(), node.range()));
    assert!(nodes.eq(again.nodes().map(|node| (node.kind(), node.range()))));
    let pieces = comment.pieces().map(|piece| (piece.kind(), piece.range()));
    assert!(pieces.eq(again.pieces().map(|piece| (piece.kind(), piece.range()))));
}

#[cfg(test)]
mod tests {
    use super::{DEEP, doc_text, java_text, java_version, java_words, markdown_text};
    use ferrocup_java_version::JavaVersion;

    #[test]
    fn seven_bits_reach_every_version() {
        for version in JavaVersion::all() {
            assert!((0..0x80).any(|byte| java_version(byte) == version));
        }
    }

    #[test]
    fn every_byte_picks_a_version() {
        assert_eq!(java_version(0), JavaVersion::OLDEST);
        assert_eq!(java_version(19), JavaVersion::NEWEST);
        assert_eq!(java_version(20), JavaVersion::OLDEST);
        assert_eq!(java_version(u8::MAX), JavaVersion::JAVA_23);
    }

    #[test]
    fn a_byte_is_a_piece_of_java_and_its_highest_bit_writes_it_as_escapes() {
        assert_eq!(java_text(&[]), "");
        assert_eq!(java_text(&[12, 0, 12]), "/ /");
        assert_eq!(java_text(&[0x8C]), ["\\", "u002f"].concat());
        assert_eq!(java_text(&[0x7F]), "||");
    }

    #[test]
    fn a_byte_is_a_word_of_java_and_may_ask_for_deep_brackets() {
        assert_eq!(java_words(&[]), "");
        assert_eq!(java_words(&[1, 0x84, 0x88, 5, 9]), "import a.B ; ");
        assert_eq!(java_words(&[0x49, 0xC9, 0x44]), ";/**a*/ ;/**a*/a/*a*/ ");
        let deep = java_words(&[0x4C, 0x4E, 4]);
        let [round, square] = ["(", "["].map(|bracket| bracket.repeat(DEEP));
        let [square_end, round_end] = ["]", ")"].map(|bracket| bracket.repeat(DEEP));
        assert_eq!(deep, format!("{round}{square}a{square_end}{round_end} "));
        assert_eq!(java_words(&[0x4C; 8]).matches('(').count(), 4 * DEEP + 4);
    }

    #[test]
    fn a_byte_is_a_part_of_a_documentation_comment_and_may_end_its_line() {
        assert_eq!(doc_text(&[]), "");
        assert_eq!(doc_text(&[0, 60, 0x95]), "{@code a}\n * ");
        assert_eq!(doc_text(&[126]), "\\");
    }

    #[test]
    fn a_byte_is_a_part_of_markdown_or_of_any_documentation_comment() {
        assert_eq!(markdown_text(&[]), "");
        assert_eq!(markdown_text(&[7, 0x60, 0x80, 32]), "- a\n{@code a");
    }
}
