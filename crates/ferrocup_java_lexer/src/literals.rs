//! Numbers, characters, strings and text blocks (JLS 3.10).

use ferrocup_java_version::JavaVersion;

use crate::lexer::Lexer;
use crate::units::{Unit, UnitValue};
use crate::{LexErrorKind, NewerToken, TokenKind};

/// The digits that one part of a number may hold.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Digits {
    Decimal,
    Hexadecimal,
}

/// What reading the digits of one part of a number found.
#[derive(Default)]
struct Part {
    /// How many digits it has, without its underscores.
    count: usize,
    /// The largest digit.
    largest: u32,
    /// Whether an underscore in it is not between two digits.
    misplaced_underscore: bool,
}

impl<const FAST: bool> Lexer<'_, FAST> {
    /// A number (JLS 3.10.1, 3.10.2). It is one token as far as the digits, the underscores, the
    /// point, the exponent and the suffix of a number run, and has at most one error.
    pub(crate) fn number(&mut self) -> TokenKind {
        let start = self.cursor.offset();
        let starts_with_zero = self.at('0');
        let mut ahead = self.cursor;
        ahead.bump();
        let radix = ahead.peek().filter(|_| starts_with_zero);
        let (kind, problem) = if radix.is_some_and(|unit| unit.is('x') || unit.is('X')) {
            self.bump_times(2);
            self.after_0x()
        } else if radix.is_some_and(|unit| unit.is('b') || unit.is('B')) {
            self.bump_times(2);
            self.after_0b()
        } else {
            self.decimal(starts_with_zero)
        };
        if let Some(problem) = problem {
            self.error_from(problem, start);
        }
        kind
    }

    /// A decimal or an octal number, or a floating-point number in decimal.
    fn decimal(&mut self, starts_with_zero: bool) -> (TokenKind, Option<LexErrorKind>) {
        let whole = self.digits(Digits::Decimal);
        let mut problem = whole.problem();
        let mut is_floating = false;
        if self.eat('.') {
            is_floating = true;
            problem = problem.or(self.digits(Digits::Decimal).problem());
        }
        if self.eat_one_of(['e', 'E']) {
            is_floating = true;
            problem = problem.or(self.exponent());
        }
        if self.eat_one_of(['f', 'F']) {
            return (TokenKind::FloatLiteral, problem);
        }
        if self.eat_one_of(['d', 'D']) || is_floating {
            return (TokenKind::DoubleLiteral, problem);
        }
        // Only an integer that starts with a zero is octal, so `09.5` is a number and `09` is not.
        if starts_with_zero && whole.largest > 7 {
            problem = problem.or(Some(LexErrorKind::NotAnOctalDigit));
        }
        (self.integer_kind(), problem)
    }

    /// The rest of a hexadecimal number.
    fn after_0x(&mut self) -> (TokenKind, Option<LexErrorKind>) {
        let whole = self.digits(Digits::Hexadecimal);
        let mut problem = whole.problem();
        let mut count = whole.count;
        let has_point = self.eat('.');
        if has_point {
            let fraction = self.digits(Digits::Hexadecimal);
            count += fraction.count;
            problem = problem.or(fraction.problem());
        }
        if count == 0 {
            problem = problem.or(Some(LexErrorKind::NumberWithoutDigits));
        }
        if self.eat_one_of(['p', 'P']) {
            problem = problem.or(self.exponent());
        } else if has_point {
            problem = problem.or(Some(LexErrorKind::HexadecimalWithoutExponent));
        } else {
            return (self.integer_kind(), problem);
        }
        if self.eat_one_of(['f', 'F']) {
            return (TokenKind::FloatLiteral, problem);
        }
        self.eat_one_of(['d', 'D']);
        (TokenKind::DoubleLiteral, problem)
    }

    /// The rest of a binary number. It takes every decimal digit, to say which are wrong.
    fn after_0b(&mut self) -> (TokenKind, Option<LexErrorKind>) {
        let digits = self.digits(Digits::Decimal);
        let problem = digits.problem().or(if digits.count == 0 {
            Some(LexErrorKind::NumberWithoutDigits)
        } else if digits.largest > 1 {
            Some(LexErrorKind::NotABinaryDigit)
        } else {
            None
        });
        (self.integer_kind(), problem)
    }

    /// The suffix of an integer, if it has one.
    fn integer_kind(&mut self) -> TokenKind {
        if self.eat_one_of(['l', 'L']) {
            TokenKind::LongLiteral
        } else {
            TokenKind::IntLiteral
        }
    }

    /// The sign and the digits of an exponent, which are decimal in every number.
    fn exponent(&mut self) -> Option<LexErrorKind> {
        self.eat_one_of(['+', '-']);
        let digits = self.digits(Digits::Decimal);
        digits
            .problem()
            .or((digits.count == 0).then_some(LexErrorKind::ExponentWithoutDigits))
    }

    /// Digits, and the underscores among them, if there are any.
    fn digits(&mut self, digits: Digits) -> Part {
        let radix = match digits {
            Digits::Decimal => 10,
            Digits::Hexadecimal => 16,
        };
        let mut part = Part::default();
        let mut after_underscore = false;
        loop {
            let plain = self.skip_plain(|byte| char::from(byte).is_digit(radix));
            if !plain.is_empty() {
                part.count += plain.len();
                let digits = plain.chars().filter_map(|digit| digit.to_digit(radix));
                part.largest = digits.fold(part.largest, u32::max);
                after_underscore = false;
            }
            let Some(UnitValue::Character(character)) = self.cursor.peek().map(|unit| unit.value)
            else {
                break;
            };
            if character == '_' {
                part.misplaced_underscore |= part.count == 0;
                after_underscore = true;
            } else if let Some(digit) = character.to_digit(radix) {
                part.count += 1;
                part.largest = part.largest.max(digit);
                after_underscore = false;
            } else {
                break;
            }
            self.bump();
        }
        part.misplaced_underscore |= after_underscore;
        part
    }

    /// Moves past the next unit when it is one of two characters.
    fn eat_one_of(&mut self, characters: [char; 2]) -> bool {
        characters.into_iter().any(|character| self.eat(character))
    }

    /// A character literal (JLS 3.10.4): one character of the Basic Multilingual Plane or one escape
    /// sequence, between two `'`.
    pub(crate) fn character(&mut self) -> TokenKind {
        let start = self.cursor.offset();
        let errors = self.errors.len();
        self.bump();
        if self.eat('\'') {
            self.error_from(LexErrorKind::EmptyCharacterLiteral, start);
            return TokenKind::CharLiteral;
        }
        let mut problem = None;
        if self.at_line_terminator() {
            problem = Some(LexErrorKind::UnclosedCharacterLiteral);
        } else {
            let is_large = matches!(
                self.literal_unit(false).map(|unit| unit.value),
                Some(UnitValue::Character('\u{10000}'..))
            );
            if self.eat('\'') {
                if is_large {
                    problem = Some(LexErrorKind::LargeCharacterLiteral);
                }
            } else if let Some(quote) = self.closing_quote() {
                while self.cursor.offset() < quote {
                    self.bump();
                }
                self.bump();
                // A malformed escape is read as its characters, and is one mistake and not two.
                if self.errors.len() == errors {
                    problem = Some(LexErrorKind::LongCharacterLiteral);
                }
            } else {
                problem = Some(LexErrorKind::UnclosedCharacterLiteral);
            }
        }
        if let Some(problem) = problem {
            self.error_from(problem, start);
        }
        TokenKind::CharLiteral
    }

    /// Where the next `'` on the line is that no backslash hides, or `None` when there is none.
    ///
    /// A search that finds none is not made again for a literal that starts before its end, so no
    /// character is searched twice in vain.
    fn closing_quote(&mut self) -> Option<usize> {
        if self.cursor.offset() < self.no_quote_before {
            return None;
        }
        let mut ahead = self.cursor;
        loop {
            let at = ahead.offset();
            let unit = ahead.bump();
            match unit {
                Some(unit) if unit.is('\'') => return Some(at),
                Some(unit) if unit.starts_escape_sequence() => {
                    if !ahead.peek().is_some_and(Unit::is_line_terminator) {
                        ahead.bump();
                    }
                }
                Some(unit) if !unit.is_line_terminator() => {}
                _ => {
                    self.no_quote_before = at;
                    return None;
                }
            }
        }
    }

    /// A string literal (JLS 3.10.5), which ends on its line.
    pub(crate) fn string(&mut self) -> TokenKind {
        let start = self.cursor.offset();
        self.bump();
        loop {
            self.skip_plain(|byte| !matches!(byte, b'"' | b'\n' | b'\r'));
            if self.eat('"') {
                break;
            }
            if self.at_line_terminator() || self.literal_unit(false).is_none() {
                self.error_from(LexErrorKind::UnclosedStringLiteral, start);
                break;
            }
        }
        TokenKind::StringLiteral
    }

    /// A text block (JLS 3.10.6): `"""`, whitespace, a line terminator, and then anything up to the
    /// next `"""` that no backslash hides.
    ///
    /// No text that is correct before Java 15 has three `"` in a row where a token starts, so it is
    /// read as a text block at every version.
    pub(crate) fn text_block(&mut self) -> TokenKind {
        let start = self.cursor.offset();
        self.bump_times(3);
        let opening_end = self.cursor.offset();
        self.needs_java_15(NewerToken::TextBlock, start);
        self.blanks();
        self.rest_of_opening_line(start, opening_end);
        loop {
            self.skip_plain(|byte| byte != b'"');
            if self.at_text_block_delimiter() {
                self.bump_times(3);
                break;
            }
            if self.literal_unit(true).is_none() {
                self.error(LexErrorKind::UnclosedTextBlock, start, opening_end);
                break;
            }
        }
        TokenKind::TextBlock
    }

    /// Text between a text block's opening quotes and the end of their line, which is one error
    /// whatever it holds.
    fn rest_of_opening_line(&mut self, opening_start: usize, opening_end: usize) {
        let start = self.cursor.offset();
        while !self.at_line_terminator() && !self.at_text_block_delimiter() {
            let Some(unit) = self.bump() else { break };
            // A backslash hides a quote after it, but the line still ends at a line terminator.
            if unit.starts_escape_sequence() && !self.at_line_terminator() {
                self.bump();
            }
        }
        if self.cursor.offset() > start {
            self.error_from(LexErrorKind::TextAfterTextBlockOpening, start);
        } else if self.at('"') {
            let kind = LexErrorKind::TextAfterTextBlockOpening;
            self.error(kind, opening_start, opening_end);
        }
    }

    /// Whether three `"` come next.
    fn at_text_block_delimiter(&self) -> bool {
        let mut ahead = self.cursor;
        (0..3).all(|_| ahead.bump().is_some_and(|unit| unit.is('"')))
    }

    /// Moves past one unit or one escape sequence (JLS 3.10.7) of a literal, and gives its first
    /// unit, or `None` at the end of the text.
    fn literal_unit(&mut self, in_text_block: bool) -> Option<Unit> {
        let start = self.cursor.offset();
        let first = self.bump()?;
        if !first.starts_escape_sequence() {
            return Some(first);
        }
        let Some(second) = self.cursor.peek() else {
            // The literal is not closed, which is its error.
            return Some(first);
        };
        match second.value {
            UnitValue::Character('b' | 't' | 'n' | 'f' | 'r' | '"' | '\'' | '\\') => {
                self.bump();
            }
            UnitValue::Character('s') => {
                self.bump();
                self.needs_java_15(NewerToken::SpaceEscape, start);
            }
            UnitValue::Character(digit @ '0'..='7') => {
                // Three digits go up to 377, the largest that fits in eight bits.
                let most = if digit <= '3' { 3 } else { 2 };
                for _ in 0..most {
                    let next = self.cursor.peek().map(|unit| unit.value);
                    if !matches!(next, Some(UnitValue::Character('0'..='7'))) {
                        break;
                    }
                    self.bump();
                }
            }
            UnitValue::Character('\n' | '\r') if in_text_block => self.line_terminator(),
            // It ends the literal, which is then not closed, and that is its error.
            UnitValue::Character('\n' | '\r') => {}
            _ => {
                self.bump();
                self.error_from(LexErrorKind::InvalidEscapeSequence, start);
            }
        }
        Some(first)
    }

    /// Reports what starts at `start` and ends at the cursor when the file's version is before
    /// Java 15, which has it (JEP 378).
    fn needs_java_15(&mut self, construct: NewerToken, start: usize) {
        let version = JavaVersion::JAVA_15;
        if self.version < version {
            self.error_from(LexErrorKind::NeedsVersion { construct, version }, start);
        }
    }
}

impl Part {
    fn problem(&self) -> Option<LexErrorKind> {
        self.misplaced_underscore
            .then_some(LexErrorKind::MisplacedUnderscore)
    }
}
