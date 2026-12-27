//! Types, their arguments and their dimensions (JLS 4 and 10.1).

use ferrocup_java_syntax::{SyntaxKind, TokenSet, token_sets};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use super::annotations::{annotations, annotations_end, at_annotation};
use super::{Items, list, list_end, name_part};
use crate::errors::{Expected, Rule};
use crate::parser::{Finished, Parser};

/// What a type starts with, but for its annotations.
const TYPE_START: TokenSet = token_sets::PRIMITIVE_TYPE_KEYWORD
    .with(SyntaxKind::VoidKw)
    .with(SyntaxKind::Identifier);

/// Whether a type may start at the next token. An annotation may be one of a type.
pub(crate) fn at_type(parser: &Parser) -> bool {
    parser.at_set(TYPE_START) || at_annotation(parser, 0)
}

/// A type (JLS 4.1) with its annotations and dimensions, or `void`. Reads nothing when none starts
/// here.
pub(crate) fn type_(parser: &mut Parser) -> Option<Finished> {
    any_type(parser, true)
}

/// The type of a class literal or a method reference (JLS 15.8.2 and 15.13). As in javac's parser, any
/// word that is a name may stand here.
pub(crate) fn unchecked_type(parser: &mut Parser) -> Option<Finished> {
    any_type(parser, false)
}

fn any_type(parser: &mut Parser, is_checked: bool) -> Option<Finished> {
    if !at_type(parser) {
        return None;
    }
    let name = annotations_end(parser, 0);
    let element = if parser.nth_at_set(name, token_sets::PRIMITIVE_TYPE_KEYWORD) {
        let node = parser.start();
        annotations(parser);
        parser.bump_any();
        node.finish(parser, SyntaxKind::PrimitiveType)?
    } else if parser.nth_at(name, SyntaxKind::VoidKw) {
        let node = parser.start();
        annotations(parser);
        parser.bump_any();
        // An array of `void` is no type, and javac's parser has none either.
        return node.finish(parser, SyntaxKind::VoidType);
    } else {
        class_type(parser, is_checked)?
    };
    let whole = if at_dimension(parser) {
        let node = parser.wrap(element);
        dimensions(parser);
        let array = node.finish(parser, SyntaxKind::ArrayType)?;
        arguments_of_an_array(parser);
        array
    } else {
        element
    };
    member_of_no_class(parser);
    Some(whole)
}

/// A type that names a class (JLS 4.3), with its annotations. The first word may be checked for one that
/// cannot name a type.
fn class_type(parser: &mut Parser, is_checked: bool) -> Option<Finished> {
    let node = parser.start();
    let mut is_first = true;
    while is_first || parser.eat(SyntaxKind::Dot) {
        let part = parser.start();
        annotations(parser);
        if is_first && is_checked {
            no_restricted_name(parser);
        }
        class_type_part(parser);
        part.finish(parser, SyntaxKind::ClassTypePart);
        if at_class(parser, 0) {
            break;
        }
        is_first = false;
    }
    node.finish(parser, SyntaxKind::ClassType)
}

/// A type that is one word, with no check of the word.
pub(crate) fn named_type(parser: &mut Parser) {
    let node = parser.start();
    let part = parser.start();
    name_part(parser);
    part.finish(parser, SyntaxKind::ClassTypePart);
    node.finish(parser, SyntaxKind::ClassType);
}

/// Which token comes after a type that starts at a token, if one could. It reads nothing, and looks
/// only at the shape. What is in type arguments and in annotations is jumped over.
pub(crate) fn scan_type(parser: &Parser, first: usize) -> Option<usize> {
    let word = annotations_end(parser, first);
    let end = if parser.nth_at(word, SyntaxKind::Identifier) {
        scan_class(parser, word)?
    } else if parser.nth_at(word, SyntaxKind::VoidKw) {
        // `void` is no type (JLS 4.1), and what reads it takes no brackets after it.
        return Some(word + 1);
    } else if parser.nth_at_set(word, TYPE_START) {
        word + 1
    } else {
        return None;
    };
    let after_brackets = scan_dimensions(parser, end);
    if after_brackets == end || !parser.nth_at(after_brackets, SyntaxKind::Lt) {
        return Some(after_brackets);
    }
    // No type has these arguments, nor a name after them, and an error says so.
    let mut end = scan_dimensions(parser, parser.closer(after_brackets)? + 1);
    if parser.nth_at(end, SyntaxKind::Dot) {
        end = scan_class(parser, annotations_end(parser, end + 1))?;
    }
    Some(scan_dimensions(parser, end))
}

