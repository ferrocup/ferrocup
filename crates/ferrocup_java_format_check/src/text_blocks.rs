//! What is allowed of text blocks: that their content has another indentation, and that the closing
//! delimiter is on a line of its own.
//!
//! `docs/design/format-style.md` says when, under "Further rewrites the tool makes".

use ferrocup_java_lexer::{Unit, UnitValue, units};
use ferrocup_java_syntax::SyntaxToken;

/// The lines of a text block as they are written, without the whitespace that is no part of the string
/// (JLS 3.10.6), and without an escaped line terminator right before the closing delimiter.
///
/// So two blocks with the same text have the same string.
pub(crate) fn stripped(token: SyntaxToken<'_>) -> String {
    let source = token.tree().text();
    let units: Vec<Unit> = units(source, token.range()).into_iter().flatten().collect();
    let mut lines = vec![Vec::new()];
    let mut before = None;
    // The delimiters have three quotes each.
    for unit in units.iter().take(units.len().saturating_sub(3)).skip(3) {
        let is_end = unit.is('\r') || unit.is('\n');
        let is_second = unit.is('\n') && before.is_some_and(|before: &Unit| before.is('\r'));
        if is_end && !is_second {
            lines.push(Vec::new());
        } else if !is_end && let Some(line) = lines.last_mut() {
            line.push(unit);
        }
        before = Some(unit);
    }
    let last = lines.len() - 1;
    let start = |line: &[&Unit]| line.iter().take_while(|unit| is_white(unit)).count();
    let shared = lines
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(index, line)| *index == last || start(line) < line.len())
        .map(|(_, line)| start(line))
        .min()
        .unwrap_or_default();
    // A block without an end has an error, and only its first line.
    let mut text = String::new();
    let mut is_end_escaped = false;
    for (index, line) in lines.iter().enumerate() {
        let end = line.iter().rposition(|unit| !is_white(unit));
        let line = end
            .and_then(|end| line.get(shared..=end))
            .unwrap_or_default();
        if index == last && line.is_empty() && is_end_escaped {
            text.pop();
            break;
        }
        if index > 0 {
            text.push('\n');
        }
        for unit in line {
            let written = source.as_str().get(unit.range.to_usize());
            text.push_str(written.unwrap_or_default());
        }
        is_end_escaped = escapes_end(line);
    }
    text
}

/// Whether each javac reads the lines of a text block as they are read here. After half of a surrogate pair
/// that is written as a Unicode escape, some versions leave out a backslash, and so can read another escape
/// as a line terminator.
pub(crate) fn can_be_moved(token: SyntaxToken<'_>) -> bool {
    let mut is_after_half = false;
    let mut units = units(token.tree().text(), token.range())
        .into_iter()
        .flatten();
    units.all(|unit| {
        let is_misread = is_after_half && unit.is('\\');
        is_after_half = matches!(unit.value, UnitValue::Surrogate(_));
        !is_misread
    })
}

/// Whether a line ends in a backslash that no other one escapes, so that it escapes the line terminator.
fn escapes_end(line: &[&Unit]) -> bool {
    let backslashes = line.iter().rev().take_while(|unit| unit.is('\\'));
    backslashes.count() % 2 == 1 && line.last().is_some_and(|unit| !unit.is_escape)
}

/// Whether `String.stripIndent` takes a character for white space (JLS 3.10.6), as
/// `Character.isWhitespace` says: the separators of Unicode but for three spaces that no line may break
/// at, and some control characters.
fn is_white(unit: &Unit) -> bool {
    let UnitValue::Character(character) = unit.value else {
        return false;
    };
    let is_separator = character.is_whitespace() && !character.is_control();
    let is_never_broken = matches!(character, '\u{A0}' | '\u{2007}' | '\u{202F}');
    let is_control = matches!(character, '\t'..='\r' | '\u{1C}'..='\u{1F}');
    is_control || (is_separator && !is_never_broken)
}
