//! Reads the grammar description. The top of the description itself says what its format is.

use std::collections::HashSet;
use std::fmt;

/// The most kinds of token there may be, contextual keywords included. A set of them is then four
/// words of 64 bits.
const MOST_KINDS: usize = 256;

/// A whole description, checked.
#[derive(Debug)]
pub(crate) struct Description {
    /// The kinds of token that the lexer gives, in order.
    pub(crate) tokens: Vec<Token>,
    /// The kinds of the contextual keywords, in order.
    pub(crate) contextual: Vec<Contextual>,
}

/// A `token` item.
#[derive(Debug)]
pub(crate) struct Token {
    pub(crate) name: String,
    /// The fixed text, or `None` when a token's text varies.
    pub(crate) spelling: Option<String>,
    /// Whether the grammar does not read it.
    pub(crate) skipped: bool,
    /// The lines of its documentation.
    pub(crate) docs: Vec<String>,
}

/// A `contextual` item.
#[derive(Debug)]
pub(crate) struct Contextual {
    pub(crate) name: String,
    pub(crate) spelling: String,
    /// The lines of its documentation.
    pub(crate) docs: Vec<String>,
}

/// What is wrong with a description, and the line it is on.
#[derive(Debug)]
pub(crate) struct Error {
    line: usize,
    message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

fn error<T>(line: usize, message: impl Into<String>) -> Result<T, Error> {
    Err(Error {
        line,
        message: message.into(),
    })
}

/// Reads and checks a description.
pub(crate) fn read(text: &str) -> Result<Description, Error> {
    let mut lexemes = Lexemes(split(text)?.into_iter().peekable());
    let mut description = Description {
        tokens: Vec::new(),
        contextual: Vec::new(),
    };
    let mut names = HashSet::new();
    let mut spellings = HashSet::new();

    while let Some(&(first_line, _)) = lexemes.0.peek() {
        let docs = lexemes.docs();
        let Some((line, keyword)) = lexemes.0.next() else {
            return error(first_line, "documentation with no item after it");
        };
        let contextual = match &keyword {
            Lexeme::Word(word) if word == "token" => false,
            Lexeme::Word(word) if word == "contextual" => true,
            other => return error(line, format!("expected an item, and found {other}")),
        };

        let name = lexemes.name(line)?;
        if !names.insert(name.clone()) {
            return error(line, format!("the name {name} is declared twice"));
        }
        let spelling = lexemes.spelling();
        if let Some(spelling) = &spelling
            && !spellings.insert(spelling.clone())
        {
            return error(
                line,
                format!("the spelling '{spelling}' belongs to more than one kind"),
            );
        }
        if names.len() > MOST_KINDS {
            return error(line, format!("more than {MOST_KINDS} kinds of token"));
        }

        if contextual {
            let Some(spelling) = spelling else {
                return error(line, format!("the contextual keyword {name} has no word"));
            };
            if !spelling.split('-').all(is_word) {
                return error(line, format!("'{spelling}' is not a word"));
            }
            description.contextual.push(Contextual {
                name,
                spelling,
                docs,
            });
        } else {
            if !description.contextual.is_empty() {
                return error(line, format!("the token {name} is after a contextual item"));
            }
            description.tokens.push(Token {
                name,
                spelling,
                skipped: lexemes.word("skipped"),
                docs,
            });
        }
    }

    if description.tokens.is_empty() || description.contextual.is_empty() {
        return error(
            text.lines().count().max(1),
            "there must be a token item and a contextual item",
        );
    }
    Ok(description)
}

/// Whether a spelling could be a name in Java, as a keyword's could. The others are separators,
/// operators, and `non-sealed`, which is three tokens.
pub(crate) fn is_word(spelling: &str) -> bool {
    !spelling.starts_with(|c: char| c.is_ascii_digit())
        && !spelling.is_empty()
        && spelling
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[derive(Debug, PartialEq)]
enum Lexeme {
    Word(String),
    Spelling(String),
    Doc(String),
}

impl fmt::Display for Lexeme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Word(word) => f.write_str(word),
            Self::Spelling(spelling) => write!(f, "'{spelling}'"),
            Self::Doc(_) => f.write_str("documentation"),
        }
    }
}

/// Cuts a description into lexemes, each with its line, which is counted from 1.
fn split(text: &str) -> Result<Vec<(usize, Lexeme)>, Error> {
    let mut lexemes = Vec::new();
    for (index, whole_line) in text.lines().enumerate() {
        let line = index + 1;
        let mut rest = whole_line.trim();
        if let Some(doc) = rest.strip_prefix("///") {
            let doc = doc.strip_prefix(' ').unwrap_or(doc);
            lexemes.push((line, Lexeme::Doc(doc.to_owned())));
            continue;
        }
        while !rest.is_empty() && !rest.starts_with("//") {
            if let Some(after) = rest.strip_prefix('\'') {
                let Some((spelling, after)) = after.split_once('\'') else {
                    return error(line, "a spelling has no closing quote");
                };
                if spelling.is_empty() {
                    return error(line, "a spelling is empty");
                }
                lexemes.push((line, Lexeme::Spelling(spelling.to_owned())));
                rest = after.trim_start();
            } else {
                let end = rest
                    .find(|c: char| !c.is_ascii_alphanumeric())
                    .unwrap_or(rest.len());
                let (word, after) = rest.split_at(end);
                if word.is_empty() {
                    return error(line, format!("unexpected text: {rest}"));
                }
                lexemes.push((line, Lexeme::Word(word.to_owned())));
                rest = after.trim_start();
            }
        }
        if rest.starts_with("///") {
            return error(line, "documentation must be on a line of its own");
        }
    }
    Ok(lexemes)
}

