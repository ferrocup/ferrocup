//! The characters of a name, at each Java version (JLS 3.8).

use std::borrow::Cow;

use ferrocup_java_version::JavaVersion;

use crate::generated::identifier_tables::{COLUMNS, FIRST_VERSION, RANGES, ROWS};
use crate::units::{Cursor, UnitValue};

// A Java version without a column would read every name that is not ASCII as no name.
const _: () = assert!(
    FIRST_VERSION == JavaVersion::OLDEST.number()
        && COLUMNS == (JavaVersion::NEWEST.number() - FIRST_VERSION + 1) as usize,
    "the table of identifier characters must have a column for every Java version: add the new one \
     to tools/stable/unicode/versions.txt, and run `just generate`"
);

/// What a character may be in a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CharacterClass {
    /// It is in no name.
    None,
    /// It may start a name, and go on with one.
    Start,
    /// It may go on with a name.
    Part,
    /// It may go on with a name, as a character that `Character.isIdentifierIgnorable` names.
    Ignorable,
}

/// The classes of the ASCII characters, which are the same at every version. Nearly every character
/// of a Java file is one, so the table is not searched for them.
#[expect(
    clippy::indexing_slicing,
    reason = "the compiler works the array out, so an index outside it fails the build"
)]
const ASCII: [CharacterClass; 128] = {
    let mut classes = [CharacterClass::None; 128];
    let mut byte: u8 = 0;
    while byte < 128 {
        classes[byte as usize] = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'$' | b'_' => CharacterClass::Start,
            b'0'..=b'9' => CharacterClass::Part,
            0x00..=0x08 | 0x0E..=0x1B | 0x7F => CharacterClass::Ignorable,
            _ => CharacterClass::None,
        };
        byte += 1;
    }
    classes
};

/// What `character` may be in a name of Java `version`.
pub(crate) fn class(character: char, version: JavaVersion) -> CharacterClass {
    ASCII
        .get(character as usize)
        .copied()
        .unwrap_or_else(|| class_from_table(character, version))
}

fn class_from_table(character: char, version: JavaVersion) -> CharacterClass {
    let code_point = u32::from(character);
    let index = RANGES.partition_point(|&(_, last, _)| last < code_point);
    let column = usize::from(version.number() - FIRST_VERSION);
    RANGES
        .get(index)
        .filter(|&&(first, _, _)| first <= code_point)
        .and_then(|&(_, _, row)| ROWS.get(usize::from(row)))
        .and_then(|row| row.get(column))
        .copied()
        .unwrap_or(CharacterClass::None)
}

/// Whether a name of Java `version` may start with `character`: whether it is a Java letter (JLS 3.8).
///
/// A reserved word may start with it too.
pub fn starts_name(character: char, version: JavaVersion) -> bool {
    class(character, version) == CharacterClass::Start
}

/// Whether a name of Java `version` may go on with `character`: whether it is a Java letter or digit
/// (JLS 3.8).
///
/// That is so for a character that a name ignores, which [`name_text`] leaves out.
pub fn continues_name(character: char, version: JavaVersion) -> bool {
    class(character, version) != CharacterClass::None
}

