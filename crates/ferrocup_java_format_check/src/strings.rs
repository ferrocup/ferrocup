//! What is allowed of string literals: that neighbours in a chain of `+` are cut at other places.
//!
//! `docs/design/format-style.md` says when, under "Reflowing long strings".

use std::borrow::Cow;

use ferrocup_config::FormatterSettings;
use ferrocup_java_lexer::{Unit, UnitValue, units};
use ferrocup_java_syntax::{SyntaxKind, SyntaxTree};
use ferrocup_text::TextRange;

use crate::entries::Entry;

/// Makes neighbouring string literals one literal, in the entries of a file or of a result.
///
/// Neighbours are operands of one chain of `+` with nothing but the operator between them. The first is
/// the first operand of the chain or is after a `+` too, so that what is before it stays as it is
/// grouped (JLS 15.18). A literal that formatting is turned off for has no neighbour.
///
/// Each literal then has its elements for a text: its characters and its escape sequences as they are
/// written, each with a line feed after it, which no element has in it.
pub(crate) fn join(tree: &SyntaxTree, entries: &mut Vec<Entry<'_>>, settings: &FormatterSettings) {
    if !settings.reflow_strings {
        return;
    }
    for entry in entries.iter_mut() {
        if is_string(entry) {
            entry.text = Cow::Owned(elements(tree, entry.range));
        }
    }
    // How many entries before each one go.
    let mut gone = vec![false; entries.len()];
    for node in 0..entries.len() {
        if entries
            .get(node)
            .is_some_and(|entry| entry.kind == SyntaxKind::BinaryExpr)
        {
            join_in(entries, node, &mut gone);
        }
    }
    let mut before = Vec::with_capacity(entries.len() + 1);
    let mut count = 0;
    for is_gone in &gone {
        before.push(count);
        count += usize::from(*is_gone);
    }
    before.push(count);
    for (index, entry) in entries.iter_mut().enumerate() {
        let gone_up_to = |index: usize| before.get(index).copied().unwrap_or(count);
        entry.beneath -= gone_up_to(index + 1 + entry.beneath) - gone_up_to(index + 1);
    }
    let mut is_gone = gone.into_iter();
    entries.retain(|_| is_gone.next() != Some(true));
}

/// Joins the neighbours that are right in a chain of operators, and marks what goes.
fn join_in(entries: &mut [Entry<'_>], node: usize, gone: &mut [bool]) {
    let end = entries.get(node).map_or(0, |entry| entry.beneath) + node + 1;
    let mut index = node + 1;
    let mut may_start = true;
    while index < end {
        let Some(entry) = entries.get(index) else {
            return;
        };
        let after = index + entry.beneath + 1;
        if !may_start || literal(entries, index).is_none() {
            // A comment, or whitespace that is an escape, says nothing of the operator before it.
            let is_code = !crate::items::is_beside(entry);
            may_start = if is_code {
                entry.kind == SyntaxKind::Plus
            } else {
                may_start
            };
            index = after;
            continue;
        }
        let mut next = after;
        // Of all that is joined so far. It is carried along, because a chain can be very long.
        let mut is_after_half = entries
            .get(index + 1)
            .is_some_and(|first| ends_in_half(&first.text, false));
        while next < end
            && crate::items::is_kind(entries, next, SyntaxKind::Plus)
            && let Some((text, range)) = literal(entries, next + 1)
            && !(is_after_half && text.starts_with('\\'))
        {
            is_after_half = ends_in_half(&text, is_after_half);
            if let Some(first) = entries.get_mut(index + 1) {
                first.text.to_mut().push_str(&text);
                first.range = TextRange::new(first.range.start(), range.end()).unwrap_or(range);
            }
            // The operator, the expression and its token.
            let others = gone.get_mut(next..next + 3).unwrap_or_default();
            others.fill(true);
            next += 3;
        }
        // They are all of the chain.
        if index == node + 1
            && next == end
            && next > after
            && let Some(chain) = gone.get_mut(node)
        {
            *chain = true;
        }
        may_start = false;
        index = next;
    }
}

/// Whether some elements end in a Unicode escape of a high surrogate and any escaped backslashes that
/// follow it, where `before` says so of what is before them.
///
/// An element that starts with a backslash cannot be joined to those, because the two could be read as others
/// by a compiler that does not follow the specification: javac 17 to 27 were seen to read an escaped backslash
/// and a `u` there as a Unicode escape.
fn ends_in_half(elements: &str, before: bool) -> bool {
    let mut elements = elements.lines().rev();
    let last = elements.find(|element| !is_backslashes(element));
    last.map_or(before, |last| {
        last.starts_with("\\u")
            && last
                .get(last.len().saturating_sub(4)..)
                .and_then(|digits| u16::from_str_radix(digits, 16).ok())
                .is_some_and(|half| (0xD800..0xDC00).contains(&half))
    })
}

/// Whether an element has only backslashes, each written as such or as a Unicode escape.
fn is_backslashes(element: &str) -> bool {
    let mut rest = element;
    while let Some(after) = rest.strip_prefix('\\') {
        let digits = after.trim_start_matches('u');
        let is_escape = digits.len() < after.len();
        rest = match digits.split_at_checked(4) {
            Some((digits, after)) if is_escape && digits.eq_ignore_ascii_case("005c") => after,
            _ => after,
        };
    }
    rest.is_empty()
}

/// The text and the range of the string literal that an entry is the expression of.
fn literal(entries: &[Entry<'_>], index: usize) -> Option<(String, TextRange)> {
    let token = entries.get(index + 1).filter(|token| is_string(token))?;
    crate::items::is_kind(entries, index, SyntaxKind::LiteralExpr)
        .then(|| (token.text.to_string(), token.range))
}

fn is_string(entry: &Entry<'_>) -> bool {
    entry.kind == SyntaxKind::StringLiteral && !entry.is_off
}

/// The elements of a literal as they are written: its characters, and its escape sequences (JLS 3.10.5
/// and 3.10.7). The quotes are none, which can be Unicode escapes.
fn elements(tree: &SyntaxTree, literal: TextRange) -> String {
    let units: Vec<Unit> = units(tree.text(), literal).into_iter().flatten().collect();
    let digit = |unit: &Unit| match unit.value {
        UnitValue::Character(character) => character.to_digit(8),
        UnitValue::Surrogate(_) => None,
    };
    let mut elements = String::new();
    let mut index = 1;
    while index + 1 < units.len() {
        let mut len = 1;
        if units.get(index).is_some_and(|unit| unit.is('\\')) {
            len = 2;
            let first = units.get(index + 1).and_then(digit);
            let second = units.get(index + 2).and_then(digit);
            let third = units.get(index + 3).and_then(digit);
            if let (Some(first), Some(_)) = (first, second) {
                len = if first <= 3 && third.is_some() { 4 } else { 3 };
            }
        }
        let bytes = units.get(index..index + len).and_then(|element| {
            let start = element.first()?.range.to_usize().start;
            tree.text()
                .as_str()
                .get(start..element.last()?.range.to_usize().end)
        });
        elements.push_str(bytes.unwrap_or_default());
        elements.push('\n');
        index += len;
    }
    elements
}
