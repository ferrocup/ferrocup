//! References to program elements, such as `java.util.List#add(int, Object)`.
//!
//! The names in one are those of the Java Language Specification: an identifier (3.8) that is no
//! reserved word (3.9), a type with its arguments (4.3 and 4.5.1), and the types of a method's
//! parameters (8.4.1). What else may be in one was found by running the JDK.

use crate::content::{Item, is_space};
use crate::readings::{Reading, Readings};
use crate::{NodeKind, PieceKind};

/// How deep the type arguments of one reference may nest.
const DEPTH_LIMIT: usize = 32;

/// One step of building a tree. A range is one of indexes into the content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Start(NodeKind),
    /// A range of the content. White space and line breaks in it become pieces of their own.
    Piece(PieceKind, usize, usize),
    Finish,
}

/// What a reference names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Referent {
    /// A module, or a type.
    Type,
    /// A member.
    Member,
    /// A place in a page, named after `##`.
    Anchor,
}

/// What a name is that has no `#` before or after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoneName {
    /// A type, which may be a longer name, or have type arguments or brackets.
    Type,
    /// A member, which is one identifier (JLS 3.8).
    Member,
}

/// Why a reference cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReferenceError {
    Malformed,
    TooDeep,
}

type Result<T> = std::result::Result<T, ReferenceError>;

/// Whether an identifier can start with a character. A comment names what the file could declare, so
/// this need not be exact: what is wrong here is wrong in the code that is named.
pub(crate) fn starts_identifier(character: char) -> bool {
    character.is_alphabetic() || matches!(character, '_' | '$')
}

/// Whether an identifier can go on with a character.
pub(crate) fn continues_identifier(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '$')
}

/// Reads all of the content from `at` to `end` as one reference, and adds its node to `events`. When
/// it cannot be read, `events` is left with a part of the node.
pub(crate) fn read(
    items: &[Item],
    at: usize,
    end: usize,
    lone_name: LoneName,
    readings: Readings,
    events: &mut Vec<Event>,
) -> Result<Referent> {
    let mut reader = Reader {
        items: items.get(..end).unwrap_or_default(),
        at,
        readings,
        events,
    };
    reader.events.push(Event::Start(NodeKind::Reference));
    let referent = reader.reference(lone_name)?;
    if reader.at != end {
        return Err(ReferenceError::Malformed);
    }
    reader.events.push(Event::Finish);
    Ok(referent)
}

struct Reader<'a> {
    items: &'a [Item],
    at: usize,
    readings: Readings,
    events: &'a mut Vec<Event>,
}

/// Where a type stands, which says what it may end with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// Before a member, or alone.
    Outside,
    /// In a list of parameters, where a type may end with `...`.
    Parameter,
    Argument,
}