/// The text of a name for comparing, as Java `version` reads it: Unicode escapes are translated,
/// and the characters that a name ignores are left out.
///
/// javac ignores such a character only when it is in the Basic Multilingual Plane, though
/// `Character.isIdentifierIgnorable`, by which JLS 3.8 defines a name, has more.
///
/// `written` is the text of an [`Identifier`](crate::TokenKind::Identifier) token. Two names are
/// the same name when this gives the same text for both.
pub fn name_text(written: &str, version: JavaVersion) -> Cow<'_, str> {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$');
    if written.bytes().all(is_plain) {
        return Cow::Borrowed(written);
    }
    let mut text = String::with_capacity(written.len());
    let mut cursor = Cursor::new(written);
    while let Some(unit) = cursor.bump() {
        // No name holds a surrogate with no partner.
        if let UnitValue::Character(character) = unit.value
            && !(character <= '\u{FFFF}' && class(character, version) == CharacterClass::Ignorable)
        {
            text.push(character);
        }
    }
    Cow::Owned(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use CharacterClass::{Ignorable, None, Part, Start};

    /// The class of a character at each version, as the versions where it changes.
    fn changes(character: char) -> Vec<(u8, CharacterClass)> {
        let mut changes: Vec<_> = JavaVersion::all()
            .map(|version| (version.number(), class(character, version)))
            .collect();
        changes.dedup_by_key(|&mut (_, class)| class);
        changes
    }

    #[test]
    fn the_ranges_are_sorted_and_apart_and_each_has_a_row() {
        assert!(RANGES.iter().all(|&(first, last, _)| first <= last));
        assert!(RANGES.is_sorted_by(|before, after| before.1 < after.0));
        for &(_, last, row) in RANGES {
            assert!(last <= u32::from(char::MAX));
            assert!(ROWS[usize::from(row)].iter().any(|&class| class != None));
        }
    }

    #[test]
    fn the_ascii_classes_are_those_of_the_table_at_every_version() {
        for version in JavaVersion::all() {
            for character in '\0'..='\x7F' {
                let from_table = class_from_table(character, version);
                assert_eq!(class(character, version), from_table, "{character:?}");
            }
        }
    }

    #[test]
    fn a_letter_a_currency_symbol_and_a_connector_start_a_name() {
        for character in ['a', '$', '_', 'é', '€', '‿', '中', 'Ⅷ', '𝐀'] {
            assert_eq!(changes(character), [(8, Start)], "{character:?}");
        }
    }

    #[test]
    fn a_digit_and_a_mark_go_on_with_a_name() {
        for character in ['0', '٣', '\u{301}', '\u{903}'] {
            assert_eq!(changes(character), [(8, Part)], "{character:?}");
        }
    }

    #[test]
    fn a_control_character_that_is_no_white_space_and_a_format_character_are_ignorable() {
        let ignorable = [
            '\0', '\u{8}', '\u{E}', '\u{1B}', '\u{7F}', '\u{9F}', '\u{AD}', '\u{200B}', '\u{FEFF}',
        ];
        for character in ignorable {
            assert_eq!(changes(character), [(8, Ignorable)], "{character:?}");
        }
    }

    #[test]
    fn everything_else_is_in_no_name() {
        let others = [
            ' ',
            '\t',
            '\n',
            '\u{C}',
            '\r',
            '\u{1C}',
            '\\',
            '-',
            '`',
            '\u{A0}',
            '\u{2028}',
            '¼',
            '\u{20DD}',
            '😀',
            '\u{FFFD}',
            '\u{10FFFF}',
        ];
        for character in others {
            assert_eq!(changes(character), [(8, None)], "{character:?}");
        }
    }

    #[test]
    fn a_character_changes_its_class_with_the_unicode_version_of_java() {
        // Added in Unicode 7.0, 10.0 and 17.0.
        assert_eq!(changes('\u{8A1}'), [(8, None), (9, Start)]);
        assert_eq!(changes('\u{20BF}'), [(8, None), (11, Start)]);
        assert_eq!(changes('\u{88F}'), [(8, None), (26, Start)]);
        // A space until Unicode 6.3 made it a format character.
        assert_eq!(changes('\u{180E}'), [(8, None), (9, Ignorable)]);
        // A letter until Unicode 9.0 made it a mark, and a mark until 8.0 made it a letter.
        assert_eq!(changes('\u{1885}'), [(8, Start), (11, Part)]);
        assert_eq!(changes('\u{19B0}'), [(8, Part), (9, Start)]);
    }

    #[test]
    fn a_name_starts_with_a_letter_and_goes_on_with_a_digit_a_mark_or_what_it_ignores() {
        for (character, starts, continues) in [
            ('a', true, true),
            ('€', true, true),
            ('𝒳', true, true),
            ('1', false, true),
            ('\u{301}', false, true),
            ('\u{200B}', false, true),
            ('²', false, false),
            (' ', false, false),
        ] {
            for version in JavaVersion::all() {
                assert_eq!(starts_name(character, version), starts, "{character:?}");
                let goes_on = continues_name(character, version);
                assert_eq!(goes_on, continues, "{character:?}");
            }
        }
        assert!(!starts_name('\u{8A1}', JavaVersion::JAVA_8));
        assert!(starts_name('\u{8A1}', JavaVersion::JAVA_9));
    }

    /// `just identifiers` runs the JDKs, whose answers `IdentifierCharacters.java` prints.
    #[test]
    #[ignore = "needs what the JDK of every version says: run `just identifiers`"]
    #[expect(
        clippy::disallowed_methods,
        clippy::print_stdout,
        reason = "the check reads what the JDKs printed, and says how much it compared"
    )]
    fn the_table_is_what_the_jdk_of_each_version_says() {
        let folder = std::env::var("FERROCUP_IDENTIFIERS").expect("the folder of the answers");
        for version in JavaVersion::all() {
            let file = std::path::Path::new(&folder).join(format!("{version}.txt"));
            let answers = std::fs::read_to_string(file).expect("the answers of a version");
            let mut lines = answers.lines();
            assert!(lines.next().expect("the JDK").starts_with("J "));
            assert_eq!(lines.next(), Some(format!("V {version}").as_str()));
            let mut next = 0;
            for line in lines {
                let [first, last, answer] = line.split(' ').collect::<Vec<_>>()[..] else {
                    panic!("no run of characters: {line}")
                };
                let [first, last] =
                    [first, last].map(|number| u32::from_str_radix(number, 16).expect(line));
                assert_eq!(first, next, "Java {version}: {line}");
                // The three digits are: may start a name, may be in one, is ignorable in one.
                let expected = match answer.as_bytes() {
                    [b'1', b'1', b'0'] => CharacterClass::Start,
                    [b'0', b'1', b'1'] => CharacterClass::Ignorable,
                    [b'0', b'1', b'0'] => CharacterClass::Part,
                    [b'0', b'0', b'0'] => CharacterClass::None,
                    _ => panic!("the answers of a JDK do not go together: {line}"),
                };
                for code_point in first..=last {
                    let Some(character) = char::from_u32(code_point) else {
                        // A surrogate is no character, and the lexer has no class for it.
                        assert_eq!(expected, CharacterClass::None, "{line}");
                        continue;
                    };
                    assert_eq!(
                        class(character, version),
                        expected,
                        "U+{code_point:04X} at Java {version}"
                    );
                }
                next = last + 1;
            }
            assert_eq!(next, u32::from(char::MAX) + 1, "Java {version}");
            println!("Java {version}: {next} code points agree");
        }
    }
}
