//! Patterns (JLS 14.30), and whether one starts at a token.

use ferrocup_java_syntax::{SyntaxKind, TokenSet, token_sets};

use super::annotations::annotations_end;
use super::declarations::{MODIFIERS, modifiers};
use super::members::unnamed_variable;
use super::types::{at_type, restricted_type_name, scan_type, type_, unchecked_type};
use super::{Items, bracketed, name_part};
use crate::errors::{Expected, Rule};
use crate::parser::Parser;
use crate::{Construct, PreviewConstruct};

/// What comes after the type of a pattern: its name, or the `(` of a record pattern.
const AFTER_TYPE: TokenSet = TokenSet::new(&[
    SyntaxKind::Identifier,
    SyntaxKind::Underscore,
    SyntaxKind::LParen,
]);

/// The type or the pattern after an `instanceof` (JLS 15.20.2).
pub(crate) fn type_test(parser: &mut Parser) {
    let start = modifiers_end(parser, 0);
    let is_pattern = has_modifier(parser, 0, start)
        || scan_type(parser, start).is_some_and(|end| parser.nth_at_set(end, AFTER_TYPE));
    if !is_pattern {
        if at_primitive_type(parser, 0) {
            parser.preview(PreviewConstruct::PrimitiveTypeTest);
        }
        if type_(parser).is_none() {
            parser.missing(Expected::Type);
        }
        return;
    }
    // A primitive type is an error of its own, at every version.
    if !is_record(parser) && !at_primitive_type(parser, start) {
        parser.needs_version(Construct::PatternAfterInstanceof);
    }
    pattern(parser, Place::AfterInstanceof);
}

/// A pattern in a label of a `switch` (JLS 14.11.1). [`at_pattern`] says yes.
pub(crate) fn switch_pattern(parser: &mut Parser) {
    let is_primitive = at_primitive_type(parser, modifiers_end(parser, 0));
    if !is_record(parser) && !is_primitive {
        parser.needs_version(Construct::PatternInSwitch);
    }
    pattern(parser, Place::InLabel);
}

/// Where a pattern is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// After an `instanceof`, where no pattern is only `_`, not even with modifiers (JLS 15.20.2).
    AfterInstanceof,
    /// In a label.
    InLabel,
    /// In a record pattern, where a type can be inferred, and a pattern can be only `_` (JLS 14.30.1).
    InRecord,
}

/// `final A a`, `A(B b, _)` or `_` (JLS 14.30.1).
fn pattern(parser: &mut Parser, place: Place) {
    if is_record(parser) {
        record_pattern(parser, place);
        return;
    }
    let node = parser.start();
    let start = parser.range();
    let modifiers = modifiers(parser);
    if modifiers.count > usize::from(modifiers.is_final) {
        parser.invalid(start, Rule::ModifierOfPattern);
    }
    if parser.at(SyntaxKind::Underscore) && place != Place::AfterInstanceof {
        // javac's parser takes modifiers before it too.
        unnamed_variable(parser);
        node.finish(parser, SyntaxKind::UnnamedPattern);
        return;
    }
    if at_primitive_type(parser, 0) {
        match place {
            Place::AfterInstanceof => parser.preview(PreviewConstruct::PrimitiveTypeTest),
            Place::InLabel => parser.preview(PreviewConstruct::PrimitivePatternInSwitch),
            // A component of a primitive type is no sign of the feature (JLS 14.30.3).
            Place::InRecord => {}
        }
    }
    let is_var =
        place == Place::InRecord && restricted_type_name(parser) == Some(SyntaxKind::VarKw);
    let has_type = if is_var && !parser.nth_at(1, SyntaxKind::LBracket) && !is_class(parser) {
        let var = parser.start();
        parser.bump(SyntaxKind::VarKw);
        var.finish(parser, SyntaxKind::VarType)
    } else if is_var {
        // `var` has no brackets (JLS 14.30.1), and javac's parser takes them here alone.
        unchecked_type(parser)
    } else {
        type_(parser)
    };
    if has_type.is_none() {
        parser.missing(Expected::Type);
    } else if parser.at(SyntaxKind::Underscore) {
        unnamed_variable(parser);
    } else if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
    } else {
        parser.missing(Expected::Name);
    }
    node.finish(parser, SyntaxKind::TypePattern);
}

/// Whether a primitive type, with any annotations before it, starts at a token. Its arrays are none.
fn at_primitive_type(parser: &Parser, first: usize) -> bool {
    let word = annotations_end(parser, first);
    parser.nth_at_set(word, token_sets::PRIMITIVE_TYPE_KEYWORD)
        && !parser.nth_at(word + 1, SyntaxKind::Dot)
        && scan_type(parser, first) == Some(word + 1)
}

/// Whether the word that is next is the name of a class with something after it.
fn is_class(parser: &Parser) -> bool {
    const AFTER_CLASS: TokenSet = TokenSet::new(&[SyntaxKind::Lt, SyntaxKind::Dot, SyntaxKind::At]);
    parser.nth_at_set(1, AFTER_CLASS)
}

