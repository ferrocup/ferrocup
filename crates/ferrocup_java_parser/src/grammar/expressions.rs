//! Expressions (JLS 15).

use ferrocup_java_lexer::{NumberError, floating_value, integer_value};
use ferrocup_java_syntax::{SyntaxKind, TokenSet, token_sets};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use super::annotations::{annotations, annotations_end, at_annotation};
use super::declarations::class_body;
use super::lambdas::{at_lambda, lambda};
use super::members::{Body, BodyKind, variable_initializer};
use super::patterns::type_test;
use super::statements::switch_parts;
use super::types::{
    at_class, at_type_of_reference, created_class, created_primitive, dimensions,
    explicit_type_arguments, scan_dimensions, scan_name, scan_type, scan_type_or_name, type_,
    type_arguments, unchecked_type,
};
use super::{Items, bracketed, name_part};
use crate::Construct;
use crate::errors::{Expected, Rule};
use crate::parser::{Finished, Label, Marker, Parser};

/// The tokens that start an expression, whatever comes after them.
const EXPRESSION_START: TokenSet = token_sets::LITERAL
    .union(token_sets::PREFIX_OPERATOR)
    .with(SyntaxKind::Identifier)
    .with(SyntaxKind::LParen)
    .with(SyntaxKind::ThisKw)
    .with(SyntaxKind::SuperKw)
    .with(SyntaxKind::NewKw)
    .with(SyntaxKind::SwitchKw)
    // The type arguments of `<A>this()`.
    .with(SyntaxKind::Lt);

/// What can come after `(a)` when that is a cast (JLS 15.16). A `+` or a `-` there adds or subtracts.
const CAST_OPERAND_START: TokenSet = token_sets::LITERAL
    .union(token_sets::PRIMITIVE_TYPE_KEYWORD)
    .with(SyntaxKind::VoidKw)
    .with(SyntaxKind::Identifier)
    .with(SyntaxKind::LParen)
    .with(SyntaxKind::ThisKw)
    .with(SyntaxKind::SuperKw)
    .with(SyntaxKind::NewKw)
    .with(SyntaxKind::SwitchKw)
    .with(SyntaxKind::Bang)
    .with(SyntaxKind::Tilde);

/// Whether an expression starts at the next token.
pub(crate) fn at_expression(parser: &Parser) -> bool {
    // The annotations are those of a type before a `::`.
    parser.at_set(EXPRESSION_START) || at_annotation(parser, 0) || at_keyword_type(parser)
}

/// Whether a class literal or a method reference starts at the next token with a keyword, as in
/// `int[].class` and `int[]::new`.
fn at_keyword_type(parser: &Parser) -> bool {
    const KEYWORD: TokenSet = token_sets::PRIMITIVE_TYPE_KEYWORD.with(SyntaxKind::VoidKw);
    parser.at_set(KEYWORD)
        && (at_type_of_reference(parser, 0, false)
            || scan_type(parser, 0).is_some_and(|end| at_class(parser, end)))
}

/// What an expression that was read is, for the places that take only some.
#[derive(Clone, Copy, Default)]
pub(crate) struct Expression {
    /// Whether it can be a statement (JLS 14.8).
    pub(crate) is_statement: bool,
    /// Whether it names a variable or a field (JLS 14.20.3). As in javac's parser, `this` and a class
    /// literal do.
    pub(crate) is_variable: bool,
    /// Where the `this` or `super` is, if it calls a constructor (JLS 8.8.7.1).
    pub(crate) constructor_call: Option<TextRange>,
}

impl Expression {
    const VARIABLE: Self = Self {
        is_statement: false,
        is_variable: true,
        constructor_call: None,
    };
    const STATEMENT: Self = Self {
        is_statement: true,
        is_variable: false,
        constructor_call: None,
    };

    fn call_of_constructor(range: TextRange) -> Self {
        Self {
            constructor_call: Some(range),
            ..Self::STATEMENT
        }
    }
}

/// An expression and its node, which another may be put around. Code that is nested too deeply has no
/// node.
struct Operand {
    node: Option<Finished>,
    is: Expression,
}

impl Operand {
    fn new(node: Option<Finished>) -> Self {
        Self::of(node, Expression::default())
    }

