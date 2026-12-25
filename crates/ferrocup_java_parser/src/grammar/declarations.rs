//! Declarations of classes and interfaces (JLS 8 and 9).

use ferrocup_java_syntax::{SyntaxKind, TokenSet};
use ferrocup_java_version::JavaVersion;

use super::annotations::{annotations, annotations_end, at_annotation};
use super::expressions::arguments;
use super::types::{at_type, type_, type_name, type_parameters};
use super::{Items, bracketed, list, name, name_part};
use crate::Construct;
use crate::errors::{Expected, Rule};
use crate::parser::{Marker, Parser};

/// The words that are modifiers wherever they stand.
const MODIFIERS: TokenSet = TokenSet::new(&[
    SyntaxKind::PublicKw,
    SyntaxKind::ProtectedKw,
    SyntaxKind::PrivateKw,
    SyntaxKind::AbstractKw,
    SyntaxKind::StaticKw,
    SyntaxKind::FinalKw,
    SyntaxKind::StrictfpKw,
    SyntaxKind::DefaultKw,
    SyntaxKind::SynchronizedKw,
    SyntaxKind::NativeKw,
    SyntaxKind::TransientKw,
    SyntaxKind::VolatileKw,
]);

/// The tokens that start a declaration of a type or the modifiers of one, wherever they stand.
pub(crate) const DECLARATION_START: TokenSet = MODIFIERS
    .with(SyntaxKind::At)
    .with(SyntaxKind::ClassKw)
    .with(SyntaxKind::InterfaceKw)
    .with(SyntaxKind::EnumKw);

/// What modifiers say that a declaration needs to know.
#[derive(Clone, Copy, Default)]
pub(crate) struct Modifiers {
    is_sealed: bool,
    /// Whether an annotation comes first.
    starts_with_annotation: bool,
    /// Whether there is any that is no annotation.
    has_keyword: bool,
}

/// Whether a declaration of a type starts at the next token, or a modifier.
pub(crate) fn at_declaration(parser: &Parser) -> bool {
    parser.at_set(DECLARATION_START) || at_sealed(parser) || at_record(parser)
}

/// Whether `record` starts a declaration here. It is a name unless a name comes after it.
fn at_record(parser: &Parser) -> bool {
    parser.at(SyntaxKind::RecordKw) && parser.nth_at(1, SyntaxKind::Identifier)
}

/// Whether `sealed` or `non-sealed` is a modifier here. Each is one only before what may come between
/// it and the keyword of a declaration, as javac's parser has it: no `record`, and no `@interface`
/// after `sealed`.
fn at_sealed(parser: &Parser) -> bool {
    const AFTER: TokenSet = TokenSet::new(&[
        SyntaxKind::PublicKw,
        SyntaxKind::ProtectedKw,
        SyntaxKind::PrivateKw,
        SyntaxKind::AbstractKw,
        SyntaxKind::StaticKw,
        SyntaxKind::FinalKw,
        SyntaxKind::StrictfpKw,
        SyntaxKind::ClassKw,
        SyntaxKind::InterfaceKw,
        SyntaxKind::EnumKw,
        SyntaxKind::SealedKw,
        SyntaxKind::NonSealedKw,
    ]);
    if parser.at(SyntaxKind::SealedKw) {
        // Before javac tried sealed classes out, `sealed @A []` was a type.
        let is_type = parser.version() < JavaVersion::JAVA_15
            && parser.nth_at(annotations_end(parser, 1), SyntaxKind::LBracket);
        parser.nth_at_set(1, AFTER) || (at_annotation(parser, 1) && !is_type)
    } else {
        parser.at(SyntaxKind::NonSealedKw)
            && (parser.nth_at_set(3, AFTER) || parser.nth_at(3, SyntaxKind::At))
    }
}

/// The modifiers of a declaration, in any order (JLS 8.1.1, 8.3.1 and 8.4.3). There may be none.
pub(crate) fn modifiers(parser: &mut Parser) -> Modifiers {
    let mut found = Modifiers {
        starts_with_annotation: at_annotation(parser, 0),
        ..Modifiers::default()
    };
    let mut seen = TokenSet::default();
    let node = parser.start();
    loop {
        if at_annotation(parser, 0) {
            // One may be there twice, which only its declaration can forbid (JLS 9.7.5).
            annotations(parser);
            continue;
        }
        let kind = if at_sealed(parser) {
            parser.needs_version(Construct::SealedClass);
            if parser.at(SyntaxKind::SealedKw) {
                SyntaxKind::SealedKw
            } else {
                SyntaxKind::NonSealedKw
            }
        } else if parser.at_set(MODIFIERS) {
            parser.kind()
        } else {
            break;
        };
        if seen.contains(kind) {
            parser.invalid(parser.range(), Rule::RepeatedModifier);
        }
        seen = seen.with(kind);
        found.has_keyword = true;
        found.is_sealed |= kind == SyntaxKind::SealedKw;
        parser.bump(kind);
        if kind == SyntaxKind::NonSealedKw {
            // It is three tokens.
            parser.bump(kind);
            parser.bump(kind);
        }
    }
    node.finish(parser, SyntaxKind::Modifiers);
    found
}

