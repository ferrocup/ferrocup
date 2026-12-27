//! Lambda expressions (JLS 15.27).

use std::cell::Cell;

use ferrocup_java_syntax::{SyntaxKind, TokenSet};
use ferrocup_java_version::JavaVersion;

use super::annotations::annotations_end;
use super::declarations::{MODIFIERS, modifiers, variable_arity};
use super::expressions::expression;
use super::members::{at_receiver, receiver, unnamed_brackets, unnamed_variable};
use super::patterns::are_comparisons;
use super::statements::block;
use super::types::{at_type, dimensions, restricted_type_name, scan_name, scan_type, type_};
use super::{Items, bracketed, name_part};
use crate::Construct;
use crate::errors::{Expected, Rule};
use crate::parser::{Finished, Label, Parser};

/// Whether a lambda starts at the next token: a name or parentheses with a `->` after them. In the
/// label of a `switch`, that `->` ends the label, unless the parentheses can only be of parameters or
/// more is open than the label (JLS 14.11.1).
pub(crate) fn at_lambda(parser: &Parser) -> bool {
    let is_outside = matches!(parser.label(), Label::Constant | Label::Guard);
    if parser.at(SyntaxKind::Identifier) {
        return !is_outside && parser.nth_at(1, SyntaxKind::Arrow);
    }
    parser.at(SyntaxKind::LParen)
        && parser
            .closer(0)
            .is_some_and(|closer| parser.nth_at(closer + 1, SyntaxKind::Arrow))
        && (!is_outside
            || has_no_names_alone(parser)
            || parser.nth_at(1, SyntaxKind::Identifier) && parser.nth_at(2, SyntaxKind::Comma))
}

/// Whether the parentheses that are next can only hold the parameters of a lambda, and there are none or
/// the first has a type.
fn has_no_names_alone(parser: &Parser) -> bool {
    const AFTER_TYPE: TokenSet = TokenSet::new(&[SyntaxKind::Identifier, SyntaxKind::Ellipsis]);
    let is_constant = matches!(parser.label(), Label::Constant | Label::InConstant);
    let has_annotated_arity = !is_constant
        && scan_type(parser, 1).is_some_and(|end| {
            // `(A @B ... c)` (JLS 8.4.1).
            parser.nth_at(annotations_end(parser, end), SyntaxKind::Ellipsis)
        });
    if has_annotated_arity {
        return true;
    }
    let modifier = if is_constant {
        // `(@A final B c) -> d` is read as parentheses there, and gets the errors of those.
        1
    } else {
        annotations_end(parser, 1)
    };
    parser.nth_at(1, SyntaxKind::RParen)
        || parser.nth_at_set(modifier, MODIFIERS)
        || scan_type(parser, 1).is_some_and(|end| {
            // `(a < b ? c > d ? 1 : 2 : 3)` starts with comparisons and no type. javac takes `(a < b & c > d)`
            // before a `->` for parameters, for a name and the end come after what looks like a type.
            parser.nth_at_set(end, AFTER_TYPE)
                && (parser.nth_at(end + 1, SyntaxKind::RParen) || !are_comparisons(parser, 1, end))
        })
}

/// Whether the lambda that is next may not stand where it is, in the label of a `switch`. No constant has
/// one (JLS 15.29). A guard is any expression (JLS 14.11.1), but javac's parser takes no lambda in it whose
/// parameters are names alone.
fn is_forbidden(parser: &Parser) -> bool {
    match parser.label() {
        Label::None => false,
        Label::Constant | Label::InConstant => true,
        Label::Guard | Label::InGuard => {
            !parser.at(SyntaxKind::LParen) || !has_no_names_alone(parser)
        }
    }
}

/// `a -> b` or `(int a, int b) -> {}` (JLS 15.27). [`at_lambda`] says yes.
pub(crate) fn lambda(parser: &mut Parser) -> Option<Finished> {
    if is_forbidden(parser) {
        parser.invalid(parser.range(), Rule::LambdaInLabel);
    }
    let node = parser.start();
    if parser.at(SyntaxKind::LParen) {
        parameters(parser);
    } else {
        inferred_parameter(parser);
    }
    parser.expect(SyntaxKind::Arrow);
    parser.with_label(Label::None, |parser| {
        if parser.at(SyntaxKind::LBrace) {
            block(parser);
        } else if expression(parser).is_none() {
            parser.missing(Expected::Expression);
        }
    });
    node.finish(parser, SyntaxKind::LambdaExpr)
}

/// How a parameter of a lambda is written. All of one lambda are written in one way (JLS 15.27.1).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// Only its name.
    Name,
    /// With `var`, from the version on that has it.
    Var,
    Typed,
}