    fn of(node: Option<Finished>, is: Expression) -> Self {
        Self { node, is }
    }

    /// Starts the node around it.
    fn wrap(self, parser: &mut Parser) -> Marker {
        match self.node {
            Some(node) => parser.wrap(node),
            None => parser.start(),
        }
    }
}

/// An expression (JLS 15.2). Reads nothing when none starts here.
pub(crate) fn expression(parser: &mut Parser) -> Option<Expression> {
    Some(assignment(parser)?.is)
}

/// An expression that is no assignment (JLS 15.25). Reads nothing when none starts here.
pub(crate) fn conditional_expression(parser: &mut Parser) -> Option<Expression> {
    Some(conditional(parser)?.is)
}

/// Reports that an expression is missing, when none was read.
fn need(parser: &mut Parser, operand: Option<&Operand>) {
    if operand.is_none() {
        parser.missing(Expected::Expression);
    }
}

/// `(a, b)` (JLS 15.12). A `(` is next.
pub(crate) fn arguments(parser: &mut Parser) {
    let node = parser.start();
    let items = Items {
        starts: at_expression,
        item: &|parser| {
            if expression(parser).is_none() {
                parser.missing(Expected::Expression);
            }
        },
        expected: Expected::Expression,
        may_end_in_comma: false,
    };
    parser.with_label(Label::None, |parser| {
        bracketed(parser, SyntaxKind::RParen, &items);
    });
    node.finish(parser, SyntaxKind::Arguments);
}

/// `a = b` (JLS 15.26). As in javac's parser, any expression may stand before the operator.
fn assignment(parser: &mut Parser) -> Option<Operand> {
    let target = conditional(parser)?;
    let operator = assignment_operator(parser);
    if operator == 0 {
        return Some(target);
    }
    let node = target.wrap(parser);
    for _ in 0..operator {
        parser.bump_any();
    }
    let value = assignment(parser);
    need(parser, value.as_ref());
    let node = node.finish(parser, SyntaxKind::AssignExpr);
    Some(Operand::of(node, Expression::STATEMENT))
}

/// How many tokens the operator is that assigns, or 0. The lexer never joins a `>` with what is before
/// it.
fn assignment_operator(parser: &Parser) -> usize {
    let angles = angles(parser);
    if angles == 0 {
        // A `>=` alone compares.
        let is_it = parser.at_set(token_sets::ASSIGNMENT_OPERATOR);
        return usize::from(is_it && !parser.at(SyntaxKind::GtEq));
    }
    let is_joined = parser.is_joined(angles - 1);
    if is_joined && angles < 3 && parser.nth_at(angles, SyntaxKind::GtEq) {
        angles + 1
    } else {
        0
    }
}

/// How many `>` are next with nothing between them, up to 3.
fn angles(parser: &Parser) -> usize {
    if !parser.at(SyntaxKind::Gt) {
        return 0;
    }
    let mut count = 1;
    while count < 3 && parser.is_joined(count - 1) && parser.nth_at(count, SyntaxKind::Gt) {
        count += 1;
    }
    count
}

/// `a ? b : c` (JLS 15.25).
fn conditional(parser: &mut Parser) -> Option<Operand> {
    let condition = binary(parser, Precedence::LOWEST)?;
    if !parser.at(SyntaxKind::Question) {
        return Some(condition);
    }
    let node = condition.wrap(parser);
    parser.bump(SyntaxKind::Question);
    let when_true = parser.inside(assignment);
    need(parser, when_true.as_ref());
    if parser.expect(SyntaxKind::Colon) {
        let when_false = conditional(parser);
        need(parser, when_false.as_ref());
    }
    Some(Operand::new(
        node.finish(parser, SyntaxKind::ConditionalExpr),
    ))
}

/// How closely an operator between two operands holds them (JLS 15.17 to 15.24).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Precedence(u8);

impl Precedence {
    const LOWEST: Self = Self(1);

    fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

/// The operator between two operands that is next, and how many tokens it is.
fn binary_operator(parser: &Parser) -> Option<(Precedence, usize)> {
    let precedence = match parser.kind() {
        SyntaxKind::PipePipe => 1,
        SyntaxKind::AmpAmp => 2,
        SyntaxKind::Pipe => 3,
        SyntaxKind::Caret => 4,
        SyntaxKind::Amp => 5,
        SyntaxKind::EqEq | SyntaxKind::BangEq => 6,
        SyntaxKind::Lt | SyntaxKind::LtEq | SyntaxKind::GtEq | SyntaxKind::InstanceofKw => 7,
        SyntaxKind::Gt => {
            if assignment_operator(parser) > 0 {
                return None;
            }
            let angles = angles(parser);
            return Some((Precedence(if angles == 1 { 7 } else { 8 }), angles));
        }
        SyntaxKind::LtLt => 8,
        SyntaxKind::Plus | SyntaxKind::Minus => 9,
        SyntaxKind::Star | SyntaxKind::Slash | SyntaxKind::Percent => 10,
        _ => return None,
    };
    Some((Precedence(precedence), 1))
}

/// Operands with operators of a precedence or a higher one between them (JLS 15.17 to 15.24). A run of
/// one precedence is one node.
fn binary(parser: &mut Parser, lowest: Precedence) -> Option<Operand> {
    let mut left = unary(parser)?;
    while let Some((precedence, _)) = binary_operator(parser)
        && precedence >= lowest
    {
        let node = left.wrap(parser);
        if parser.at(SyntaxKind::InstanceofKw) {
            parser.bump(SyntaxKind::InstanceofKw);
            type_test(parser);
            left = Operand::new(node.finish(parser, SyntaxKind::InstanceofExpr));
            operator_after_type_test(parser, precedence);
            continue;
        }
        while let Some((another, tokens)) = binary_operator(parser)
            && another == precedence
            && !parser.at(SyntaxKind::InstanceofKw)
        {
            for _ in 0..tokens {
                parser.bump_any();
            }
            let right = binary(parser, precedence.next());
            need(parser, right.as_ref());
        }
        left = Operand::new(node.finish(parser, SyntaxKind::BinaryExpr));
    }
    Some(left)
}

/// Reports an operator right after a type test that no production has there: one that holds its operands
/// more closely (JLS 15.20.2), or that assigns to the test (JLS 15.26). A newer javac's parser applies it
/// to the test. An older one takes it for a part of the type, which it refuses later, and refuses a `>=`
/// with nothing between it and the `>` of the type.
fn operator_after_type_test(parser: &mut Parser, test: Precedence) {
    let is_early = parser.version() < JavaVersion::JAVA_15;
    let is_closer = parser.version() < JavaVersion::JAVA_14
        && binary_operator(parser).is_some_and(|(next, _)| next > test);
    let is_assignment = is_early && assignment_operator(parser) > 0 && !parser.at(SyntaxKind::Eq);
    let is_split = is_early && parser.at(SyntaxKind::GtEq) && parser.is_joined_to(SyntaxKind::Gt);
    if is_closer || is_assignment || is_split {
        parser.invalid(parser.range(), Rule::OperatorAfterTypeTest);
    }
}

/// `-a`, `(A) b`, or what has no operator before it (JLS 15.15 and 15.16).
fn unary(parser: &mut Parser) -> Option<Operand> {
    let mut nodes = Vec::new();
    // A number right after a `-` may be the smallest of its type (JLS 3.10.1).
    let mut is_after_minus = false;
    loop {
        if parser.at_set(token_sets::PREFIX_OPERATOR) {
            let node = parser.start();
            is_after_minus = parser.at(SyntaxKind::Minus);
            let is = if parser.at_set(token_sets::STEP_OPERATOR) {
                Expression::STATEMENT
            } else {
                Expression::default()
            };
            parser.bump_any();
            nodes.push((node, SyntaxKind::PrefixExpr, is));
        } else if parser.at(SyntaxKind::LParen) && !at_lambda(parser) && at_cast(parser) {
            let node = parser.start();
            parser.bump(SyntaxKind::LParen);
            cast_type(parser);
            parser.expect(SyntaxKind::RParen);
            is_after_minus = false;
            nodes.push((node, SyntaxKind::CastExpr, Expression::default()));
        } else {
            break;
        }
    }
    let mut operand = if parser.at(SyntaxKind::SwitchKw) {
        Some(switch_expression(parser))
    } else {
        postfix(parser, is_after_minus)
    };
    while let Some((node, kind, is)) = nodes.pop() {
        need(parser, operand.as_ref());
        operand = Some(Operand::of(node.finish(parser, kind), is));
    }
    operand
}

/// Whether the parentheses that are next are a cast (JLS 15.16). They hold a type, or several with `&`
/// between them. When none of them shows by its end that it is no expression, the token after the
/// parentheses says.
fn at_cast(parser: &Parser) -> bool {
    let mut first = 1;
    let mut is_certain = false;
    loop {
        let word = annotations_end(parser, first);
        let is_primitive = parser.nth_at_set(word, token_sets::PRIMITIVE_TYPE_KEYWORD);
        let is_void = parser.nth_at(word, SyntaxKind::VoidKw);
        let end = if !is_void {
            scan_type_or_name(parser, first)
        } else if parser.version() > JavaVersion::JAVA_8 {
            // The javac of Java 8 takes no such cast. That of each later version finds it after parsing.
            Some(word + 1)
        } else {
            None
        };
        let Some(end) = end else {
            return false;
        };
        is_certain |=
            parser.nth_at(end - 1, SyntaxKind::Gt) || parser.nth_at(end - 1, SyntaxKind::RBracket);
        if parser.nth_at(end, SyntaxKind::Amp) {
            first = end + 1;
            continue;
        }
        is_certain |= is_primitive || is_void;
        return parser.nth_at(end, SyntaxKind::RParen)
            && (is_certain || parser.nth_at_set(end + 1, CAST_OPERAND_START));
    }
}

/// `A` or `A & B` in a cast (JLS 15.16).
fn cast_type(parser: &mut Parser) {
    let first = type_(parser);
    if !parser.at(SyntaxKind::Amp) {
        return;
    }
    let node = match first {
        Some(first) => parser.wrap(first),
        None => parser.start(),
    };
    while parser.eat(SyntaxKind::Amp) {
        if type_(parser).is_none() {
            parser.missing(Expected::Type);
        }
    }
    node.finish(parser, SyntaxKind::IntersectionType);
}

/// What may come before the next step of a chain.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    /// Nothing but names with dots between them, which could name a class.
    Name,
    /// `super`, which is no value of its own.
    Super,
    Other,
}

