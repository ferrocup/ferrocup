//! The members of classes and interfaces (JLS 8.2 and 9.2): fields, methods, constructors and
//! initializers. A member that is a declaration of a type is in `declarations`.

use ferrocup_java_syntax::{SyntaxKind, TokenSet};
use ferrocup_text::TextRange;

use super::annotations::{annotations, at_element_value, element_value};
use super::declarations::{
    DECLARATION_START, MODIFIERS, Modifiers, Place, at_declaration, at_type_declaration, modifiers,
    modifiers_end, type_declaration, variable_arity,
};
use super::expressions::{at_expression, expression};
use super::statements::{block, constructor_body};
use super::types::{
    at_dimension, at_type, dimensions, restricted_before_annotated_bracket, scan_type_or_name,
    thrown_type, type_, type_parameters,
};
use super::{Items, bracketed, name, name_part};
use crate::Construct;
use crate::errors::{Expected, Rule};
use crate::parser::{Marker, Parser};

/// What the members of a body need to know of the declaration that has it.
pub(crate) struct Body {
    pub(crate) kind: BodyKind,
    /// The name of the class, which is that of its constructors. The body of a constant of an enum
    /// belongs to a class without one.
    pub(crate) name: Option<String>,
    /// Whether the class is an inner class (JLS 8.1.3).
    pub(crate) is_inner: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyKind {
    /// Of a class or an enum.
    Class,
    /// The class that a compact source file declares without a word (JLS 8.1.8).
    File,
    Interface,
    AnnotationInterface,
    Record,
}

impl BodyKind {
    /// Whether it is an interface, of either kind (JLS 9.1).
    pub(crate) const fn is_of_interface(self) -> bool {
        matches!(self, Self::Interface | Self::AnnotationInterface)
    }
}

/// The tokens that can start a member and nothing inside one, and those that end one.
const MEMBER_END: TokenSet = DECLARATION_START
    .with(SyntaxKind::Semi)
    .with(SyntaxKind::RBrace);

/// Declarations up to a `}`, as children of the node that is open.
pub(crate) fn members(parser: &mut Parser, body: &Body) {
    let mut progress = Parser::progress();
    while !parser.at(SyntaxKind::RBrace) && progress.goes_on(parser) {
        if at_member(parser) {
            member(parser, body);
        } else if !parser.eat(SyntaxKind::Semi) {
            parser.skip_until(MEMBER_END, Expected::Declaration);
            // It ends what was skipped, and does not stand alone.
            parser.eat(SyntaxKind::Semi);
        }
    }
}

fn at_member(parser: &Parser) -> bool {
    parser.at(SyntaxKind::LBrace)
        || parser.at(SyntaxKind::Lt)
        || at_type(parser)
        || at_declaration(parser)
}

/// A member of a class or of an interface (JLS 8.1.7 and 9.1.5). [`at_member`] says yes.
fn member(parser: &mut Parser, body: &Body) {
    let node = parser.start();
    let modifiers = modifiers(parser);
    if at_type_declaration(parser, Place::Member(body)) {
        type_declaration(parser, node, modifiers, Place::Member(body));
        return;
    }
    if parser.at(SyntaxKind::LBrace) {
        initializer(parser, node, modifiers, body);
        return;
    }
    field_or_method(parser, node, modifiers, body);
}

/// Whether a field or a method starts at the next token, outside every class (JLS 7.3), after any modifiers.
pub(crate) fn at_member_of_file(parser: &Parser) -> bool {
    const NAME: TokenSet = TokenSet::new(&[SyntaxKind::Identifier, SyntaxKind::Underscore]);
    let first = modifiers_end(parser, 0);
    if parser.nth_at(first, SyntaxKind::Lt) {
        return true;
    }
    let is_method_without_type = parser.nth_at(first, SyntaxKind::Identifier)
        && parser.nth_at(first + 1, SyntaxKind::LParen)
        && parser
            .closer(first + 1)
            .is_some_and(|closer| parser.nth_at(closer + 1, SyntaxKind::LBrace));
    is_method_without_type
        || scan_type_or_name(parser, first).is_some_and(|end| parser.nth_at_set(end, NAME))
}

/// A field, a method or a constructor, after its modifiers (JLS 8.3, 8.4 and 8.8).
pub(crate) fn field_or_method(
    parser: &mut Parser,
    node: Marker,
    modifiers: Modifiers,
    body: &Body,
) {
    let is_generic = parser.at(SyntaxKind::Lt);
    if is_generic {
        type_parameters(parser);
    }
    if parser.at(SyntaxKind::Identifier) {
        if parser.nth_at(1, SyntaxKind::LParen) && body.kind == BodyKind::File {
            // It has no name to have a constructor of.
            no_method_without_type(parser, body);
            method(parser, node, modifiers, body, false);
            return;
        }
        if parser.nth_at(1, SyntaxKind::LParen) {
            constructor(parser, node, body);
            return;
        }
        if body.kind == BodyKind::Record && parser.nth_at(1, SyntaxKind::LBrace) {
            no_method_without_type(parser, body);
            name_part(parser);
            block(parser);
            node.finish(parser, SyntaxKind::CompactConstructorDecl);
            return;
        }
    }
    if is_generic {
        // The annotations of a method that has type parameters may come after them (JLS 8.4).
        annotations(parser);
    }
    if !at_type(parser) {
        parser.missing(if is_generic {
            Expected::Type
        } else {
            Expected::Declaration
        });
        node.finish(parser, SyntaxKind::Error);
        return;
    }
    let restricted = restricted_before_annotated_bracket(parser);
    let is_void = parser.at(SyntaxKind::VoidKw);
    type_(parser);
    let is_method = is_generic || is_void || parser.nth_at(1, SyntaxKind::LParen);
    if is_method {
        method(parser, node, modifiers, body, is_void);
        return;
    }
    if let Some((range, rule, true)) = restricted {
        parser.invalid(range, rule);
    }
    if body.kind == BodyKind::Record && modifiers.is_static.is_none() {
        parser.invalid(parser.range(), Rule::InstanceFieldInRecord);
    }
    let names = if body.kind.is_of_interface() {
        Names::Constant
    } else {
        Names::Field
    };
    let found = declarators(parser, names);
    if let Some((range, rule, false)) = restricted
        && (found.brackets.is_some() || found.others.is_some())
    {
        parser.invalid(range, rule);
    }
    // Whether a final field with a value is a constant, which an inner class may have had before,
    // takes names to say (JLS 8.1.3).
    if !(modifiers.is_final && found.all_have_values) {
        no_static_in_inner_class(parser, modifiers.is_static, body);
    }
    end_of_member(parser, Expected::Token(SyntaxKind::Semi));
    node.finish(parser, SyntaxKind::FieldDecl);
}

/// Reports a `static` member of an inner class before Java 16 (JLS 8.1.3), by the token that shows
/// it. The javac of those versions finds it after parsing.
pub(crate) fn no_static_in_inner_class(
    parser: &mut Parser,
    shown_by: Option<TextRange>,
    body: &Body,
) {
    if let Some(range) = shown_by
        && body.is_inner
    {
        parser.needs_version_at(range, Construct::StaticMemberOfInnerClass);
    }
}

/// The `;` that ends a member. When something else is there, it is left out up to the next `;` or
/// member.
fn end_of_member(parser: &mut Parser, expected: Expected) {
    if !parser.eat(SyntaxKind::Semi) {
        parser.missing(expected);
        parser.skip_until(MEMBER_END, expected);
        parser.eat(SyntaxKind::Semi);
    }
}

/// `{}` or `static {}`, after the modifiers (JLS 8.6 and 8.7). A `{` is next.
fn initializer(parser: &mut Parser, node: Marker, modifiers: Modifiers, body: &Body) {
    let has_others = modifiers.annotations > 0 || modifiers.count > 1;
    if has_others || (modifiers.count == 1 && modifiers.is_static.is_none()) {
        parser.invalid(parser.range(), Rule::ModifierOfInitializer);
    } else if body.kind.is_of_interface() {
        parser.invalid(parser.range(), Rule::InitializerInInterface);
    } else if body.kind == BodyKind::Record && modifiers.is_static.is_none() {
        parser.invalid(parser.range(), Rule::InitializerInRecord);
    }
    no_static_in_inner_class(parser, modifiers.is_static, body);
    block(parser);
    node.finish(parser, SyntaxKind::Initializer);
}

/// Reports a name without a type before it, unless it is the name of the class that the body belongs
/// to. As in javac's parser, an interface has no constructor either.
fn no_method_without_type(parser: &mut Parser, body: &Body) {
    let is_constructor = !body.kind.is_of_interface()
        && body
            .name
            .as_ref()
            .is_some_and(|name| *name == parser.name());
    if !is_constructor {
        parser.invalid(parser.range(), Rule::MethodWithoutType);
    }
}

/// `A(int b) {}`, after what comes before the name (JLS 8.8). A name and a `(` are next.
fn constructor(parser: &mut Parser, node: Marker, body: &Body) {
    no_method_without_type(parser, body);
    name_part(parser);
    parameters(parser);
    throws_clause(parser);
    if parser.at(SyntaxKind::LBrace) {
        constructor_body(parser);
    } else {
        method_body(parser);
    }
    node.finish(parser, SyntaxKind::ConstructorDecl);
}

/// `int a(int b) {}` from its name on (JLS 8.4 and 9.4).
fn method(parser: &mut Parser, node: Marker, modifiers: Modifiers, body: &Body, is_void: bool) {
    if body.kind == BodyKind::Interface
        && let Some(private) = modifiers.is_private
    {
        parser.needs_version_at(private, Construct::PrivateInterfaceMethod);
    }
    no_static_in_inner_class(parser, modifiers.is_static, body);
    if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
    } else {
        parser.missing(Expected::Name);
    }
    if parser.at(SyntaxKind::LParen) {
        parameters(parser);
    } else {
        parser.missing(Expected::Token(SyntaxKind::LParen));
    }
    if !is_void {
        dimensions(parser);
    }
    throws_clause(parser);
    method_body(parser);
    node.finish(parser, SyntaxKind::MethodDecl);
}