/// A declaration of a type with its modifiers (JLS 7.6). [`at_declaration`] says yes.
pub(crate) fn declaration(parser: &mut Parser) {
    let is_first = parser.position() == 0;
    let start = parser.range();
    let node = parser.start();
    let modifiers = modifiers(parser);
    if at_type_declaration(parser) {
        type_declaration(parser, node, modifiers);
        return;
    }
    if is_first && modifiers.starts_with_annotation && parser.at(SyntaxKind::Eof) {
        parser.invalid(start, Rule::ModifiersAlone);
    }
    parser.missing(Expected::Declaration);
    node.finish(parser, SyntaxKind::Error);
}

/// Whether the keyword of a declaration of a type is next.
fn at_type_declaration(parser: &Parser) -> bool {
    const KEYWORDS: TokenSet = TokenSet::new(&[
        SyntaxKind::ClassKw,
        SyntaxKind::InterfaceKw,
        SyntaxKind::EnumKw,
    ]);
    parser.at_set(KEYWORDS)
        || at_record(parser)
        || (parser.at(SyntaxKind::At) && parser.nth_at(1, SyntaxKind::InterfaceKw))
}

/// A declaration of a type after its modifiers. [`at_type_declaration`] says yes.
fn type_declaration(parser: &mut Parser, node: Marker, modifiers: Modifiers) {
    let kind = if parser.eat(SyntaxKind::ClassKw) {
        SyntaxKind::ClassDecl
    } else if parser.eat(SyntaxKind::InterfaceKw) {
        SyntaxKind::InterfaceDecl
    } else if parser.eat(SyntaxKind::EnumKw) {
        SyntaxKind::EnumDecl
    } else if parser.eat(SyntaxKind::At) {
        parser.bump(SyntaxKind::InterfaceKw);
        SyntaxKind::AnnotationInterfaceDecl
    } else {
        parser.needs_version(Construct::Record);
        parser.bump(SyntaxKind::RecordKw);
        SyntaxKind::RecordDecl
    };
    type_name(parser);
    if kind != SyntaxKind::EnumDecl && parser.at(SyntaxKind::Lt) {
        type_parameters(parser);
    }
    if kind == SyntaxKind::RecordDecl {
        record_header(parser);
    }
    let has_extends = !matches!(kind, SyntaxKind::EnumDecl | SyntaxKind::RecordDecl);
    if has_extends && parser.at(SyntaxKind::ExtendsKw) {
        // Only an interface extends several (JLS 9.1.3).
        type_clause(
            parser,
            SyntaxKind::ExtendsClause,
            kind != SyntaxKind::ClassDecl,
        );
    }
    let has_implements = !matches!(
        kind,
        SyntaxKind::InterfaceDecl | SyntaxKind::AnnotationInterfaceDecl
    );
    if has_implements && parser.at(SyntaxKind::ImplementsKw) {
        type_clause(parser, SyntaxKind::ImplementsClause, true);
    }
    if has_extends && parser.at(SyntaxKind::PermitsKw) {
        permits_clause(parser, modifiers);
    }
    // What is left before the body has no place.
    parser.skip_until(BODY, Expected::Token(SyntaxKind::LBrace));
    if parser.at(SyntaxKind::LBrace) {
        if kind == SyntaxKind::EnumDecl {
            enum_body(parser);
        } else {
            class_body(parser);
        }
    } else {
        parser.missing(Expected::Token(SyntaxKind::LBrace));
    }
    node.finish(parser, kind);
}

/// What ends the header of a declaration: its body, or what comes after a body that is missing.
const BODY: TokenSet = DECLARATION_START
    .with(SyntaxKind::LBrace)
    .with(SyntaxKind::RBrace)
    .with(SyntaxKind::Semi);

/// `extends A` or `implements A, B` (JLS 8.1.4, 8.1.5 and 9.1.3), as a kind of clause. As in javac's
/// parser, any type may stand here.
fn type_clause(parser: &mut Parser, kind: SyntaxKind, may_be_several: bool) {
    let node = parser.start();
    parser.bump_any();
    loop {
        if type_(parser).is_none() {
            parser.missing(Expected::Type);
        }
        if !may_be_several || !parser.eat(SyntaxKind::Comma) {
            break;
        }
    }
    node.finish(parser, kind);
}

/// `permits A, B` (JLS 8.1.6 and 9.1.4), which only a sealed class or interface has.
fn permits_clause(parser: &mut Parser, modifiers: Modifiers) {
    let node = parser.start();
    parser.needs_version(Construct::SealedClass);
    if !modifiers.is_sealed {
        parser.invalid(parser.range(), Rule::PermitsWithoutSealed);
    }
    parser.bump(SyntaxKind::PermitsKw);
    loop {
        if !name(parser) {
            parser.missing(Expected::Name);
        }
        if !parser.eat(SyntaxKind::Comma) {
            break;
        }
    }
    node.finish(parser, SyntaxKind::PermitsClause);
}