struct Lexemes(std::iter::Peekable<std::vec::IntoIter<(usize, Lexeme)>>);

impl Lexemes {
    /// Takes the lines of documentation that are next.
    fn docs(&mut self) -> Vec<String> {
        let mut docs = Vec::new();
        while let Some((_, Lexeme::Doc(doc))) = self
            .0
            .next_if(|(_, lexeme)| matches!(lexeme, Lexeme::Doc(_)))
        {
            docs.push(doc);
        }
        docs
    }

    /// Takes the name of the item that starts on `line`.
    fn name(&mut self, line: usize) -> Result<String, Error> {
        match self.0.next() {
            Some((_, Lexeme::Word(word))) if word.starts_with(|c: char| c.is_ascii_uppercase()) => {
                Ok(word)
            }
            Some((line, other)) => error(
                line,
                format!("expected a name that starts with an upper-case letter, and found {other}"),
            ),
            None => error(line, "an item has no name"),
        }
    }

    /// Takes a spelling, if one is next.
    fn spelling(&mut self) -> Option<String> {
        match self
            .0
            .next_if(|(_, lexeme)| matches!(lexeme, Lexeme::Spelling(_)))
        {
            Some((_, Lexeme::Spelling(spelling))) => Some(spelling),
            _ => None,
        }
    }

    /// Takes the word given, if it is next.
    fn word(&mut self, expected: &str) -> bool {
        self.0
            .next_if(|(_, lexeme)| matches!(lexeme, Lexeme::Word(word) if word == expected))
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::read;

    fn problem(text: &str) -> String {
        read(text).unwrap_err().to_string()
    }

    #[test]
    fn an_item_may_span_lines_and_hold_comments() {
        let description = read(
            "// About the file.\n/// One.\n///\n/// Two.\ntoken Slashes // why\n    '//'\n    skipped\n\
             contextual OfKw 'of'// and\n",
        )
        .unwrap();
        let [token] = description.tokens.as_slice() else {
            panic!("one token")
        };
        assert_eq!(token.name, "Slashes");
        assert_eq!(token.spelling.as_deref(), Some("//"));
        assert!(token.skipped);
        assert_eq!(token.docs, ["One.", "", "Two."]);
        let [keyword] = description.contextual.as_slice() else {
            panic!("one contextual keyword")
        };
        assert_eq!(keyword.name, "OfKw");
        assert_eq!(keyword.spelling, "of");
        assert_eq!(keyword.docs, Vec::<String>::new());
    }

    #[test]
    fn a_name_declared_twice_is_refused() {
        assert_eq!(
            problem("token A\ntoken B\ncontextual A 'a'\n"),
            "line 3: the name A is declared twice"
        );
    }

    #[test]
    fn a_spelling_of_two_kinds_is_refused() {
        assert_eq!(
            problem("token A 'a'\ncontextual B 'a'\n"),
            "line 2: the spelling 'a' belongs to more than one kind"
        );
    }

    #[test]
    fn a_token_after_a_contextual_keyword_is_refused() {
        assert_eq!(
            problem("token A\ncontextual B 'b'\ntoken C\n"),
            "line 3: the token C is after a contextual item"
        );
    }

    #[test]
    fn there_may_be_256_kinds_and_no_more() {
        let mut text = String::new();
        for number in 0..255 {
            writeln!(text, "token T{number}").unwrap();
        }
        text.push_str("contextual C 'c'\n");
        assert!(read(&text).is_ok());
        text.push_str("contextual D 'd'\n");
        assert_eq!(problem(&text), "line 257: more than 256 kinds of token");
    }

    #[test]
    fn a_contextual_keyword_needs_a_word() {
        assert_eq!(
            problem("token A\ncontextual B\n"),
            "line 2: the contextual keyword B has no word"
        );
    }

    #[test]
    fn a_contextual_keyword_is_a_word_or_words_joined_by_a_hyphen() {
        assert!(read("token A\ncontextual B 'b-c'\ncontextual D '_'\n").is_ok());
        for spelling in ["x y", "9z", "a-", "-", "+"] {
            assert_eq!(
                problem(&format!("token A\ncontextual B '{spelling}'\n")),
                format!("line 2: '{spelling}' is not a word")
            );
        }
    }

    #[test]
    fn both_sorts_of_item_are_needed() {
        for text in ["", "token A\n", "contextual A 'a'\n"] {
            assert!(problem(text).ends_with("there must be a token item and a contextual item"));
        }
    }

    #[test]
    fn text_that_is_not_an_item_is_refused() {
        for (text, expected) in [
            ("tok A", "line 1: expected an item, and found tok"),
            ("token A 'a' 'b'", "line 1: expected an item, and found 'b'"),
            (
                "token A skipped 'a'",
                "line 1: expected an item, and found 'a'",
            ),
            ("token", "line 1: an item has no name"),
            (
                "token a",
                "line 1: expected a name that starts with an upper-case letter, and found a",
            ),
            ("token A = B", "line 1: unexpected text: = B"),
            ("token A 'a", "line 1: a spelling has no closing quote"),
            ("token A ''", "line 1: a spelling is empty"),
            (
                "token A /// About A.",
                "line 1: documentation must be on a line of its own",
            ),
            (
                "token A\n/// About nothing.",
                "line 2: documentation with no item after it",
            ),
        ] {
            assert_eq!(problem(text), expected);
        }
    }
}
