//! Reads the grammar description. The top of the description itself says what its format is.

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::rule::{self, Element, Rule};

/// The most kinds of token there may be, contextual keywords included. A set of them is then four
/// words of 64 bits.
const MOST_KINDS: usize = 256;

/// The words that start an item.
const ITEMS: [&str; 5] = ["token", "contextual", "tokens", "node", "enum"];

/// The marks that a rule is written with.
const MARKS: &str = "=|?*+():";

/// A whole description, checked.
#[derive(Debug)]
pub(crate) struct Description {
    /// The kinds of token that the lexer gives, in order.
    pub(crate) tokens: Vec<Token>,
    /// The kinds of the contextual keywords, in order.
    pub(crate) contextual: Vec<Contextual>,
    /// The named sets of kinds of token, in order.
    pub(crate) sets: Vec<Set>,
    /// The kinds of node, in order.
    pub(crate) nodes: Vec<Node>,
    /// The choices between kinds of node, in order.
    pub(crate) choices: Vec<Choice>,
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

/// A `tokens` item.
#[derive(Debug)]
pub(crate) struct Set {
    pub(crate) name: String,
    /// The names of the kinds in it.
    pub(crate) kinds: Vec<String>,
    /// The lines of its documentation.
    pub(crate) docs: Vec<String>,
}

/// A `node` item.
#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) name: String,
    /// What it holds, or `None` when it may hold anything.
    pub(crate) rule: Option<Rule>,
    /// The lines of its documentation.
    pub(crate) docs: Vec<String>,
}

/// An `enum` item.
#[derive(Debug)]
pub(crate) struct Choice {
    pub(crate) name: String,
    line: usize,
    /// The names of the nodes and the choices it is between.
    pub(crate) members: Vec<String>,
    /// The lines of its documentation.
    pub(crate) docs: Vec<String>,
}

/// What a name in a rule stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Sort {
    Token,
    Set,
    Node,
    Choice,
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

pub(crate) fn error<T>(line: usize, message: impl Into<String>) -> Result<T, Error> {
    Err(Error {
        line,
        message: message.into(),
    })
}

impl Description {
    /// What a name stands for, or `None` when nothing declares it.
    pub(crate) fn sort(&self, name: &str) -> Option<Sort> {
        if self.tokens.iter().any(|token| token.name == name)
            || self.contextual.iter().any(|keyword| keyword.name == name)
        {
            Some(Sort::Token)
        } else if self.sets.iter().any(|set| set.name == name) {
            Some(Sort::Set)
        } else if self.nodes.iter().any(|node| node.name == name) {
            Some(Sort::Node)
        } else if self.choices.iter().any(|choice| choice.name == name) {
            Some(Sort::Choice)
        } else {
            None
        }
    }

    /// The fixed text of a kind of token, or `None` when it varies.
    pub(crate) fn spelling(&self, kind: &str) -> Option<&str> {
        let token = self.tokens.iter().find(|token| token.name == kind);
        let keyword = self.contextual.iter().find(|keyword| keyword.name == kind);
        token
            .and_then(|token| token.spelling.as_deref())
            .or(keyword.map(|keyword| keyword.spelling.as_str()))
    }

    /// Whether a kind is of a keyword that is more than one token, as `non-sealed` is.
    pub(crate) fn is_many_tokens(&self, kind: &str) -> bool {
        self.contextual
            .iter()
            .any(|keyword| keyword.name == kind && !is_word(&keyword.spelling))
    }

    /// The kinds that a name stands for: itself, or what a set or a choice holds, each once and in
    /// order.
    pub(crate) fn kinds<'a>(&'a self, name: &'a str) -> Vec<&'a str> {
        let mut kinds = Vec::new();
        let mut names = vec![name];
        let mut seen = HashSet::new();
        while let Some(name) = names.pop() {
            if !seen.insert(name.to_owned()) {
                continue;
            }
            if let Some(set) = self.sets.iter().find(|set| set.name == name) {
                names.extend(set.kinds.iter().rev().map(String::as_str));
            } else if let Some(choice) = self.choices.iter().find(|choice| choice.name == name) {
                names.extend(choice.members.iter().rev().map(String::as_str));
            } else {
                kinds.push(name);
            }
        }
        kinds
    }