/// Which token comes after the name of a class that starts at a token, with its type arguments.
fn scan_class(parser: &Parser, mut end: usize) -> Option<usize> {
    loop {
        if !parser.nth_at(end, SyntaxKind::Identifier) {
            return None;
        }
        end += 1;
        if parser.nth_at(end, SyntaxKind::Lt) {
            end = parser.closer(end)? + 1;
        }
        if !parser.nth_at(end, SyntaxKind::Dot) || at_class(parser, end) {
            return Some(end);
        }
        end = annotations_end(parser, end + 1);
    }
}

/// Which token comes after a type that starts at a token, or after a type and a name in it that no type
/// has there.
pub(crate) fn scan_type_or_name(parser: &Parser, first: usize) -> Option<usize> {
    let mut end = scan_type(parser, first)?;
    let is_void = parser.nth_at(end - 1, SyntaxKind::VoidKw);
    if !is_void && parser.nth_at(end, SyntaxKind::Dot) && !at_class(parser, end) {
        // No type has a name here, and an error says so.
        let part = annotations_end(parser, end + 1);
        end = scan_dimensions(parser, scan_class(parser, part)?);
    }
    Some(end)
}

/// Which token comes after names with dots between them that start at a token, up to a `.class`. The
/// names may have annotations.
pub(crate) fn scan_name(parser: &Parser, first: usize) -> Option<usize> {
    let mut word = annotations_end(parser, first);
    while parser.nth_at(word, SyntaxKind::Identifier) {
        let end = word + 1;
        if !parser.nth_at(end, SyntaxKind::Dot) || at_class(parser, end) {
            return Some(end);
        }
        word = annotations_end(parser, end + 1);
    }
    None
}

/// Whether a type and then a `::` start at a token (JLS 15.13). One that is only a name, which an
/// expression could be too, counts only when it has annotations. javac's parser takes no annotation after
/// a `.` or right after type arguments, though section 15.13 has it.
pub(crate) fn at_type_of_reference(parser: &Parser, first: usize, is_annotated: bool) -> bool {
    if parser.nth_at_set(first, token_sets::PRIMITIVE_TYPE_KEYWORD) {
        let end = scan_dimensions(parser, first + 1);
        let is_type = !is_annotated || end > first + 1;
        return is_type && parser.nth_at(end, SyntaxKind::ColonColon);
    }
    let mut end = first;
    let mut is_type = is_annotated;
    loop {
        if !parser.nth_at(end, SyntaxKind::Identifier) {
            return false;
        }
        end += 1;
        if parser.nth_at(end, SyntaxKind::Lt) {
            let Some(closer) = parser.closer(end) else {
                return false;
            };
            end = closer + 1;
            is_type = true;
            if parser.nth_at(end, SyntaxKind::At) {
                return false;
            }
        }
        if !parser.nth_at(end, SyntaxKind::Dot) {
            break;
        }
        end += 1;
    }
    let brackets = scan_dimensions(parser, end);
    // `void` is no type argument (JLS 4.5.1), and may only be in an annotation there, in `void.class`.
    let has_void = || {
        (first..end).any(|ahead| {
            parser.nth_at(ahead, SyntaxKind::VoidKw) && !parser.nth_at(ahead + 1, SyntaxKind::Dot)
        })
    };
    (is_type || brackets > end) && parser.nth_at(brackets, SyntaxKind::ColonColon) && !has_void()
}