/// The end of a method or of a constructor: a block, or a `;` with the default value of an element of an annotation before it (JLS 8.4.7 and
/// 9.6.2).
fn method_body(parser: &mut Parser) {
    if parser.at(SyntaxKind::LBrace) {
        block(parser);
        return;
    }
    if parser.at(SyntaxKind::DefaultKw) {
        let node = parser.start();
        parser.bump(SyntaxKind::DefaultKw);
        if at_element_value(parser) {
            element_value(parser);
        } else {
            parser.missing(Expected::ElementValue);
        }
        node.finish(parser, SyntaxKind::DefaultValue);
        end_of_member(parser, Expected::Token(SyntaxKind::Semi));
        return;
    }
    if !parser.eat(SyntaxKind::Semi) {
        parser.missing(Expected::MethodBody);
        parser.skip_until(MEMBER_END.with(SyntaxKind::LBrace), Expected::MethodBody);
        if parser.at(SyntaxKind::LBrace) {
            block(parser);
        } else {
            parser.eat(SyntaxKind::Semi);
        }
    }
}

/// `throws A, B` (JLS 8.4.6), if it is there.
fn throws_clause(parser: &mut Parser) {
    if !parser.at(SyntaxKind::ThrowsKw) {
        return;
    }
    let node = parser.start();
    parser.bump(SyntaxKind::ThrowsKw);
    loop {
        thrown_type(parser);
        if !parser.eat(SyntaxKind::Comma) {
            break;
        }
    }
    node.finish(parser, SyntaxKind::ThrowsClause);
}