    /// Puts the kind of a token in place of its spelling everywhere, and checks that each name is
    /// declared and stands for what is asked of it.
    fn resolve(&mut self, spellings: &HashMap<String, String>) -> Result<(), Error> {
        let mut nodes = std::mem::take(&mut self.nodes);
        let names: HashSet<String> = nodes.iter().map(|node| node.name.clone()).collect();
        for element in nodes
            .iter_mut()
            .filter_map(|node| node.rule.as_mut())
            .flat_map(Rule::elements_mut)
        {
            let Element { line, name, .. } = element;
            if let Some(spelling) = &element.spelling {
                *name = kind_spelled(spellings, *line, spelling)?;
            } else if self.sort(name).is_none() && !names.contains(name.as_str()) {
                return error(*line, format!("{name} is not declared"));
            }
        }
        self.nodes = nodes;

        for choice in &self.choices {
            for member in &choice.members {
                if !matches!(self.sort(member), Some(Sort::Node | Sort::Choice)) {
                    return error(
                        choice.line,
                        format!(
                            "the choice {} names {member}, which is not a node or a choice",
                            choice.name
                        ),
                    );
                }
            }
            // A node could then be viewed in two ways.
            let mut kinds = HashSet::new();
            for kind in choice.members.iter().flat_map(|member| self.kinds(member)) {
                if !self.contains_itself(choice) && !kinds.insert(kind) {
                    return error(
                        choice.line,
                        format!("the choice {} names {kind} twice", choice.name),
                    );
                }
            }
            if self.contains_itself(choice) {
                return error(
                    choice.line,
                    format!("the choice {} contains itself", choice.name),
                );
            }
        }
        Ok(())
    }

    fn contains_itself(&self, choice: &Choice) -> bool {
        let mut names: Vec<&str> = choice.members.iter().map(String::as_str).collect();
        let mut seen = HashSet::new();
        while let Some(name) = names.pop() {
            if name == choice.name {
                return true;
            }
            if seen.insert(name)
                && let Some(inner) = self.choices.iter().find(|choice| choice.name == name)
            {
                names.extend(inner.members.iter().map(String::as_str));
            }
        }
        false
    }
}

fn kind_spelled(
    spellings: &HashMap<String, String>,
    line: usize,
    spelling: &str,
) -> Result<String, Error> {
    match spellings.get(spelling) {
        Some(kind) => Ok(kind.clone()),
        None => error(
            line,
            format!("the spelling '{spelling}' belongs to no token"),
        ),
    }
}