/// Which token comes after pairs of brackets that start at a token. There may be none.
pub(crate) fn scan_dimensions(parser: &Parser, mut end: usize) -> usize {
    loop {
        let bracket = annotations_end(parser, end);
        let is_pair = parser.nth_at(bracket, SyntaxKind::LBracket)
            && parser.nth_at(bracket + 1, SyntaxKind::RBracket);
        if !is_pair {
            return end;
        }
        end = bracket + 2;
    }
}

/// A class in a `throws` clause (JLS 8.4.6), which has no type arguments. As in javac's parser, any
/// word that is a name may stand here.
pub(crate) fn thrown_type(parser: &mut Parser) {
    let node = parser.start();
    let mut is_first = true;
    while is_first || parser.eat(SyntaxKind::Dot) {
        let part = parser.start();
        annotations(parser);
        if parser.at(SyntaxKind::Identifier) {
            name_part(parser);
        } else {
            parser.missing(Expected::Type);
        }
        part.finish(parser, SyntaxKind::ClassTypePart);
        is_first = false;
    }
    node.finish(parser, SyntaxKind::ClassType);
}

/// A word that cannot name a type and stands before brackets with an annotation, where [`type_`] takes
/// it, with the error for it (JLS 3.9). As the type of a field, javac's parser refuses it from Java 17,
/// which the last value says, and before that where there are several names, or brackets right after
/// the name. It always
/// reads `var` in the second way.
pub(crate) fn restricted_before_annotated_bracket(
    parser: &Parser,
) -> Option<(TextRange, Rule, bool)> {
    let word = restricted_type_name(parser)?;
    let is_it =
        at_annotation(parser, 1) && parser.nth_at(annotations_end(parser, 1), SyntaxKind::LBracket);
    let is_refused = parser.version() >= JavaVersion::JAVA_17 && word != SyntaxKind::VarKw;
    is_it.then(|| (parser.range(), Rule::RestrictedTypeName(word), is_refused))
}

/// The name and the arguments of a part of a type, after its annotations.
fn class_type_part(parser: &mut Parser) {
    if !parser.at(SyntaxKind::Identifier) {
        parser.missing(Expected::Type);
        return;
    }
    name_part(parser);
    if parser.at(SyntaxKind::Lt) {
        type_arguments(parser);
    }
}

/// Some words cannot name a type from the version on that gave each a meaning (JLS 3.9). javac's
/// parser refuses one that stands alone as a type, or with brackets. It accepts one with type
/// arguments, one that is a part of a longer name, and one before brackets with an annotation.
fn no_restricted_name(parser: &mut Parser) {
    let is_accepted = parser.nth_at(1, SyntaxKind::Lt)
        || parser.nth_at(1, SyntaxKind::Dot)
        || (at_annotation(parser, 1)
            && parser.nth_at(annotations_end(parser, 1), SyntaxKind::LBracket));
    if is_accepted {
        return;
    }
    if let Some(word) = restricted_type_name(parser) {
        parser.invalid(parser.range(), Rule::RestrictedTypeName(word));
    }
}

/// The name in a declaration of a type or of a type parameter (JLS 3.9). The words that cannot stand as
/// a type cannot name one either.
pub(crate) fn type_name(parser: &mut Parser) {
    if !parser.at(SyntaxKind::Identifier) {
        parser.missing(Expected::Name);
        return;
    }
    if let Some(word) = restricted_type_name(parser) {
        parser.invalid(parser.range(), Rule::RestrictedTypeName(word));
    }
    name_part(parser);
}

/// `<T, U extends A & B>` (JLS 8.1.2). A `<` is next.
pub(crate) fn type_parameters(parser: &mut Parser) {
    let node = parser.start();
    let stop = list_end(parser);
    parser.bump_any();
    if parser.at(SyntaxKind::Gt) {
        parser.missing(Expected::Name);
    }
    list(
        parser,
        SyntaxKind::Gt,
        stop,
        &Items {
            starts: |parser| parser.at(SyntaxKind::Identifier) || at_annotation(parser, 0),
            item: &type_parameter,
            expected: Expected::Name,
            may_end_in_comma: false,
        },
    );
    parser.expect(SyntaxKind::Gt);
    node.finish(parser, SyntaxKind::TypeParameters);
}