/// Which declaration the names of variables are in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Names {
    Field,
    /// A field of an interface, which is a constant (JLS 9.3).
    Constant,
    Local,
    /// A resource of a `try` (JLS 14.20.3).
    Resource,
}

/// What the names in a declaration of variables are like.
pub(crate) struct Declarators {
    pub(crate) has_value: bool,
    all_have_values: bool,
    /// Where the first brackets right after a name are.
    pub(crate) brackets: Option<TextRange>,
    /// Where the first `,` is.
    pub(crate) others: Option<TextRange>,
}

/// `a, b[] = c` in a declaration of variables (JLS 8.3 and 14.4), as children of the node that is
/// open.
pub(crate) fn declarators(parser: &mut Parser, names: Names) -> Declarators {
    let mut found = Declarators {
        has_value: false,
        all_have_values: true,
        brackets: None,
        others: None,
    };
    loop {
        let node = parser.start();
        let mut needs_value = matches!(names, Names::Constant | Names::Resource);
        if parser.at(SyntaxKind::Underscore) && matches!(names, Names::Local | Names::Resource) {
            unnamed_variable(parser);
            unnamed_brackets(parser);
            needs_value |= parser.version() >= Construct::UnnamedVariable.first_version();
        } else if parser.at(SyntaxKind::Identifier) {
            name_part(parser);
        } else {
            parser.missing(Expected::Name);
        }
        if parser.at(SyntaxKind::LBracket) {
            found.brackets.get_or_insert(parser.range());
        }
        dimensions(parser);
        if parser.eat(SyntaxKind::Eq) {
            found.has_value = true;
            if at_initializer(parser) {
                variable_initializer(parser);
            } else {
                parser.missing(Expected::Initializer);
            }
        } else {
            found.all_have_values = false;
            // One in the header of a `for` over a collection gets its values there (JLS 14.4).
            if needs_value && (names != Names::Local || !parser.at(SyntaxKind::Colon)) {
                parser.missing(Expected::Token(SyntaxKind::Eq));
            }
        }
        node.finish(parser, SyntaxKind::VariableDeclarator);
        if names == Names::Resource || !parser.at(SyntaxKind::Comma) {
            return found;
        }
        found.others.get_or_insert(parser.range());
        parser.bump(SyntaxKind::Comma);
    }
}