impl Reader<'_> {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.items.get(self.at + ahead).map(|item| item.value)
    }

    fn is(&self, character: char) -> bool {
        self.peek(0) == Some(character)
    }

    fn piece(&mut self, kind: PieceKind, length: usize) {
        let start = self.at;
        self.at += length;
        self.events.push(Event::Piece(kind, start, self.at));
    }

    /// Takes a mark of one character if it is next.
    fn mark(&mut self, character: char) -> bool {
        let found = self.is(character);
        if found {
            self.piece(PieceKind::Mark, 1);
        }
        found
    }

    fn space(&mut self) {
        let mut length = 0;
        while self.peek(length).is_some_and(is_space) {
            length += 1;
        }
        if length > 0 {
            self.piece(PieceKind::Text, length);
        }
    }

    /// The identifier or the keyword that is next.
    fn word(&self) -> Option<String> {
        self.peek(0).filter(|&first| starts_identifier(first))?;
        let rest = self.items.get(self.at..).unwrap_or_default();
        let characters = rest.iter().map(|item| item.value);
        Some(
            characters
                .take_while(|&c| continues_identifier(c))
                .collect(),
        )
    }

    fn name(&mut self) -> Result<()> {
        let word = self.word().ok_or(ReferenceError::Malformed)?;
        if self.readings.is_reserved(&word, false) || is_primitive(&word) || word == "void" {
            return Err(ReferenceError::Malformed);
        }
        self.piece(PieceKind::Name, word.chars().count());
        Ok(())
    }

    fn reference(&mut self, lone_name: LoneName) -> Result<Referent> {
        let rest = self.items.get(self.at..).unwrap_or_default();
        if rest.is_empty() {
            return Err(ReferenceError::Malformed);
        }
        if self.readings.has(Reading::Modules) && rest.iter().any(|item| item.value == '/') {
            self.name()?;
            while self.mark('.') {
                self.name()?;
            }
            if !self.mark('/') {
                return Err(ReferenceError::Malformed);
            }
            if self.peek(0).is_none() {
                return Ok(Referent::Type);
            }
        }

        if !self.is('#') {
            // A method may stand without its `#`, when no type is before it.
            let word = self.word().unwrap_or_default();
            if self.peek(word.chars().count()) == Some('(') {
                self.name()?;
                self.parameters()?;
                return Ok(Referent::Member);
            }
            let rest = self.items.get(self.at..).unwrap_or_default();
            if lone_name == LoneName::Member && rest.iter().all(|item| item.value != '#') {
                self.name()?;
                return Ok(Referent::Member);
            }
            self.type_name(Place::Outside, 0)?;
        }
        if self.readings.has(Reading::Anchors) && self.is('#') && self.peek(1) == Some('#') {
            self.piece(PieceKind::Mark, 2);
            let start = self.at;
            let length = self.items.len() - start;
            if length > 0 {
                self.piece(PieceKind::Text, length);
            }
            self.anchor_parameters(start)?;
            return Ok(Referent::Anchor);
        }
        if self.mark('#') {
            self.name()?;
            if self.is('(') {
                self.parameters()?;
            }
            return Ok(Referent::Member);
        }
        Ok(Referent::Type)
    }

    /// The JDK reads the types of parameters after a `(` also in the anchor at `start`, though they name
    /// nothing there.
    fn anchor_parameters(&self, start: usize) -> Result<()> {
        let anchor = self.items.get(start..).unwrap_or_default();
        let Some(open) = anchor.iter().position(|item| item.value == '(') else {
            return Ok(());
        };
        let mut reader = Reader {
            items: self.items,
            at: start + open,
            readings: self.readings,
            events: &mut Vec::new(),
        };
        reader.parameters()?;
        if reader.at == self.items.len() {
            Ok(())
        } else {
            Err(ReferenceError::Malformed)
        }
    }

    fn parameters(&mut self) -> Result<()> {
        self.mark('(');
        self.space();
        if self.mark(')') {
            return Ok(());
        }
        loop {
            self.space();
            self.type_name(Place::Parameter, 0)?;
            self.space();
            // The name of a parameter names no program element, so it is text.
            if let Some(word) = self.word() {
                if self.readings.is_reserved(&word, false) || is_primitive(&word) || word == "void"
                {
                    return Err(ReferenceError::Malformed);
                }
                self.piece(PieceKind::Text, word.chars().count());
                self.space();
            }
            if self.mark(')') {
                return Ok(());
            }
            if !self.mark(',') {
                return Err(ReferenceError::Malformed);
            }
        }
    }

    /// Takes white space that may stand inside a type. After a type that stands alone it ends it.
    fn space_in(&mut self, place: Place) {
        if place != Place::Outside {
            self.space();
        }
    }

    fn type_name(&mut self, place: Place, depth: usize) -> Result<()> {
        if depth > DEPTH_LIMIT {
            return Err(ReferenceError::TooDeep);
        }
        let word = self.word().ok_or(ReferenceError::Malformed)?;
        if word == "void" {
            self.piece(PieceKind::Mark, 4);
            return Ok(());
        }
        if is_primitive(&word) {
            self.piece(PieceKind::Mark, word.len());
        } else {
            let mut length = word.chars().count();
            let is_simple = self.peek(length) != Some('.') || self.peek(length + 1) == Some('.');
            if self.readings.is_reserved(&word, is_simple) {
                return Err(ReferenceError::Malformed);
            }
            loop {
                self.piece(PieceKind::Name, length);
                self.space_in(place);
                if self.is('<') {
                    self.type_arguments(depth)?;
                    self.space_in(place);
                }
                // The dots of a parameter that takes any number of values follow its type.
                if self.peek(1) == Some('.') || !self.mark('.') {
                    break;
                }
                self.space_in(place);
                let word = self.word().ok_or(ReferenceError::Malformed)?;
                if self.readings.is_reserved(&word, false) || is_primitive(&word) || word == "void"
                {
                    return Err(ReferenceError::Malformed);
                }
                length = word.chars().count();
            }
        }
        self.space_in(place);
        while self.mark('[') {
            self.space();
            if !self.mark(']') {
                return Err(ReferenceError::Malformed);
            }
            self.space_in(place);
        }
        let has_dots = (0..3).all(|ahead| self.peek(ahead) == Some('.'));
        if place == Place::Parameter && has_dots {
            self.piece(PieceKind::Mark, 3);
        }
        Ok(())
    }

    fn type_arguments(&mut self, depth: usize) -> Result<()> {
        self.mark('<');
        loop {
            self.space();
            if self.mark('?') {
                self.space();
                if let Some(word) = self.word() {
                    if word != "extends" && word != "super" {
                        return Err(ReferenceError::Malformed);
                    }
                    self.piece(PieceKind::Mark, word.len());
                    self.space();
                    self.type_name(Place::Argument, depth + 1)?;
                }
            } else {
                self.type_name(Place::Argument, depth + 1)?;
            }
            self.space();
            if self.mark('>') {
                return Ok(());
            }
            if !self.mark(',') {
                return Err(ReferenceError::Malformed);
            }
        }
    }
}

fn is_primitive(word: &str) -> bool {
    matches!(
        word,
        "boolean" | "byte" | "char" | "double" | "float" | "int" | "long" | "short"
    )
}