/// Whether annotations and then an index are next. javac's parser reads them after most expressions, and
/// forgets them. No production has them (JLS 15.10.3).
fn at_annotated_index(parser: &Parser) -> bool {
    parser.at(SyntaxKind::At) && parser.nth_at(annotations_end(parser, 0), SyntaxKind::LBracket)
}

/// An expression with the selections, calls and array accesses after it, and then `++` and `--` (JLS 15.8
/// to 15.14).
fn postfix(parser: &mut Parser, is_after_minus: bool) -> Option<Operand> {
    const STEP: TokenSet = token_sets::STEP_OPERATOR
        .with(SyntaxKind::Dot)
        .with(SyntaxKind::LBracket)
        .with(SyntaxKind::ColonColon);
    let is_annotated = at_annotation(parser, 0) && {
        let end = annotations_end(parser, 0);
        let is_type = at_type_of_reference(parser, end, true);
        if !is_type {
            parser.invalid(parser.range(), Rule::AnnotatedExpression);
            parser.error_node(annotations);
        }
        is_type
    };
    let (chain, mut is, mut before) =
        if parser.at(SyntaxKind::SuperKw) && !parser.nth_at(1, SyntaxKind::LParen) {
            let chain = parser.start();
            let start = parser.start();
            parser.bump(SyntaxKind::SuperKw);
            start.finish(parser, SyntaxKind::SuperExpr);
            need_step(parser);
            (chain, Expression::default(), Before::Super)
        } else if is_annotated || at_type_of_reference(parser, 0, false) {
            // No other node holds a type alone. The chain is opened first, so that the type is in it, or
            // is not read, where the code is nested too deeply.
            let chain = parser.start();
            unchecked_type(parser);
            if !parser.at_foreseen(SyntaxKind::ColonColon) {
                parser.missing(Expected::Token(SyntaxKind::ColonColon));
            }
            (chain, Expression::default(), Before::Other)
        } else {
            let is_name = parser.at(SyntaxKind::Identifier) && !at_lambda(parser);
            let start = primary(parser, is_after_minus)?;
            if !parser.at_set(STEP) && !at_annotated_index(parser) {
                return Some(start);
            }
            let is = start.is;
            // A call and a class literal start with a name too.
            let before = if is_name && !parser.is_after(SyntaxKind::RParen) && !is_literal(parser) {
                Before::Name
            } else {
                Before::Other
            };
            (start.wrap(parser), is, before)
        };
    loop {
        if parser.at(SyntaxKind::Dot) {
            (is, before) = selection(parser, before);
        } else if parser.at(SyntaxKind::LBracket) || at_annotated_index(parser) {
            let node = parser.start();
            if !parser.at(SyntaxKind::LBracket) {
                parser.invalid(parser.range(), Rule::AnnotatedIndex);
                parser.error_node(annotations);
            }
            in_square_brackets(parser);
            node.finish(parser, SyntaxKind::IndexStep);
            (is, before) = (Expression::default(), Before::Other);
        } else if parser.at(SyntaxKind::ColonColon) {
            method_reference(parser);
            (is, before) = (Expression::default(), Before::Other);
            if is_annotated && parser.at_set(STEP) {
                parser.invalid(parser.range(), Rule::AnnotatedExpression);
            }
        } else {
            break;
        }
    }
    while parser.at_set(token_sets::STEP_OPERATOR) {
        let node = parser.start();
        parser.bump_any();
        node.finish(parser, SyntaxKind::PostfixStep);
        is = Expression::STATEMENT;
    }
    Some(Operand::of(chain.finish(parser, SyntaxKind::ChainExpr), is))
}