/// `_` where a variable has a name (JLS 14.4, JEP 456). At Java 8 it is a name, and no such token.
pub(crate) fn unnamed_variable(parser: &mut Parser) {
    parser.needs_version(Construct::UnnamedVariable);
    parser.bump(SyntaxKind::Underscore);
}

/// Reports brackets right after a variable that has no name (JLS 14.4). As in javac's parser, brackets
/// with an annotation may stand there.
pub(crate) fn unnamed_brackets(parser: &mut Parser) {
    let has_it = parser.version() >= Construct::UnnamedVariable.first_version();
    if has_it && parser.at(SyntaxKind::LBracket) {
        parser.invalid(parser.range(), Rule::UnnamedWithBrackets);
    }
}

fn at_initializer(parser: &Parser) -> bool {
    parser.at(SyntaxKind::LBrace) || at_expression(parser)
}

/// An expression, or the values of an array in braces (JLS 8.3 and 10.6). [`at_initializer`] says yes.
pub(crate) fn variable_initializer(parser: &mut Parser) {
    if !parser.at(SyntaxKind::LBrace) {
        expression(parser);
        return;
    }
    let node = parser.start();
    bracketed(
        parser,
        SyntaxKind::RBrace,
        &Items {
            starts: at_initializer,
            item: &variable_initializer,
            expected: Expected::Expression,
            // One may even stand alone.
            may_end_in_comma: true,
        },
    );
    node.finish(parser, SyntaxKind::ArrayInitializer);
}

