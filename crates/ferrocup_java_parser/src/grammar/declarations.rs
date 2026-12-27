//! Declarations of classes and interfaces (JLS 8 and 9).

use ferrocup_java_syntax::{SyntaxKind, TokenSet};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use super::annotations::{annotations, annotations_end, at_annotation};
use super::expressions::arguments;
use super::members::{
    Body, BodyKind, MEMBER_END, at_member_of_file, at_receiver, field_or_method, members,
    no_static_in_inner_class, receiver,
};
use super::modules::{at_first_module, at_whole_module, module};
use super::types::{at_type, dimensions, type_, type_name, type_parameters};
use super::{Before, File, Items, LIST_END, bracketed, list, lone_comma, name, name_part};
use crate::Construct;
use crate::errors::{Expected, Rule};
use crate::parser::{Braces, Finished, Marker, Parser};

/// The words that are modifiers wherever they stand.
pub(crate) const MODIFIERS: TokenSet = TokenSet::new(&[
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
    pub(crate) is_final: bool,
    /// Where `static` is, if it is there.
    pub(crate) is_static: Option<TextRange>,
    /// Where `private` is, if it is there.
    pub(crate) is_private: Option<TextRange>,
    /// Whether an annotation comes first.
    pub(crate) starts_with_annotation: bool,
    /// How many runs of annotations are among them.
    pub(crate) annotations: usize,
    /// How many of them are no annotation.
    pub(crate) count: usize,
}

/// Whether a declaration of a type starts at the next token, or a modifier.
pub(crate) fn at_declaration(parser: &Parser) -> bool {
    parser.at_set(DECLARATION_START) || at_sealed(parser, 0) || at_record(parser, Place::File)
}

/// Which token comes after the modifiers that start at one. They are those that [`modifiers`] reads.
pub(crate) fn modifiers_end(parser: &Parser, first: usize) -> usize {
    let mut end = first;
    loop {
        let after = annotations_end(parser, end);
        if after > end {
            end = after;
        } else if parser.nth_at_set(end, MODIFIERS) {
            end += 1;
        } else if at_sealed(parser, end) {
            // `non-sealed` is three tokens.
            end += if parser.nth_at(end, SyntaxKind::SealedKw) {
                1
            } else {
                3
            };
        } else {
            return end;
        }
    }
}

/// Where a declaration of a type is.
#[derive(Clone, Copy)]
pub(crate) enum Place<'a> {
    File,
    /// In the body of a class or of an interface.
    Member(&'a Body),
    /// In a block (JLS 14.3).
    Local,
}

/// Whether a declaration of a type starts at the next token in a block, with `record`, `sealed` or
/// `non-sealed`.
pub(crate) fn at_local_declaration(parser: &Parser) -> bool {
    // In a block javac's parser takes `sealed sealed;` for a variable up to Java 16.
    let is_variable = parser.version() < JavaVersion::JAVA_17
        && parser.at(SyntaxKind::SealedKw)
        && parser.nth_at(1, SyntaxKind::SealedKw)
        && is_sealed_a_type(parser, 0);
    at_record(parser, Place::Local) || (at_sealed(parser, 0) && !is_variable)
}

/// Whether `record` starts a declaration here. It is a name unless a name and then a `(` or a `<` come
/// after it, or in a file, where nothing else can start with a name, a name alone.
///
/// Before Java 16 a member such as `record a() {}` is a method whose type is a class `record`, as the
/// javac of each version but 14 reads it. That of 14 takes it for a record, which was a preview
/// feature then.
fn at_record(parser: &Parser, place: Place<'_>) -> bool {
    if !parser.at(SyntaxKind::RecordKw) || !parser.nth_at(1, SyntaxKind::Identifier) {
        return false;
    }
    if matches!(place, Place::File) {
        return true;
    }
    if !parser.nth_at(2, SyntaxKind::LParen) {
        return parser.nth_at(2, SyntaxKind::Lt);
    }
    let is_read_as_method = matches!(place, Place::Member(_))
        && parser.version() < JavaVersion::JAVA_16
        && parser.version() != JavaVersion::JAVA_14;
    // No method has `implements`.
    !is_read_as_method
        || parser
            .closer(2)
            .is_some_and(|closer| parser.nth_at(closer + 1, SyntaxKind::ImplementsKw))
}

/// What comes after `sealed` or `non-sealed` as a modifier, but for an annotation.
const AFTER_SEALED: TokenSet = TokenSet::new(&[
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

/// Whether `sealed` or `non-sealed` is a modifier at a token. Each is one only before what may come between
/// it and the keyword of a declaration, as javac's parser has it: no `record`, and no `@interface`
/// after `sealed`.
fn at_sealed(parser: &Parser, first: usize) -> bool {
    if parser.nth_at(first, SyntaxKind::SealedKw) {
        let is_type = parser.version() < JavaVersion::JAVA_15 && is_sealed_a_type(parser, first);
        !is_type && (parser.nth_at_set(first + 1, AFTER_SEALED) || at_annotation(parser, first + 1))
    } else {
        parser.nth_at(first, SyntaxKind::NonSealedKw)
            && (parser.nth_at_set(first + 3, AFTER_SEALED)
                || parser.nth_at(first + 3, SyntaxKind::At))
    }
}

/// Whether a `sealed` at a token, with a modifier or an annotation after it, may be a type all the same, as
/// in `sealed @A [] a;` and `sealed sealed;`. In a declaration it can be one up to Java 14, before javac
/// tried sealed classes out.
pub(crate) fn is_sealed_a_type(parser: &Parser, first: usize) -> bool {
    const BRACKET: TokenSet = TokenSet::new(&[SyntaxKind::LBracket, SyntaxKind::Ellipsis]);
    if !parser.nth_at(first, SyntaxKind::SealedKw) {
        return false;
    }
    if parser.nth_at(first + 1, SyntaxKind::SealedKw) {
        // The second is the name, and only brackets can have an annotation after it.
        return if at_annotation(parser, first + 2) {
            parser.nth_at(annotations_end(parser, first + 2), SyntaxKind::LBracket)
        } else {
            !parser.nth_at_set(first + 2, AFTER_SEALED)
        };
    }
    at_annotation(parser, first + 1)
        && parser.nth_at_set(annotations_end(parser, first + 1), BRACKET)
}

/// The modifiers of a declaration, in any order (JLS 8.1.1, 8.3.1 and 8.4.3). There may be none.
pub(crate) fn modifiers(parser: &mut Parser) -> Modifiers {
    modifiers_node(parser).0
}

/// Like [`modifiers`], and gives the node, if there is one.
pub(crate) fn modifiers_node(parser: &mut Parser) -> (Modifiers, Option<Finished>) {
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
            found.annotations += 1;
            continue;
        }
        let kind = if at_sealed(parser, 0) {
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
        found.count += 1;
        match kind {
            SyntaxKind::SealedKw => found.is_sealed = true,
            SyntaxKind::FinalKw => found.is_final = true,
            SyntaxKind::StaticKw => found.is_static = Some(parser.range()),
            SyntaxKind::PrivateKw => found.is_private = Some(parser.range()),
            _ => {}
        }
        parser.bump(kind);
        if kind == SyntaxKind::NonSealedKw {
            // It is three tokens.
            parser.bump(kind);
            parser.bump(kind);
        }
    }
    (found, node.finish(parser, SyntaxKind::Modifiers))
}

/// A declaration in a file with its modifiers (JLS 7.3): of a type, a module, a field or a method.
pub(crate) fn declaration(parser: &mut Parser, file: &mut File) {
    let is_first = parser.position() == 0;
    let is_module = !file.before.has_declaration() && at_first_module(parser);
    let start = parser.range();
    if is_module && file.before == Before::Semicolon {
        parser.invalid(start, Rule::ModuleNotAlone);
    }
    file.before = Before::Declaration;
    let node = parser.start();
    let modifiers = modifiers(parser);
    if at_type_declaration(parser, Place::File) {
        type_declaration(parser, node, modifiers, Place::File);
        return;
    }
    if is_module || at_whole_module(parser) {
        if !is_module && modifiers.count == 0 {
            parser.invalid(parser.range(), Rule::ModuleNotAlone);
        }
        if is_module {
            file.before = Before::Module;
        }
        module(parser, node, modifiers, start);
        return;
    }
    if at_member_of_file(parser) {
        parser.needs_version(Construct::CompactSourceFile);
        if file.has_package {
            parser.invalid(parser.range(), Rule::PackageOfCompactSourceFile);
            file.has_package = false;
        }
        let body = Body {
            kind: BodyKind::File,
            name: None,
            is_inner: false,
        };
        field_or_method(parser, node, modifiers, &body);
        return;
    }
    if is_first && modifiers.starts_with_annotation && parser.at(SyntaxKind::Eof) {
        parser.invalid(start, Rule::ModifiersAlone);
    }
    parser.missing(Expected::Declaration);
    node.finish(parser, SyntaxKind::Error);
}

/// Whether the keyword of a declaration of a type is next.
pub(crate) fn at_type_declaration(parser: &Parser, place: Place<'_>) -> bool {
    const KEYWORDS: TokenSet = TokenSet::new(&[
        SyntaxKind::ClassKw,
        SyntaxKind::InterfaceKw,
        SyntaxKind::EnumKw,
    ]);
    parser.at_set(KEYWORDS)
        || at_record(parser, place)
        || (parser.at(SyntaxKind::At) && parser.nth_at(1, SyntaxKind::InterfaceKw))
}

/// A declaration of a type after its modifiers. [`at_type_declaration`] says yes.
pub(crate) fn type_declaration(
    parser: &mut Parser,
    node: Marker,
    modifiers: Modifiers,
    place: Place<'_>,
) {
    let keyword = parser.range();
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
    let body = Body {
        kind: match kind {
            SyntaxKind::InterfaceDecl => BodyKind::Interface,
            SyntaxKind::AnnotationInterfaceDecl => BodyKind::AnnotationInterface,
            SyntaxKind::RecordDecl => BodyKind::Record,
            _ => BodyKind::Class,
        },
        name: Some(parser.name()),
        // Every other kind is static, and so is every member of an interface (JLS 8.5.1 and 9.5).
        is_inner: kind == SyntaxKind::ClassDecl
            && modifiers.is_static.is_none()
            && match place {
                Place::File => false,
                Place::Member(around) => !around.kind.is_of_interface(),
                Place::Local => true,
            },
    };
    match (place, kind) {
        (Place::Local, SyntaxKind::EnumDecl) => {
            parser.needs_version_at(keyword, Construct::LocalEnum);
        }
        (Place::Local, SyntaxKind::InterfaceDecl) => {
            parser.needs_version_at(keyword, Construct::LocalInterface);
        }
        _ => {}
    }
    if let Place::Member(around) = place {
        let is_static = match kind {
            SyntaxKind::ClassDecl => modifiers.is_static,
            // A record is newer than the rule.
            SyntaxKind::RecordDecl => None,
            _ => Some(keyword),
        };
        no_static_in_inner_class(parser, is_static, around);
    }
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
            enum_body(parser, &body);
        } else {
            class_body(parser, &body);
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
            item: &record_component,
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
    if modifiers(parser).count > 0 {
        parser.invalid(place, Rule::ModifierOfComponent);
    }
    let is_void = parser.at(SyntaxKind::VoidKw);
    if type_(parser).is_none() {
        parser.missing(Expected::Type);
    }
    let arity = parser.range();
    let is_variable = variable_arity(parser, is_void);
    if at_receiver(parser) {
        // It is none, and the error says so.
        receiver(parser, false, is_variable.then_some(arity));
    } else if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
        // javac's parser takes brackets after the name only if the first pair has an annotation.
        if at_annotation(parser, 0) {
            dimensions(parser);
        }
    } else {
        parser.missing(Expected::Name);
    }
    if is_variable && parser.at(SyntaxKind::Comma) {
        parser.invalid(arity, Rule::VariableArityNotLast);
    }
    node.finish(parser, SyntaxKind::RecordComponent);
}

/// `...` after a type, with any annotations before it (JLS 8.4.1). Gives whether it is there. javac's
/// parser takes `void...`, but no annotation between the two.
pub(crate) fn variable_arity(parser: &mut Parser, is_void: bool) -> bool {
    if is_void && at_annotation(parser, 0) {
        return false;
    }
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
pub(crate) fn class_body(parser: &mut Parser, body: &Body) {
    let node = parser.start();
    parser.in_braces(Braces::Declarations, |parser| {
        parser.bump_any();
        members(parser, body);
    });
    parser.expect(SyntaxKind::RBrace);
    node.finish(parser, SyntaxKind::ClassBody);
}

/// `{ A, B; class C {} }` (JLS 8.9.1). A `{` is next.
fn enum_body(parser: &mut Parser, body: &Body) {
    let node = parser.start();
    parser.in_braces(Braces::Declarations, |parser| {
        parser.bump_any();
        lone_comma(parser, Expected::EnumConstant);
        list(
            parser,
            SyntaxKind::RBrace,
            LIST_END.union(MEMBER_END),
            &Items {
                starts: at_enum_constant,
                item: &enum_constant,
                expected: Expected::EnumConstant,
                may_end_in_comma: true,
            },
        );
        if parser.eat(SyntaxKind::Semi) {
            members(parser, body);
        } else if parser.at_set(MEMBER_END) && !parser.at(SyntaxKind::RBrace) {
            // Members come after a `;` (JLS 8.9).
            parser.missing(Expected::Token(SyntaxKind::Semi));
            members(parser, body);
        }
    });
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
            // It is the body of a class without a name (JLS 8.9.1).
            let body = Body {
                kind: BodyKind::Class,
                name: None,
                is_inner: true,
            };
            class_body(parser, &body);
        }
    } else {
        parser.missing(Expected::Name);
    }
    node.finish(parser, SyntaxKind::EnumConstant);
}