/// Whether what was just read is a class literal.
fn is_literal(parser: &Parser) -> bool {
    parser.is_after(SyntaxKind::ClassKw)
}

/// Reports `super` with nothing after it (JLS 15.11.2, 15.12 and 15.13).
fn need_step(parser: &mut Parser) {
    if !parser.at(SyntaxKind::Dot) && !parser.at(SyntaxKind::ColonColon) {
        parser.missing(Expected::Token(SyntaxKind::Dot));
    }
}

/// `::<A>b` or `::new` (JLS 15.13). A `::` is next.
fn method_reference(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::ColonColon);
    if parser.at(SyntaxKind::Lt) {
        explicit_type_arguments(parser);
    }
    if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
    } else if !parser.eat(SyntaxKind::NewKw) {
        parser.missing(Expected::Name);
    }
    node.finish(parser, SyntaxKind::MethodRefStep);
}

/// `switch (a) { case b -> c; }` with a value (JLS 15.28). A `switch` is next.
fn switch_expression(parser: &mut Parser) -> Operand {
    parser.needs_version(Construct::SwitchExpression);
    let node = parser.start();
    parser.bump(SyntaxKind::SwitchKw);
    parser.with_label(Label::None, |parser| switch_parts(parser, true));
    Operand::new(node.finish(parser, SyntaxKind::SwitchExpr))
}