/// `(int a, B... c)` (JLS 8.10.1).
fn record_header(parser: &mut Parser) {
    if !parser.at(SyntaxKind::LParen) {
        parser.missing(Expected::Token(SyntaxKind::LParen));
        return;
    }
    let node = parser.start();
    bracketed(
        parser,
        SyntaxKind::RParen,
        &Items {
            starts: |parser| at_type(parser) || parser.at_set(MODIFIERS),
            item: record_component,
            expected: Expected::Type,
            may_end_in_comma: false,
        },
    );
    node.finish(parser, SyntaxKind::RecordHeader);
}

/// `@A int b` or `B... c` (JLS 8.10.1). It takes no modifier but an annotation.
fn record_component(parser: &mut Parser) {
    let node = parser.start();
    let place = parser.range();
    if modifiers(parser).has_keyword {
        parser.invalid(place, Rule::ModifierOfComponent);
    }
    let is_void = parser.at(SyntaxKind::VoidKw);
    if type_(parser).is_none() {
        parser.missing(Expected::Type);
    }
    let arity = parser.range();
    // javac's parser takes `void...`, but no annotation between the two.
    let is_variable = !(is_void && at_annotation(parser, 0)) && variable_arity(parser);
    if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
    } else {
        parser.missing(Expected::Name);
    }
    if is_variable && parser.at(SyntaxKind::Comma) {
        parser.invalid(arity, Rule::VariableArityNotLast);
    }
    node.finish(parser, SyntaxKind::RecordComponent);
}

/// `...`, with any annotations before it (JLS 8.4.1). Gives whether it is there.
fn variable_arity(parser: &mut Parser) -> bool {
    let is_there = parser.nth_at(annotations_end(parser, 0), SyntaxKind::Ellipsis);
    if is_there {
        let node = parser.start();
        annotations(parser);
        parser.bump(SyntaxKind::Ellipsis);
        node.finish(parser, SyntaxKind::VariableArity);
    }
    is_there
}

/// `{ A }` (JLS 8.1.7 and 9.1.5). A `{` is next.
pub(crate) fn class_body(parser: &mut Parser) {
    let node = parser.start();
    parser.bump_any();
    members(parser);
    parser.expect(SyntaxKind::RBrace);
    node.finish(parser, SyntaxKind::ClassBody);
}

/// Declarations up to a `}`, as children of the node that is open.
fn members(parser: &mut Parser) {
    const START: TokenSet = DECLARATION_START
        .with(SyntaxKind::Semi)
        .with(SyntaxKind::RBrace);
    let mut progress = Parser::progress();
    while !parser.at(SyntaxKind::RBrace) && progress.goes_on(parser) {
        if at_declaration(parser) {
            declaration(parser);
        } else if !parser.eat(SyntaxKind::Semi) {
            parser.skip_until(START, Expected::Declaration);
            // It ends what was skipped, and does not stand alone.
            parser.eat(SyntaxKind::Semi);
        }
    }
}

/// `{ A, B; class C {} }` (JLS 8.9.1). A `{` is next.
fn enum_body(parser: &mut Parser) {
    let node = parser.start();
    parser.bump_any();
    // A `,` may stand alone (JLS 8.9.1).
    if parser.at(SyntaxKind::Comma) {
        if !parser.nth_at(1, SyntaxKind::Semi) && !parser.nth_at(1, SyntaxKind::RBrace) {
            parser.missing(Expected::EnumConstant);
        }
        parser.bump(SyntaxKind::Comma);
    }
    list(
        parser,
        SyntaxKind::RBrace,
        &Items {
            starts: at_enum_constant,
            item: enum_constant,
            expected: Expected::EnumConstant,
            may_end_in_comma: true,
        },
    );
    if parser.eat(SyntaxKind::Semi) {
        members(parser);
    }
    parser.expect(SyntaxKind::RBrace);
    node.finish(parser, SyntaxKind::EnumBody);
}

fn at_enum_constant(parser: &Parser) -> bool {
    parser.at(SyntaxKind::Identifier) || at_annotation(parser, 0)
}

/// `@A B(c) {}` (JLS 8.9.1). It takes no modifier but an annotation.
fn enum_constant(parser: &mut Parser) {
    let node = parser.start();
    let modifiers = parser.start();
    annotations(parser);
    modifiers.finish(parser, SyntaxKind::Modifiers);
    if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
        if parser.at(SyntaxKind::LParen) {
            arguments(parser);
        }
        if parser.at(SyntaxKind::LBrace) {
            class_body(parser);
        }
    } else {
        parser.missing(Expected::Name);
    }
    node.finish(parser, SyntaxKind::EnumConstant);
}
