//! Annotations (JLS 9.7).

use ferrocup_java_syntax::SyntaxKind;

use super::expressions::{at_expression, conditional_expression};
use super::{Items, bracketed, name, name_part};
use crate::errors::Expected;
use crate::parser::{Label, Parser};

/// Whether an annotation starts at a token. `@interface` declares a type.
pub(crate) fn at_annotation(parser: &Parser, ahead: usize) -> bool {
    parser.nth_at(ahead, SyntaxKind::At) && !parser.nth_at(ahead + 1, SyntaxKind::InterfaceKw)
}

/// Which token comes after the annotations that start at one. Without any, it is that token itself.
pub(crate) fn annotations_end(parser: &Parser, start: usize) -> usize {
    let mut end = start;
    while at_annotation(parser, end) && parser.nth_at(end + 1, SyntaxKind::Identifier) {
        end += 2;
        while parser.nth_at(end, SyntaxKind::Dot) && parser.nth_at(end + 1, SyntaxKind::Identifier)
        {
            end += 2;
        }
        if parser.nth_at(end, SyntaxKind::LParen) {
            let Some(closer) = parser.closer(end) else {
                break;
            };
            end = closer + 1;
        }
    }
    end
}

/// Any number of annotations, as children of the node that is open.
pub(crate) fn annotations(parser: &mut Parser) {
    while at_annotation(parser, 0) {
        annotation(parser);
    }
}

/// `@A` (JLS 9.7.2), `@A(b)` (9.7.3) and `@A(b = c)` (9.7.1).
fn annotation(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::At);
    if !name(parser) {
        parser.missing(Expected::Name);
    }
    if parser.at(SyntaxKind::LParen) {
        let arguments = parser.start();
        let items = Items {
            starts: |parser| at_element_value(parser) || at_element_name(parser),
            item: &annotation_argument,
            expected: Expected::ElementValue,
            may_end_in_comma: false,
        };
        parser.with_label(Label::None, |parser| {
            bracketed(parser, SyntaxKind::RParen, &items);
        });
        arguments.finish(parser, SyntaxKind::AnnotationArguments);
    }
    node.finish(parser, SyntaxKind::Annotation);
}

fn at_element_name(parser: &Parser) -> bool {
    parser.at(SyntaxKind::Identifier) && parser.nth_at(1, SyntaxKind::Eq)
}

/// `b = c` or `c` (JLS 9.7.1 and 9.7.3). As javac's parser does, this takes any mix of the two.
fn annotation_argument(parser: &mut Parser) {
    if !at_element_name(parser) {
        element_value(parser);
        return;
    }
    let node = parser.start();
    name_part(parser);
    parser.bump(SyntaxKind::Eq);
    if at_element_value(parser) {
        element_value(parser);
    } else {
        parser.missing(Expected::ElementValue);
    }
    node.finish(parser, SyntaxKind::ElementPair);
}

/// Whether the value of an element of an annotation starts at the next token.
pub(crate) fn at_element_value(parser: &Parser) -> bool {
    parser.at(SyntaxKind::LBrace) || at_annotation(parser, 0) || at_expression(parser)
}

/// An expression that assigns nothing, an annotation, or several of them in braces (JLS 9.7.1).
pub(crate) fn element_value(parser: &mut Parser) {
    if parser.at(SyntaxKind::LBrace) {
        let node = parser.start();
        bracketed(
            parser,
            SyntaxKind::RBrace,
            &Items {
                starts: at_element_value,
                item: &element_value,
                expected: Expected::ElementValue,
                // One may even stand alone.
                may_end_in_comma: true,
            },
        );
        node.finish(parser, SyntaxKind::ElementArray);
    } else if at_annotation(parser, 0) {
        annotation(parser);
    } else {
        conditional_expression(parser);
    }
}