/// `@A T extends B & C` (JLS 4.4). As in javac's parser, any type may be a bound.
fn type_parameter(parser: &mut Parser) {
    let node = parser.start();
    annotations(parser);
    type_name(parser);
    if parser.at(SyntaxKind::ExtendsKw) {
        let bound = parser.start();
        parser.bump(SyntaxKind::ExtendsKw);
        loop {
            if type_(parser).is_none() {
                parser.missing(Expected::Type);
            }
            if !parser.eat(SyntaxKind::Amp) {
                break;
            }
        }
        bound.finish(parser, SyntaxKind::TypeBound);
    }
    node.finish(parser, SyntaxKind::TypeParameter);
}

/// The word that the next token spells, when the file's version does not have it as the name of a
/// type.
pub(crate) fn restricted_type_name(parser: &Parser) -> Option<SyntaxKind> {
    let word = parser.keyword()?;
    let first = match word {
        SyntaxKind::VarKw => JavaVersion::JAVA_10,
        SyntaxKind::YieldKw => JavaVersion::JAVA_14,
        SyntaxKind::RecordKw => JavaVersion::JAVA_16,
        SyntaxKind::SealedKw | SyntaxKind::PermitsKw => JavaVersion::JAVA_17,
        _ => return None,
    };
    (parser.version() >= first).then_some(word)
}

/// `.B` after a primitive type or an array type, which have no member types. No production has it
/// (JLS 4.3), and javac's parser accepts it.
fn member_of_no_class(parser: &mut Parser) {
    let is_part = parser.at(SyntaxKind::Dot)
        && (parser.nth_at(1, SyntaxKind::Identifier) || at_annotation(parser, 1));
    if !is_part {
        return;
    }
    parser.invalid(parser.range(), Rule::MemberOfNoClass);
    parser.error_node(|parser| {
        while parser.eat(SyntaxKind::Dot) {
            annotations(parser);
            class_type_part(parser);
        }
        dimensions(parser);
    });
}

/// `<B>` after an array type, as in `A[]<B>`. No production has it (JLS 10.1), and javac's parser
/// accepts it after an array of a class without arguments.
fn arguments_of_an_array(parser: &mut Parser) {
    if !parser.at(SyntaxKind::Lt) {
        return;
    }
    parser.invalid(parser.range(), Rule::ArgumentsOfAnArray);
    parser.error_node(|parser| {
        type_arguments(parser);
        dimensions(parser);
    });
}

/// Whether `.class` starts at a token (JLS 15.8.2).
pub(crate) fn at_class(parser: &Parser, ahead: usize) -> bool {
    parser.nth_at(ahead, SyntaxKind::Dot) && parser.nth_at(ahead + 1, SyntaxKind::ClassKw)
}

/// Whether a pair of brackets is next, with any annotations before it.
pub(crate) fn at_dimension(parser: &Parser) -> bool {
    parser.nth_at(annotations_end(parser, 0), SyntaxKind::LBracket)
}

/// Pairs of brackets (JLS 4.3), as children of the node that is open. Gives whether there are any.
pub(crate) fn dimensions(parser: &mut Parser) -> bool {
    let is_there = at_dimension(parser);
    let mut progress = Parser::progress();
    while at_dimension(parser) && progress.goes_on(parser) {
        let node = parser.start();
        annotations(parser);
        parser.bump(SyntaxKind::LBracket);
        parser.expect(SyntaxKind::RBracket);
        node.finish(parser, SyntaxKind::Dimension);
    }
    is_there
}