/// A `.` in a chain, with what it selects. A `.` is next. Gives what the chain is with it.
fn selection(parser: &mut Parser, before: Before) -> (Expression, Before) {
    let node = parser.start();
    parser.bump(SyntaxKind::Dot);
    let mut result = (Expression::default(), Before::Other);
    let kind = match parser.kind() {
        SyntaxKind::ThisKw => {
            if before != Before::Name {
                parser.invalid(parser.range(), Rule::NotAfterAClass);
            }
            parser.bump(SyntaxKind::ThisKw);
            result.0 = Expression::VARIABLE;
            SyntaxKind::ThisStep
        }
        SyntaxKind::SuperKw if parser.nth_at(1, SyntaxKind::LParen) => {
            result.0 = constructor_call(parser, before);
            SyntaxKind::ConstructorCallStep
        }
        SyntaxKind::SuperKw => {
            if before != Before::Name {
                parser.invalid(parser.range(), Rule::NotAfterAClass);
            }
            parser.bump(SyntaxKind::SuperKw);
            need_step(parser);
            result.1 = Before::Super;
            SyntaxKind::SuperStep
        }
        SyntaxKind::NewKw => {
            if before == Before::Super {
                parser.missing(Expected::Name);
            }
            creation(parser, true);
            result.0 = Expression::STATEMENT;
            SyntaxKind::NewStep
        }
        SyntaxKind::Lt => {
            let name = parser.closer(0).map(|closer| closer + 1);
            let is_field = name.is_some_and(|name| {
                parser.nth_at(name, SyntaxKind::Identifier)
                    && !parser.nth_at(name + 1, SyntaxKind::LParen)
            });
            if is_field {
                parser.invalid(parser.range(), Rule::TypeArgumentsWithoutCall);
                parser.error_node(type_arguments);
                if parser.at_foreseen(SyntaxKind::Identifier) {
                    name_part(parser);
                } else {
                    parser.missing(Expected::Name);
                }
                if at_class(parser, 0) {
                    // It has the error above already.
                    parser.error_node(|parser| {
                        parser.bump(SyntaxKind::Dot);
                        parser.bump(SyntaxKind::ClassKw);
                    });
                }
                if before == Before::Name {
                    result.1 = Before::Name;
                }
                SyntaxKind::FieldStep
            } else {
                explicit_type_arguments(parser);
                if parser.at(SyntaxKind::SuperKw) {
                    result.0 = constructor_call(parser, before);
                    SyntaxKind::ConstructorCallStep
                } else {
                    result.0 = named_call(parser);
                    SyntaxKind::CallStep
                }
            }
        }
        SyntaxKind::Identifier if parser.nth_at(1, SyntaxKind::LParen) => {
            result.0 = named_call(parser);
            SyntaxKind::CallStep
        }
        SyntaxKind::Identifier => {
            name_part(parser);
            result.0 = Expression::VARIABLE;
            if before == Before::Name {
                result.1 = Before::Name;
            }
            SyntaxKind::FieldStep
        }
        _ => {
            parser.missing(Expected::Name);
            SyntaxKind::FieldStep
        }
    };
    node.finish(parser, kind);
    result
}

/// `b(c)` in `a.b(c)` and `a.<A>b(c)` (JLS 15.12), as children of the node that is open.
fn named_call(parser: &mut Parser) -> Expression {
    if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
    } else {
        parser.missing(Expected::Name);
    }
    if parser.at(SyntaxKind::LParen) {
        arguments(parser);
    }
    Expression::STATEMENT
}

/// `super(b)` after `a.` (JLS 8.8.7.1), as children of the node that is open.
fn constructor_call(parser: &mut Parser, before: Before) -> Expression {
    let keyword = parser.range();
    if before == Before::Super {
        parser.missing(Expected::Name);
    }
    parser.bump_any();
    if parser.at(SyntaxKind::LParen) {
        arguments(parser);
    } else {
        parser.missing(Expected::Token(SyntaxKind::LParen));
    }
    Expression::call_of_constructor(keyword)
}

/// What a chain starts with, but for `super` and the type of a method reference (JLS 15.8). Reads nothing
/// when it does not start here.
fn primary(parser: &mut Parser, is_after_minus: bool) -> Option<Operand> {
    if at_lambda(parser) {
        return Some(Operand::new(lambda(parser)));
    }
    match parser.kind() {
        SyntaxKind::Identifier => return Some(name_or_call(parser)),
        SyntaxKind::LParen => {
            let node = parser.start();
            parser.in_brackets(|parser, end| {
                parser.bump(SyntaxKind::LParen);
                let inside = parser.inside(assignment);
                need(parser, inside.as_ref());
                if let Some(end) = end {
                    parser.skip_to(end, Expected::Token(SyntaxKind::RParen));
                }
                parser.expect(SyntaxKind::RParen);
            });
            return Some(Operand::new(node.finish(parser, SyntaxKind::ParenExpr)));
        }
        SyntaxKind::ThisKw if !parser.nth_at(1, SyntaxKind::LParen) => {
            let node = parser.start();
            parser.bump(SyntaxKind::ThisKw);
            let node = node.finish(parser, SyntaxKind::ThisExpr);
            return Some(Operand::of(node, Expression::VARIABLE));
        }
        SyntaxKind::ThisKw | SyntaxKind::SuperKw | SyntaxKind::Lt => {
            let node = parser.start();
            if parser.at(SyntaxKind::Lt) {
                explicit_type_arguments(parser);
            }
            let is = if parser.at_set(token_sets::CONSTRUCTOR_KEYWORD) {
                constructor_call(parser, Before::Other)
            } else {
                parser.missing(Expected::Token(SyntaxKind::ThisKw));
                Expression::STATEMENT
            };
            let node = node.finish(parser, SyntaxKind::ConstructorCallExpr);
            return Some(Operand::of(node, is));
        }
        SyntaxKind::NewKw => return Some(creation(parser, false)),
        _ => {}
    }
    if parser.at_set(token_sets::LITERAL) {
        no_number_out_of_range(parser, is_after_minus);
        let node = parser.start();
        parser.bump_any();
        return Some(Operand::new(node.finish(parser, SyntaxKind::LiteralExpr)));
    }
    if at_keyword_type(parser) {
        return Some(class_literal(parser));
    }
    None
}