/// `(A this, int b)` (JLS 8.4.1). A `(` is next.
fn parameters(parser: &mut Parser) {
    let node = parser.start();
    bracketed(
        parser,
        SyntaxKind::RParen,
        &Items {
            starts: |parser| at_type(parser) || parser.at_set(MODIFIERS),
            item: &parameter,
            expected: Expected::Type,
            may_end_in_comma: false,
        },
    );
    node.finish(parser, SyntaxKind::Parameters);
}

/// `final int a`, `A... b` or `int c[]`, and as the first one `A this` (JLS 8.4 and 8.4.1).
fn parameter(parser: &mut Parser) {
    let is_first = parser.is_after(SyntaxKind::LParen);
    let node = parser.start();
    let place = parser.range();
    let modifiers = modifiers(parser);
    if modifiers.count > usize::from(modifiers.is_final) {
        parser.invalid(place, Rule::ModifierOfParameter);
    }
    let is_void = parser.at(SyntaxKind::VoidKw);
    if type_(parser).is_none() {
        parser.missing(Expected::Type);
    }
    let arity = parser.range();
    let is_variable = variable_arity(parser, is_void);
    if at_receiver(parser) {
        let kind = receiver(parser, is_first, is_variable.then_some(arity));
        node.finish(parser, kind);
        return;
    }
    if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
    } else {
        parser.missing(Expected::Name);
    }
    // As in javac's parser, brackets with an annotation may stand there.
    if is_variable && parser.at(SyntaxKind::LBracket) {
        parser.invalid(parser.range(), Rule::VariableArityWithBrackets);
    }
    dimensions(parser);
    if is_variable && parser.at(SyntaxKind::Comma) {
        parser.invalid(arity, Rule::VariableArityNotLast);
    }
    node.finish(parser, SyntaxKind::Parameter);
}

/// Whether a receiver is next, after its type: `this`, or a name with a `.` in it.
pub(crate) fn at_receiver(parser: &Parser) -> bool {
    parser.at(SyntaxKind::ThisKw)
        || (parser.at(SyntaxKind::Identifier) && parser.nth_at(1, SyntaxKind::Dot))
}

/// `this` or `A.this` (JLS 8.4), as children of the node that is open. Takes where a `...` is, and
/// gives which kind the node is: with an error in it, a parameter like another.
pub(crate) fn receiver(
    parser: &mut Parser,
    is_first: bool,
    arity: Option<TextRange>,
) -> SyntaxKind {
    let mut last = 0;
    while !parser.nth_at(last, SyntaxKind::ThisKw)
        && parser.nth_at(last + 1, SyntaxKind::Dot)
        && parser.nth_at_set(last + 2, RECEIVER_PART)
    {
        last += 2;
    }
    let ends_in_this =
        parser.nth_at(last, SyntaxKind::ThisKw) && !parser.nth_at(last + 1, SyntaxKind::Dot);
    let mistake = if !ends_in_this {
        Some((parser.range(), Rule::ReceiverWithoutThis))
    } else if !is_first {
        Some((parser.range(), Rule::ReceiverNotFirst))
    } else {
        arity.map(|range| (range, Rule::ReceiverAsArray))
    };
    if let Some((range, rule)) = mistake {
        parser.invalid(range, rule);
        parser.error_node(|parser| {
            while parser.at_set(RECEIVER_PART) || parser.at(SyntaxKind::Dot) {
                parser.bump_any();
            }
        });
        return SyntaxKind::Parameter;
    }
    if name(parser) {
        parser.bump(SyntaxKind::Dot);
    }
    parser.bump(SyntaxKind::ThisKw);
    let brackets = parser.range();
    if at_dimension(parser) {
        parser.invalid(brackets, Rule::ReceiverAsArray);
        parser.error_node(|parser| {
            dimensions(parser);
        });
    }
    SyntaxKind::ReceiverParameter
}

/// What is between the dots of a receiver.
const RECEIVER_PART: TokenSet = TokenSet::new(&[
    SyntaxKind::Identifier,
    SyntaxKind::Underscore,
    SyntaxKind::ThisKw,
]);