/// `(a, b)` or `(int a, int b)` (JLS 15.27.1). A `(` is next.
fn parameters(parser: &mut Parser) {
    let form = Cell::new(None);
    let node = parser.start();
    bracketed(
        parser,
        SyntaxKind::RParen,
        &Items {
            starts: |parser| at_type(parser) || parser.at_set(MODIFIERS),
            item: &|parser| {
                let start = parser.range();
                let this = parameter(parser, form.get().is_none());
                if form.get().is_some_and(|first| first != this) {
                    parser.invalid(start, Rule::MixedLambdaParameters);
                }
                form.set(form.get().or(Some(this)));
            },
            expected: Expected::Type,
            may_end_in_comma: false,
        },
    );
    node.finish(parser, SyntaxKind::LambdaParameters);
}

fn at_end_of_parameter(parser: &Parser, ahead: usize) -> bool {
    parser.nth_at(ahead, SyntaxKind::Comma) || parser.nth_at(ahead, SyntaxKind::RParen)
}

/// `a`, `final int a`, `A... b` or `var a` (JLS 15.27.1).
fn parameter(parser: &mut Parser, is_first: bool) -> Form {
    if parser.at(SyntaxKind::Identifier) && at_end_of_parameter(parser, 1) {
        inferred_parameter(parser);
        return Form::Name;
    }
    if parser.at(SyntaxKind::Identifier)
        && scan_name(parser, 0).is_some_and(|end| at_end_of_parameter(parser, end))
    {
        // `a.b` is no name of a parameter, and the javac of some versions takes it.
        let node = parser.start();
        receiver(parser, false, None);
        node.finish(parser, SyntaxKind::InferredParameter);
        return Form::Name;
    }
    let node = parser.start();
    let place = parser.range();
    let modifiers = modifiers(parser);
    if modifiers.count > usize::from(modifiers.is_final) {
        parser.invalid(place, Rule::ModifierOfParameter);
    }
    let is_void = parser.at(SyntaxKind::VoidKw);
    if is_void && is_first && modifiers.count == 0 && parser.version() == JavaVersion::JAVA_8 {
        // javac's parser takes it anywhere else, and from Java 9 on there too, as it does for a method.
        parser.missing(Expected::Type);
    }
    let is_inferred = parameter_type(parser);
    let arity = parser.range();
    let is_variable = variable_arity(parser, is_void);
    if at_receiver(parser) {
        receiver(parser, false, None);
    } else if parser.at(SyntaxKind::Identifier) {
        parameter_name(parser);
        unnamed_brackets_after(parser);
    } else {
        parser.missing(Expected::Name);
    }
    let brackets = parser.range();
    // As in javac's parser, brackets with an annotation may stand there.
    if is_variable && parser.at(SyntaxKind::LBracket) {
        parser.invalid(brackets, Rule::VariableArityWithBrackets);
    }
    let has_brackets = dimensions(parser);
    if is_inferred && (is_variable || has_brackets) {
        let range = if is_variable { arity } else { brackets };
        parser.invalid(range, Rule::InferredWithBrackets);
    }
    if is_variable && parser.at(SyntaxKind::Comma) {
        parser.invalid(arity, Rule::VariableArityNotLast);
    }
    node.finish(parser, SyntaxKind::Parameter);
    if is_inferred { Form::Var } else { Form::Typed }
}

/// The type of a parameter, or `var` (JLS 15.27.1). Gives whether it is `var`.
fn parameter_type(parser: &mut Parser) -> bool {
    let is_var = restricted_type_name(parser) == Some(SyntaxKind::VarKw);
    if is_var && parser.nth_at(1, SyntaxKind::LBracket) {
        parser.invalid(parser.range(), Rule::InferredWithBrackets);
    }
    let is_class = parser.nth_at(1, SyntaxKind::Lt)
        || parser.nth_at(1, SyntaxKind::Dot)
        || parser.nth_at(1, SyntaxKind::LBracket)
        || parser.nth_at(1, SyntaxKind::At)
            && parser.nth_at(annotations_end(parser, 1), SyntaxKind::LBracket);
    if is_var && !is_class {
        // Java 8 and 9 have a class of that name here, and only Java 10 has neither.
        parser.needs_version(Construct::VarLambdaParameter);
        let node = parser.start();
        parser.bump(SyntaxKind::VarKw);
        node.finish(parser, SyntaxKind::VarType);
        return true;
    }
    if type_(parser).is_none() {
        parser.missing(Expected::Type);
    }
    false
}

/// `a` before a `->`, or in parentheses there.
fn inferred_parameter(parser: &mut Parser) {
    let node = parser.start();
    parameter_name(parser);
    node.finish(parser, SyntaxKind::InferredParameter);
}

/// The name of a parameter, or `_`. A name or `_` is next. No version before 22 takes `_` here, not even
/// Java 8, where it is a name elsewhere (JLS 15.27.1 in the edition for Java 8).
fn parameter_name(parser: &mut Parser) {
    if parser.at(SyntaxKind::Underscore) {
        unnamed_variable(parser);
        return;
    }
    if parser.version() == JavaVersion::JAVA_8 && parser.name() == "_" {
        parser.needs_version(Construct::UnnamedVariable);
    }
    name_part(parser);
}

fn unnamed_brackets_after(parser: &mut Parser) {
    if parser.is_after(SyntaxKind::Underscore) {
        unnamed_brackets(parser);
    }
}