/// Reports a number that its type has no value for (JLS 3.10.1 and 3.10.2).
fn no_number_out_of_range(parser: &mut Parser, is_after_minus: bool) {
    let result = match parser.kind() {
        SyntaxKind::IntLiteral | SyntaxKind::LongLiteral => {
            integer_value(parser.written()).map(|_| ())
        }
        SyntaxKind::FloatLiteral | SyntaxKind::DoubleLiteral => {
            floating_value(parser.written()).map(|_| ())
        }
        _ => return,
    };
    match result {
        // The lexer has reported one that is no number.
        Ok(()) | Err(NumberError::NotANumber) => {}
        Err(NumberError::OnlyAfterMinus) if is_after_minus => {}
        Err(error) => parser.invalid(parser.range(), Rule::Number(error)),
    }
}

/// `a`, `a(b)`, or a class literal such as `a.b[].class` (JLS 6.5, 15.12 and 15.8.2). A name is next.
fn name_or_call(parser: &mut Parser) -> Operand {
    const IN_TYPE: TokenSet =
        TokenSet::new(&[SyntaxKind::Dot, SyntaxKind::LBracket, SyntaxKind::At]);
    if parser.nth_at_set(1, IN_TYPE)
        && let Some(name) = scan_name(parser, 0)
        && let end = scan_dimensions(parser, name)
        && (end > name || at_class(parser, end))
    {
        return class_literal(parser);
    }
    let node = parser.start();
    let is_call = parser.nth_at(1, SyntaxKind::LParen);
    if is_call && parser.at(SyntaxKind::YieldKw) && parser.version() >= JavaVersion::JAVA_14 {
        parser.invalid(parser.range(), Rule::CallOfYield);
    }
    name_part(parser);
    if is_call {
        arguments(parser);
        let node = node.finish(parser, SyntaxKind::CallExpr);
        return Operand::of(node, Expression::STATEMENT);
    }
    Operand::of(
        node.finish(parser, SyntaxKind::NameExpr),
        Expression::VARIABLE,
    )
}

/// `int[].class` (JLS 15.8.2). A type is next.
fn class_literal(parser: &mut Parser) -> Operand {
    let node = parser.start();
    let start = parser.range();
    let annotated = scan_type(parser, 0)
        .is_some_and(|end| (0..end).any(|ahead| parser.nth_at(ahead, SyntaxKind::At)));
    // The javac of Java 8 takes them on the brackets of a primitive type.
    let is_taken = parser.version() == JavaVersion::JAVA_8 && !parser.at(SyntaxKind::Identifier);
    unchecked_type(parser);
    if annotated && !is_taken {
        parser.invalid(start, Rule::AnnotatedClassLiteral);
    }
    if at_class(parser, 0) {
        parser.bump(SyntaxKind::Dot);
        parser.bump(SyntaxKind::ClassKw);
    } else {
        parser.missing(Expected::Token(SyntaxKind::Dot));
    }
    Operand::of(
        node.finish(parser, SyntaxKind::ClassLiteralExpr),
        Expression::VARIABLE,
    )
}

/// `new A(b) {}` or `new int[1]` (JLS 15.9 and 15.10.1). A `new` is next. After a `.` it is the object of
/// an inner class, and no array.
fn creation(parser: &mut Parser, is_inner: bool) -> Operand {
    parser.with_label(Label::None, |parser| created(parser, is_inner))
}