/// The class in a `new` (JLS 15.9), which may end in `<>`. Gives where that is. As in javac's parser,
/// any word that is a name may stand here. In another object it is a name with no dot.
pub(crate) fn created_class(parser: &mut Parser, is_inner: bool) -> Option<TextRange> {
    let node = parser.start();
    let mut inferred = None;
    loop {
        let part = parser.start();
        annotations(parser);
        if parser.at(SyntaxKind::Identifier) {
            name_part(parser);
        } else {
            parser.missing(Expected::Type);
        }
        if parser.at(SyntaxKind::Lt) && parser.nth_at(1, SyntaxKind::Gt) {
            inferred = Some(parser.range());
            let node = parser.start();
            parser.bump(SyntaxKind::Lt);
            parser.bump(SyntaxKind::Gt);
            node.finish(parser, SyntaxKind::TypeArguments);
        } else if parser.at(SyntaxKind::Lt) {
            if is_inner {
                explicit_type_arguments(parser);
            } else {
                // javac's parser takes a wildcard here, and javac refuses it later (JLS 15.9).
                type_arguments(parser);
            }
        }
        part.finish(parser, SyntaxKind::ClassTypePart);
        if is_inner || !parser.at(SyntaxKind::Dot) {
            break;
        }
        if inferred.is_some() {
            parser.missing(Expected::Token(SyntaxKind::LParen));
        }
        parser.bump(SyntaxKind::Dot);
    }
    node.finish(parser, SyntaxKind::ClassType);
    inferred
}

/// The primitive type of the elements of a new array (JLS 15.10.1), without brackets.
pub(crate) fn created_primitive(parser: &mut Parser) {
    let node = parser.start();
    annotations(parser);
    parser.bump_any();
    node.finish(parser, SyntaxKind::PrimitiveType);
}

/// `<A, B>` (JLS 4.5.1). A `<` is next.
///
/// They end at the `>` that the table of closers has, whatever is before that, because the grammar looks
/// past type arguments through that table.
pub(crate) fn type_arguments(parser: &mut Parser) {
    type_argument_list(parser, true);
}

/// `<A, B>` that a method, a constructor or the class of an inner object gets, where no wildcard is one
/// (JLS 8.8.7.1, 15.9, 15.12 and 15.13). A `<` is next.
pub(crate) fn explicit_type_arguments(parser: &mut Parser) {
    type_argument_list(parser, false);
}

fn type_argument_list(parser: &mut Parser, has_wildcards: bool) {
    let node = parser.start();
    let stop = list_end(parser);
    let end = parser.closer(0).map(|tokens| parser.position() + tokens);
    parser.bump(SyntaxKind::Lt);
    if parser.at(SyntaxKind::Gt) {
        parser.missing(Expected::Type);
    }
    list(
        parser,
        SyntaxKind::Gt,
        stop,
        &Items {
            starts: |parser| at_type(parser) || parser.at(SyntaxKind::Question),
            item: &|parser| type_argument(parser, has_wildcards),
            expected: Expected::Type,
            may_end_in_comma: false,
        },
    );
    if let Some(end) = end {
        parser.skip_to(end, Expected::Token(SyntaxKind::Gt));
    }
    if parser.at(SyntaxKind::GtEq) {
        // javac's parser takes it for a `>` and a `=`, which no production has after a type.
        parser.invalid(parser.range(), Rule::TypeArgumentsBeforeEquals);
    } else {
        parser.expect(SyntaxKind::Gt);
    }
    node.finish(parser, SyntaxKind::TypeArguments);
}

/// A type or a wildcard (JLS 4.5.1). javac's parser takes any type here, a primitive one and `void`
/// included.
fn type_argument(parser: &mut Parser, may_be_wildcard: bool) {
    if !parser.nth_at(annotations_end(parser, 0), SyntaxKind::Question) {
        type_(parser);
        return;
    }
    let node = parser.start();
    annotations(parser);
    if !may_be_wildcard {
        parser.invalid(parser.range(), Rule::ExplicitWildcard);
    }
    parser.bump(SyntaxKind::Question);
    if parser.at_set(token_sets::BOUND_KEYWORD) {
        parser.bump_any();
        if type_(parser).is_none() {
            parser.missing(Expected::Type);
        }
    }
    node.finish(parser, SyntaxKind::Wildcard);
}

#[cfg(test)]
mod tests;
