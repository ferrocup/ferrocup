//! What the fuzz targets of Ferrocup share.
//!
//! A target is `fuzz_targets/<name>.rs`, with a `[[bin]]` of the same name in `Cargo.toml` that has
//! `test`, `doc` and `bench` off.

use std::fmt::Write as _;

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

#[cfg(test)]
mod tests {
    use super::{java_text, java_version};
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
}