fn created(parser: &mut Parser, is_inner: bool) -> Operand {
    let node = parser.start();
    parser.bump(SyntaxKind::NewKw);
    // An array has none, so what comes after them is read as an object.
    let mut has_arguments = false;
    if parser.at(SyntaxKind::Lt) {
        if !is_inner && at_array_after_arguments(parser) {
            parser.invalid(parser.range(), Rule::ArrayWithTypeArguments);
            parser.error_node(type_arguments);
        } else {
            explicit_type_arguments(parser);
            has_arguments = true;
        }
    }
    let name = annotations_end(parser, 0);
    let may_be_array = !is_inner && !has_arguments;
    if may_be_array && parser.nth_at_set(name, token_sets::PRIMITIVE_TYPE_KEYWORD) {
        created_primitive(parser);
        array_creation(parser);
        let kind = SyntaxKind::ArrayCreationExpr;
        return Operand::new(node.finish(parser, kind));
    }
    let inferred = created_class(parser, is_inner);
    if may_be_array && parser.nth_at(annotations_end(parser, 0), SyntaxKind::LBracket) {
        if let Some(inferred) = inferred {
            parser.invalid(inferred, Rule::ArrayOfInferred);
        }
        array_creation(parser);
        let kind = SyntaxKind::ArrayCreationExpr;
        return Operand::new(node.finish(parser, kind));
    }
    if parser.at(SyntaxKind::LParen) {
        arguments(parser);
        if parser.at(SyntaxKind::LBrace) {
            if let Some(inferred) = inferred {
                parser.needs_version_at(inferred, Construct::InferredAnonymousClass);
            }
            // A class without a name is an inner class (JLS 15.9.5).
            let body = Body {
                kind: BodyKind::Class,
                name: None,
                is_inner: true,
            };
            class_body(parser, &body);
        }
    } else {
        parser.missing(Expected::Token(SyntaxKind::LParen));
    }
    let node = node.finish(parser, SyntaxKind::NewExpr);
    Operand::of(node, Expression::STATEMENT)
}

/// Whether the type arguments that are next stand before the elements of a new array, which take none
/// (JLS 15.10.1).
fn at_array_after_arguments(parser: &Parser) -> bool {
    let Some(closer) = parser.closer(0) else {
        return false;
    };
    let name = annotations_end(parser, closer + 1);
    if parser.nth_at_set(name, token_sets::PRIMITIVE_TYPE_KEYWORD) {
        return true;
    }
    scan_type(parser, name).is_some_and(|end| {
        parser.nth_at(end - 1, SyntaxKind::RBracket)
            || parser.nth_at(annotations_end(parser, end), SyntaxKind::LBracket)
    })
}

/// `[a]`, as children of the node that is open. A `[` is next.
fn in_square_brackets(parser: &mut Parser) {
    parser.in_brackets(|parser, end| {
        parser.bump(SyntaxKind::LBracket);
        let inside = parser.inside(assignment);
        need(parser, inside.as_ref());
        if let Some(end) = end {
            parser.skip_to(end, Expected::Token(SyntaxKind::RBracket));
        }
        parser.expect(SyntaxKind::RBracket);
    });
}

/// `[1][]` or `[] {a}` after the type of the elements of a new array (JLS 15.10.1), as children of the
/// node that is open.
fn array_creation(parser: &mut Parser) {
    let first = parser.range();
    let mut has_length = false;
    let mut progress = Parser::progress();
    loop {
        let bracket = annotations_end(parser, 0);
        let is_it = parser.nth_at(bracket, SyntaxKind::LBracket)
            && !parser.nth_at(bracket + 1, SyntaxKind::RBracket);
        if !is_it || !progress.goes_on(parser) {
            break;
        }
        let node = parser.start();
        annotations(parser);
        in_square_brackets(parser);
        node.finish(parser, SyntaxKind::DimensionExpr);
        has_length = true;
    }
    let has_brackets = dimensions(parser);
    if parser.at(SyntaxKind::LBrace) && (has_length || has_brackets) {
        if has_length {
            parser.invalid(parser.range(), Rule::ArrayWithLengthAndValues);
        }
        variable_initializer(parser);
    } else if !has_length && has_brackets {
        parser.invalid(first, Rule::ArrayWithoutLength);
    } else if !has_length {
        parser.missing(Expected::Token(SyntaxKind::LBracket));
    }
}