/// Reads and checks a description.
pub(crate) fn read(text: &str) -> Result<Description, Error> {
    let mut lexemes = Lexemes::new(split(text)?);
    let mut description = Description {
        tokens: Vec::new(),
        contextual: Vec::new(),
        sets: Vec::new(),
        nodes: Vec::new(),
        choices: Vec::new(),
    };
    let mut names = HashSet::new();
    // The kind that each spelling belongs to.
    let mut spellings = HashMap::new();
    // The members of each set as they are written, with whether each is a spelling.
    let mut sets = Vec::new();

    while let Some(first_line) = lexemes.line() {
        let docs = lexemes.docs();
        let Some((line, keyword)) = lexemes.next() else {
            return error(first_line, "documentation with no item after it");
        };
        let keyword = match keyword {
            Lexeme::Word(word) if ITEMS.contains(&word.as_str()) => word,
            other => return error(line, format!("expected an item, and found {other}")),
        };
        let name = lexemes.name(line)?;
        if !names.insert(name.clone()) {
            return error(line, format!("the name {name} is declared twice"));
        }
        match keyword.as_str() {
            "token" | "contextual" => {
                read_kind(
                    &mut description,
                    &mut lexemes,
                    &mut spellings,
                    line,
                    &keyword,
                    name,
                    docs,
                )?;
            }
            "tokens" => {
                lexemes.expect('=', line)?;
                sets.push((line, rule::alternatives(&mut lexemes, line)?));
                description.sets.push(Set {
                    name,
                    kinds: Vec::new(),
                    docs,
                });
            }
            "node" => {
                let rule = if lexemes.mark('=') {
                    Some(rule::read(&mut lexemes, line)?)
                } else {
                    None
                };
                description.nodes.push(Node { name, rule, docs });
            }
            _ => {
                lexemes.expect('=', line)?;
                let mut members = Vec::new();
                for (member, spelled) in rule::alternatives(&mut lexemes, line)? {
                    if spelled {
                        return error(
                            line,
                            format!(
                                "the choice {name} names '{member}', which is not a node or a choice"
                            ),
                        );
                    }
                    members.push(member);
                }
                description.choices.push(Choice {
                    name,
                    line,
                    members,
                    docs,
                });
            }
        }
    }

    if description.tokens.is_empty() || description.contextual.is_empty() {
        return error(
            text.lines().count().max(1),
            "there must be a token item and a contextual item",
        );
    }
    for (index, (line, members)) in sets.into_iter().enumerate() {
        let mut kinds = Vec::new();
        for (member, spelled) in members {
            if spelled {
                kinds.push(kind_spelled(&spellings, line, &member)?);
            } else if description.sort(&member) == Some(Sort::Token) {
                kinds.push(member);
            } else {
                return error(line, format!("{member} is not a kind of token"));
            }
        }
        if let Some(set) = description.sets.get_mut(index) {
            set.kinds = kinds;
        }
    }
    description.resolve(&spellings)?;
    Ok(description)
}

