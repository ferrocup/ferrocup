//! Breaks a file by one token, so that the two parsers are also compared on what is not valid.

use ferrocup_java_lexer::{TokenKind, lex};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

/// The text with one token removed, repeated or swapped with the next. The path and the version pick
/// the token and the change, so the same two give the same text on every platform. A text without a
/// token gives nothing.
///
/// A space stands on each side of a token that is moved, so that it is joined with nothing. The space
/// alone changes nothing but a `>>`, which is two tokens of the lexer and one of javac's.
pub(crate) fn broken(path: &str, text: &SourceText, version: JavaVersion) -> Option<String> {
    let lexed = lex(text, version);
    let tokens: Vec<_> = lexed
        .tokens
        .iter()
        .filter(|token| !is_skipped(token.kind))
        .map(|token| token.range.to_usize())
        .collect();
    let count = u64::try_from(tokens.len()).expect("a count of tokens");
    let hash = fnv1a(format!("{path}\0{}", version.number()).as_bytes());
    let picked = usize::try_from(hash.checked_rem(count)?).expect("a place in the list");
    let text = text.as_str();
    let token = tokens[picked].clone();
    let written = &text[token.clone()];
    let (changed, new) = match (hash / count % 3, tokens.get(picked + 1)) {
        (0, _) => (token, " ".to_owned()),
        (1, Some(next)) if text[next.clone()] != *written => {
            let between = &text[token.end..next.start];
            let new = format!(" {} {between} {written} ", &text[next.clone()]);
            (token.start..next.end, new)
        }
        // To swap a token with one like it would break nothing, and the last one has no next one.
        _ => (token, format!(" {written} {written} ")),
    };
    Some([&text[..changed.start], &new, &text[changed.end..]].concat())
}

fn is_skipped(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Whitespace
            | TokenKind::LineTerminator
            | TokenKind::LineComment
            | TokenKind::DocLineComment
            | TokenKind::BlockComment
            | TokenKind::DocComment
            | TokenKind::Eof
    )
}

/// The 64-bit hash FNV-1a.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn text(text: &str) -> SourceText {
        SourceText::from_string(text.to_owned()).unwrap()
    }

    /// The tokens of a text as they are written.
    fn tokens(source: &SourceText) -> Vec<String> {
        let lexed = lex(source, JavaVersion::NEWEST);
        assert_eq!(lexed.errors.len(), 0);
        let tokens = lexed.tokens.iter().filter(|token| !is_skipped(token.kind));
        tokens
            .map(|token| source.as_str()[token.range.to_usize()].to_owned())
            .collect()
    }

    #[test]
    fn the_same_path_and_version_give_the_same_text() {
        // The hash is written here, so that it stays the same on every platform and in every change.
        assert_eq!(fnv1a(b""), 0xCBF2_9CE4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xAF63_DC4C_8601_EC8C);
        let source = text("a.b(c);");
        let of = |path, version| broken(path, &source, version).unwrap();
        assert_eq!(of("A.java", JavaVersion::JAVA_8), "a. b b (c);");
        assert_eq!(of("A.java", JavaVersion::JAVA_11), "a.b c);");
        assert_eq!(of("b/A.java", JavaVersion::JAVA_8), "a.b( );");
    }

    /// Over many paths every token is removed, repeated and swapped, and nothing else is ever done.
    #[test]
    fn one_token_is_changed_and_no_other() {
        let source = text("/* a */a.b>>c;// d\n\"e\"+-+f/*g*/\n/h");
        let before = tokens(&source);
        let mut expected = BTreeSet::new();
        for index in 0..before.len() {
            let mut changed = before.clone();
            changed.remove(index);
            expected.insert(changed);
            let mut changed = before.clone();
            changed.insert(index, before[index].clone());
            expected.insert(changed);
            let mut changed = before.clone();
            if index + 1 < before.len() {
                changed.swap(index, index + 1);
                expected.insert(changed);
            }
        }
        // The two `>` are alike.
        expected.remove(&before);
        let made = (0..2000).map(|number| {
            let path = format!("{number}.java");
            let broken = broken(&path, &source, JavaVersion::NEWEST).unwrap();
            for comment in ["/* a */", "// d\n", "/*g*/"] {
                assert!(broken.contains(comment), "{broken}");
            }
            tokens(&text(&broken))
        });
        assert_eq!(made.collect::<BTreeSet<_>>(), expected);
    }

    #[test]
    fn a_text_without_a_token_gives_nothing() {
        for source in ["", " // a\n", "/* b */"] {
            assert_eq!(
                broken("A.java", &text(source), JavaVersion::NEWEST),
                None,
                "{source}"
            );
        }
        // One token has no other to be swapped with.
        for number in 0..20 {
            let path = format!("{number}.java");
            let broken = broken(&path, &text("a"), JavaVersion::NEWEST).unwrap();
            assert!([" ", " a a "].contains(&broken.as_str()), "{broken:?}");
        }
    }
}
