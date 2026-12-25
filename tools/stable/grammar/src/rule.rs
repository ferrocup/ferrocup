//! Reads what a node holds, as the grammar description writes it.

use std::fmt;

use crate::description::{Error, Lexeme, Lexemes, error};

/// What a node holds, in order.
#[derive(Debug)]
pub(crate) enum Rule {
    /// One part after another.
    Sequence(Vec<Rule>),
    /// One part or another.
    Alternatives(Vec<Rule>),
    /// `?`: a part that may be missing.
    Optional(Box<Rule>),
    /// `*` or `+`: a part that may repeat, with whether it must be there once.
    Repeated(Box<Rule>, bool),
    /// A token, a node, or one of a set or a choice.
    Element(Element),
}

/// One name or spelling in a rule.
#[derive(Debug)]
pub(crate) struct Element {
    /// The line it is on.
    pub(crate) line: usize,
    /// The name of its role, when it is written with one.
    pub(crate) label: Option<String>,
    /// The name of the kind, the set or the choice. For one written as a spelling it is set once the
    /// whole description is read.
    pub(crate) name: String,
    /// The spelling it is written as.
    pub(crate) spelling: Option<String>,
}

impl Rule {
    /// Every element, in order.
    pub(crate) fn elements(&self) -> Vec<&Element> {
        match self {
            Self::Sequence(rules) | Self::Alternatives(rules) => {
                rules.iter().flat_map(Self::elements).collect()
            }
            Self::Optional(rule) | Self::Repeated(rule, _) => rule.elements(),
            Self::Element(element) => vec![element],
        }
    }

    /// Every element, in order, to be changed.
    pub(crate) fn elements_mut(&mut self) -> Vec<&mut Element> {
        match self {
            Self::Sequence(rules) | Self::Alternatives(rules) => {
                rules.iter_mut().flat_map(Self::elements_mut).collect()
            }
            Self::Optional(rule) | Self::Repeated(rule, _) => rule.elements_mut(),
            Self::Element(element) => vec![element],
        }
    }
}

impl fmt::Display for Rule {
    /// Writes the rule as a description has it, on one line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |f: &mut fmt::Formatter<'_>, rules: &[Self], between: &str| {
            for (index, rule) in rules.iter().enumerate() {
                if index > 0 {
                    f.write_str(between)?;
                }
                // Alternatives inside anything else are in parentheses.
                if matches!(rule, Self::Alternatives(_)) {
                    write!(f, "({rule})")?;
                } else {
                    write!(f, "{rule}")?;
                }
            }
            Ok(())
        };
        let (rule, mark) = match self {
            Self::Sequence(rules) => return list(f, rules, " "),
            Self::Alternatives(rules) => return list(f, rules, " | "),
            Self::Element(element) => {
                if let Some(label) = &element.label {
                    write!(f, "{label}:")?;
                }
                return match &element.spelling {
                    Some(spelling) => write!(f, "'{spelling}'"),
                    None => f.write_str(&element.name),
                };
            }
            Self::Optional(rule) => (rule, '?'),
            Self::Repeated(rule, false) => (rule, '*'),
            Self::Repeated(rule, true) => (rule, '+'),
        };
        if matches!(**rule, Self::Element(_)) {
            write!(f, "{rule}{mark}")
        } else {
            write!(f, "({rule}){mark}")
        }
    }
}

/// Reads the rule of the item on line `item`, up to the next item.
pub(crate) fn read(lexemes: &mut Lexemes, item: usize) -> Result<Rule, Error> {
    let mut alternatives = vec![sequence(lexemes, item)?];
    while lexemes.mark('|') {
        alternatives.push(sequence(lexemes, item)?);
    }
    Ok(one_or(alternatives, Rule::Alternatives))
}

/// The only rule of a list, or the list as one rule.
fn one_or(mut rules: Vec<Rule>, all: fn(Vec<Rule>) -> Rule) -> Rule {
    match rules.pop() {
        Some(rule) if rules.is_empty() => rule,
        last => {
            rules.extend(last);
            all(rules)
        }
    }
}

fn sequence(lexemes: &mut Lexemes, item: usize) -> Result<Rule, Error> {
    let mut parts = Vec::new();
    while !lexemes.at_item() && !matches!(lexemes.peek(), Some(Lexeme::Mark('|' | ')'))) {
        parts.push(part(lexemes, item)?);
    }
    if parts.is_empty() {
        let line = lexemes.line().unwrap_or(item);
        return error(line, "a part of a rule is empty");
    }
    Ok(one_or(parts, Rule::Sequence))
}

/// Reads an element or a group, and the `?`, `*` or `+` after it.
fn part(lexemes: &mut Lexemes, item: usize) -> Result<Rule, Error> {
    let rule = if lexemes.mark('(') {
        let rule = read(lexemes, item)?;
        if !lexemes.mark(')') {
            return error(item, "a rule has no closing )");
        }
        rule
    } else {
        Rule::Element(element(lexemes, item)?)
    };
    Ok(if lexemes.mark('?') {
        Rule::Optional(Box::new(rule))
    } else if lexemes.mark('*') {
        Rule::Repeated(Box::new(rule), false)
    } else if lexemes.mark('+') {
        Rule::Repeated(Box::new(rule), true)
    } else {
        rule
    })
}

/// Reads a name or a spelling, and the label before it.
fn element(lexemes: &mut Lexemes, item: usize) -> Result<Element, Error> {
    let (line, word) = match lexemes.next() {
        Some((line, Lexeme::Spelling(spelling))) => {
            return Ok(Element {
                line,
                label: None,
                name: String::new(),
                spelling: Some(spelling),
            });
        }
        Some((line, Lexeme::Word(word))) => (line, word),
        Some((line, other)) => {
            return error(
                line,
                format!("expected a part of a rule, and found {other}"),
            );
        }
        None => return error(item, "a part of a rule is empty"),
    };
    if !lexemes.mark(':') {
        if !word.starts_with(|c: char| c.is_ascii_uppercase()) {
            return error(
                line,
                format!("{word} is not a name, which starts with an upper-case letter"),
            );
        }
        return Ok(Element {
            line,
            label: None,
            name: word,
            spelling: None,
        });
    }
    if !word.starts_with(|c: char| c.is_ascii_lowercase()) {
        return error(
            line,
            format!("the label {word} must start with a lower-case letter"),
        );
    }
    let next = if lexemes.at_item() {
        None
    } else {
        lexemes.next()
    };
    let (name, spelling) = match next {
        Some((_, Lexeme::Word(name))) => (name, None),
        Some((_, Lexeme::Spelling(spelling))) => (String::new(), Some(spelling)),
        _ => {
            return error(
                line,
                format!("the label {word} must be on one name or spelling"),
            );
        }
    };
    Ok(Element {
        line,
        label: Some(word),
        name,
        spelling,
    })
}

/// Reads names and spellings with a `|` between them, each with whether it is a spelling.
pub(crate) fn alternatives(
    lexemes: &mut Lexemes,
    item: usize,
) -> Result<Vec<(String, bool)>, Error> {
    let mut members = Vec::new();
    loop {
        if lexemes.at_item() {
            return error(item, "expected a name or a spelling");
        }
        members.push(match lexemes.next() {
            Some((_, Lexeme::Word(name))) => (name, false),
            Some((_, Lexeme::Spelling(spelling))) => (spelling, true),
            _ => return error(item, "expected a name or a spelling"),
        });
        if !lexemes.mark('|') {
            return Ok(members);
        }
    }
}