/// Reads the rest of a `token` or a `contextual` item.
fn read_kind(
    description: &mut Description,
    lexemes: &mut Lexemes,
    spellings: &mut HashMap<String, String>,
    line: usize,
    keyword: &str,
    name: String,
    docs: Vec<String>,
) -> Result<(), Error> {
    let spelling = lexemes.spelling();
    if let Some(spelling) = &spelling
        && spellings.insert(spelling.clone(), name.clone()).is_some()
    {
        return error(
            line,
            format!("the spelling '{spelling}' belongs to more than one kind"),
        );
    }
    if description.tokens.len() + description.contextual.len() == MOST_KINDS {
        return error(line, format!("more than {MOST_KINDS} kinds of token"));
    }

    if keyword == "contextual" {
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
    Ok(())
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
pub(crate) enum Lexeme {
    Word(String),
    Spelling(String),
    Mark(char),
    Doc(String),
}

impl fmt::Display for Lexeme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Word(word) => f.write_str(word),
            Self::Spelling(spelling) => write!(f, "'{spelling}'"),
            Self::Mark(mark) => write!(f, "{mark}"),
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
            } else if let Some(mark) = rest.chars().next().filter(|&c| MARKS.contains(c)) {
                lexemes.push((line, Lexeme::Mark(mark)));
                rest = rest.strip_prefix(mark).unwrap_or_default().trim_start();
            } else {
                let end = rest
                    .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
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

/// The lexemes of a description that are not read yet.
pub(crate) struct Lexemes(std::iter::Peekable<std::vec::IntoIter<(usize, Lexeme)>>);

impl Lexemes {
    fn new(lexemes: Vec<(usize, Lexeme)>) -> Self {
        Self(lexemes.into_iter().peekable())
    }

    /// The line of the next lexeme, or `None` at the end.
    pub(crate) fn line(&mut self) -> Option<usize> {
        self.0.peek().map(|&(line, _)| line)
    }

    /// The next lexeme, which is not taken.
    pub(crate) fn peek(&mut self) -> Option<&Lexeme> {
        self.0.peek().map(|(_, lexeme)| lexeme)
    }

    /// Takes the next lexeme.
    pub(crate) fn next(&mut self) -> Option<(usize, Lexeme)> {
        self.0.next()
    }

    /// Whether an item or its documentation is next, or nothing is.
    pub(crate) fn at_item(&mut self) -> bool {
        match self.peek() {
            None | Some(Lexeme::Doc(_)) => true,
            Some(Lexeme::Word(word)) => ITEMS.contains(&word.as_str()),
            Some(_) => false,
        }
    }

    /// Takes the mark given, if it is next.
    pub(crate) fn mark(&mut self, expected: char) -> bool {
        self.0
            .next_if(|(_, lexeme)| *lexeme == Lexeme::Mark(expected))
            .is_some()
    }

    /// Takes the mark given, which must be next.
    pub(crate) fn expect(&mut self, expected: char, item: usize) -> Result<(), Error> {
        if self.mark(expected) {
            return Ok(());
        }
        match self.next() {
            Some((line, found)) => error(line, format!("expected {expected}, and found {found}")),
            None => error(item, format!("the item has no {expected}")),
        }
    }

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
    pub(crate) fn spelling(&mut self) -> Option<String> {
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

    /// A description that starts with a few tokens, of 4 lines, and then has `rest`.
    fn with_tokens(rest: &str) -> String {
        format!("token Lt '<'\ntoken Name\ntoken Gt '>'\ncontextual OfKw 'of'\n{rest}")
    }

    #[test]
    fn a_name_stands_for_the_kinds_it_holds() {
        let description = read(&with_tokens(
            "tokens Side = '<' | Gt | 'of'\nnode A\nnode B = A\nenum C = A | D\nenum D = E | B\nnode E\n",
        ))
        .unwrap();
        for (name, kinds) in [
            ("Lt", &["Lt"][..]),
            ("Side", &["Lt", "Gt", "OfKw"]),
            ("B", &["B"]),
            ("C", &["A", "E", "B"]),
            ("D", &["E", "B"]),
        ] {
            assert_eq!(description.kinds(name), kinds);
        }
    }

    #[test]
    fn a_wrong_rule_a_wrong_set_and_a_wrong_choice_are_refused() {
        for (rest, expected) in [
            ("node A = B", "B is not declared"),
            ("node A = 'x'", "the spelling 'x' belongs to no token"),
            ("node Lt", "the name Lt is declared twice"),
            ("node A = ", "a part of a rule is empty"),
            ("node A = Name | ", "a part of a rule is empty"),
            ("node A = ()", "a part of a rule is empty"),
            ("node A = (Name", "a rule has no closing )"),
            ("node A = Name)", "expected an item, and found )"),
            ("node A = ? Name", "expected a part of a rule, and found ?"),
            (
                "node A = Name = Name",
                "expected a part of a rule, and found =",
            ),
            (
                "node A = name",
                "name is not a name, which starts with an upper-case letter",
            ),
            (
                "node A = N:Name",
                "the label N must start with a lower-case letter",
            ),
            (
                "node A = n:(Name)",
                "the label n must be on one name or spelling",
            ),
            ("node A = n:", "the label n must be on one name or spelling"),
            ("tokens A", "the item has no ="),
            ("tokens A Name", "expected =, and found Name"),
            ("tokens A = 'x'", "the spelling 'x' belongs to no token"),
            ("tokens A = A", "A is not a kind of token"),
            ("tokens A = Name |", "expected a name or a spelling"),
            (
                "enum A = Name",
                "the choice A names Name, which is not a node or a choice",
            ),
            (
                "enum A = '<'",
                "the choice A names '<', which is not a node or a choice",
            ),
            (
                "enum A = B",
                "the choice A names B, which is not a node or a choice",
            ),
            ("enum A = A", "the choice A contains itself"),
            ("enum A = B | B\nnode B", "the choice A names B twice"),
            (
                "enum A = B | C\nnode B\nenum C = B",
                "the choice A names B twice",
            ),
        ] {
            assert_eq!(
                problem(&with_tokens(rest)),
                format!("line 5: {expected}"),
                "{rest}"
            );
        }
        assert_eq!(
            problem(&with_tokens("enum A = B\nenum B = A\n")),
            "line 5: the choice A contains itself"
        );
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
            ("token A = B", "line 1: expected an item, and found ="),
            ("token A , B", "line 1: unexpected text: , B"),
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