/// `A(B b, _)` (JLS 14.30.1). It has no modifiers, and its type no annotations.
fn record_pattern(parser: &mut Parser, place: Place) {
    parser.needs_version(Construct::RecordPattern);
    let node = parser.start();
    let start = parser.range();
    let first = modifiers_end(parser, 0);
    if first > 0 || is_annotated(parser, first) {
        parser.invalid(start, Rule::ModifierOfRecordPattern);
    }
    if first > 0 {
        parser.error_node(|parser| {
            modifiers(parser);
        });
    }
    if place == Place::InRecord && restricted_type_name(parser) == Some(SyntaxKind::VarKw) {
        // javac's parser takes `var` for a class here alone.
        unchecked_type(parser);
    } else {
        type_(parser);
    }
    let components = parser.start();
    bracketed(
        parser,
        SyntaxKind::RParen,
        &Items {
            starts: |parser| {
                at_type(parser) || parser.at_set(MODIFIERS) || parser.at(SyntaxKind::Underscore)
            },
            item: &|parser| {
                pattern(parser, Place::InRecord);
            },
            expected: Expected::Pattern,
            may_end_in_comma: false,
        },
    );
    components.finish(parser, SyntaxKind::ComponentPatterns);
    node.finish(parser, SyntaxKind::RecordPattern);
}

/// Whether a type and then a `(` start at the next token, after any modifiers.
fn is_record(parser: &Parser) -> bool {
    scan_type(parser, modifiers_end(parser, 0))
        .is_some_and(|end| parser.nth_at(end, SyntaxKind::LParen))
}

/// Which token comes after the modifiers that start at one.
fn modifiers_end(parser: &Parser, first: usize) -> usize {
    let mut end = first;
    loop {
        let after = annotations_end(parser, end);
        if after > end {
            end = after;
        } else if parser.nth_at_set(end, MODIFIERS) {
            end += 1;
        } else {
            return end;
        }
    }
}

/// Whether a modifier that is no annotation is among some tokens, which are modifiers.
fn has_modifier(parser: &Parser, first: usize, end: usize) -> bool {
    // Arguments of an annotation may hold a class with modifiers, and are jumped over.
    let mut ahead = first;
    while ahead < end {
        if parser.nth_at_set(ahead, MODIFIERS) {
            return true;
        }
        ahead = annotations_end(parser, ahead).max(ahead + 1);
    }
    false
}

/// Whether the type that starts at a token has an annotation anywhere, in its type arguments too.
fn is_annotated(parser: &Parser, first: usize) -> bool {
    scan_type(parser, first)
        .is_some_and(|end| (first..end).any(|ahead| parser.nth_at(ahead, SyntaxKind::At)))
}

/// Whether a pattern starts at the next token, which is in a label of a `switch`, and not a constant
/// (JLS 14.11.1). No constant has a type with a name after it. A type with a `(` after it is a record
/// pattern or a call, and the first thing in the parentheses tells which.
pub(crate) fn at_pattern(parser: &Parser) -> bool {
    if parser.at(SyntaxKind::Underscore) {
        return parser.nth_at(1, SyntaxKind::Comma)
            || parser.nth_keyword(1) == Some(SyntaxKind::WhenKw);
    }
    let first = modifiers_end(parser, 0);
    if first > 0 {
        return true;
    }
    let Some(end) = scan_type(parser, first) else {
        return false;
    };
    if !parser.nth_at(end, SyntaxKind::LParen) {
        return parser.nth_at_set(end, AFTER_TYPE) && !are_comparisons(parser, first, end);
    }
    let mut opener = end;
    loop {
        let inside = opener + 1;
        if parser.nth_at(inside, SyntaxKind::RParen) {
            // Without anything in them the parentheses may be those of a call too, which only a longer
            // expression goes on with.
            let ends = |opener| {
                parser
                    .closer(opener)
                    .is_some_and(|closer| ends_pattern(parser, closer + 1))
            };
            return ends(end) && (opener == end || ends(opener));
        }
        if parser.nth_at(inside, SyntaxKind::Underscore) || modifiers_end(parser, inside) > inside {
            return true;
        }
        let Some(after) = scan_type(parser, inside) else {
            return false;
        };
        if !parser.nth_at(after, SyntaxKind::LParen) {
            return parser.nth_at_set(after, AFTER_TYPE) && !are_comparisons(parser, inside, after);
        }
        opener = after;
    }
}

/// Whether what looks like a type is made of comparisons, as in `a < b & c > d` and `a < b ? c > d ? e : f : g`.
/// No type argument has an `&` (JLS 4.5.1), or a `?` that is not at its start. An annotation may have both in a
/// value, and no constant has one.
fn are_comparisons(parser: &Parser, first: usize, end: usize) -> bool {
    const BEFORE_WILDCARD: TokenSet = TokenSet::new(&[SyntaxKind::Lt, SyntaxKind::Comma]);
    let mut are = false;
    for ahead in first..end {
        if parser.nth_at(ahead, SyntaxKind::At) {
            return false;
        }
        are |= parser.nth_at(ahead, SyntaxKind::Amp)
            || (parser.nth_at(ahead, SyntaxKind::Question)
                && !parser.nth_at_set(ahead.saturating_sub(1), BEFORE_WILDCARD));
    }
    are
}

/// Whether a token can come after a pattern of a label, or after one in a record pattern.
pub(crate) fn ends_pattern(parser: &Parser, ahead: usize) -> bool {
    const END: TokenSet = TokenSet::new(&[
        SyntaxKind::Comma,
        SyntaxKind::Colon,
        SyntaxKind::Arrow,
        SyntaxKind::RParen,
    ]);
    parser.nth_at_set(ahead, END) || parser.nth_keyword(ahead) == Some(SyntaxKind::WhenKw)
}
