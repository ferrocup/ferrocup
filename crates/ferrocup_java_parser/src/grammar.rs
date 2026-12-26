//! The grammar: a function for each construct, which reads it and says what node it is.
//! `java.grammar` in `ferrocup_java_syntax` says what each node holds.

mod annotations;
mod declarations;
mod expressions;
mod lambdas;
mod members;
mod modules;
mod patterns;
mod statements;
mod types;

use ferrocup_java_syntax::{SyntaxKind, TokenSet, token_sets};
use ferrocup_java_version::JavaVersion;

use crate::Construct;
use crate::errors::{Expected, Rule};
use crate::parser::Parser;
use annotations::{annotations, annotations_end};
use declarations::{DECLARATION_START, at_declaration, declaration};
use members::at_member_of_file;
use modules::{at_first_module, at_whole_module};

/// What can start an item of a file.
const ITEM_START: TokenSet = DECLARATION_START
    .union(token_sets::PRIMITIVE_TYPE_KEYWORD)
    .with(SyntaxKind::VoidKw)
    .with(SyntaxKind::ImportKw)
    .with(SyntaxKind::Semi);

/// What a declaration needs to know of what the file has before it (JLS 7.3).
#[derive(Default)]
struct File {
    has_package: bool,
    before: Before,
}

/// What comes before a declaration, other than a package and imports.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Before {
    #[default]
    Nothing,
    Semicolon,
    Declaration,
    /// The declaration of a module, after which nothing is reported yet.
    Module,
}

impl Before {
    const fn has_declaration(self) -> bool {
        matches!(self, Self::Declaration | Self::Module)
    }
}

/// A whole file (JLS 7.3).
pub(crate) fn compilation_unit(parser: &mut Parser) {
    let node = parser.start();
    let mut file = File {
        has_package: parser.nth_at(annotations_end(parser, 0), SyntaxKind::PackageKw),
        ..File::default()
    };
    if file.has_package {
        package_declaration(parser);
    }
    let mut progress = Parser::progress();
    while progress.goes_on(parser) {
        if file.before == Before::Module && !parser.at(SyntaxKind::Eof) {
            parser.invalid(parser.range(), Rule::ModuleNotAlone);
            file.before = Before::Declaration;
        }
        if parser.at(SyntaxKind::ImportKw) {
            if file.before.has_declaration() {
                parser.invalid(parser.range(), Rule::ImportAfterDeclaration);
            }
            import_declaration(parser);
        } else if parser.at(SyntaxKind::Semi) {
            semicolons(parser);
            if file.before == Before::Nothing {
                file.before = Before::Semicolon;
            }
        } else if at_declaration(parser)
            || at_member_of_file(parser)
            || at_whole_module(parser)
            || (!file.before.has_declaration() && at_first_module(parser))
        {
            declaration(parser, &mut file);
        } else {
            parser.skip_item(ITEM_START, Expected::Declaration);
        }
    }
    parser.bump(SyntaxKind::Eof);
    node.finish(parser, SyntaxKind::CompilationUnit);
}

/// A run of `;` between declarations. Each is a declaration of its own that declares nothing, and
/// those come after the imports (JLS 7.3). javac accepts one before an import up to Java 20, and
/// refuses it from Java 21.
fn semicolons(parser: &mut Parser) {
    let first = parser.range();
    while parser.eat(SyntaxKind::Semi) {}
    if parser.at(SyntaxKind::ImportKw) && parser.version() >= JavaVersion::JAVA_21 {
        parser.invalid(first, Rule::SemicolonBeforeImport);
    }
}

/// `package a.b;`, with any annotations before it (JLS 7.4).
fn package_declaration(parser: &mut Parser) {
    let node = parser.start();
    annotations(parser);
    parser.bump(SyntaxKind::PackageKw);
    if !name(parser) {
        parser.missing(Expected::Name);
    }
    end_of_declaration(parser);
    node.finish(parser, SyntaxKind::PackageDecl);
}

/// `import a.b.C;`, `import a.b.*;`, either with `static`, and `import module a.b;` (JLS 7.5).
pub(crate) fn import_declaration(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::ImportKw);
    // Before a `.` or a `;`, `module` is a name.
    let is_module = !parser.eat(SyntaxKind::StaticKw)
        && parser.at(SyntaxKind::ModuleKw)
        && parser.nth_at(1, SyntaxKind::Identifier);
    if is_module {
        parser.needs_version(Construct::ModuleImport);
        parser.bump(SyntaxKind::ModuleKw);
    }
    let is_qualified = parser.nth_at(1, SyntaxKind::Dot);
    if !name(parser) {
        parser.missing(Expected::Name);
    } else if !is_module {
        if parser.at(SyntaxKind::Dot) {
            // The name stopped before the `*`, or before a `this`, which no import has.
            parser.bump(SyntaxKind::Dot);
            if !parser.eat(SyntaxKind::Star) {
                parser.missing(Expected::Name);
            }
        } else if !is_qualified {
            // It imports something out of a package or a class, so its name has two parts.
            parser.missing(Expected::Token(SyntaxKind::Dot));
        }
    }
    end_of_declaration(parser);
    node.finish(parser, SyntaxKind::ImportDecl);
}

/// The `;` that ends a declaration. When something else is there, it is left out up to the next `;`.
fn end_of_declaration(parser: &mut Parser) {
    if !parser.expect(SyntaxKind::Semi) {
        parser.skip_until(ITEM_START, Expected::Token(SyntaxKind::Semi));
        parser.eat(SyntaxKind::Semi);
    }
}

/// What after a `.` is no part of the name before it.
const AFTER_NAME: TokenSet = TokenSet::new(&[SyntaxKind::Star, SyntaxKind::ThisKw]);

/// `a.b.c` (JLS 6.5), up to a `.` with a `*` or `this` after it. Gives whether there is a name at all, and reads
/// nothing if not.
fn name(parser: &mut Parser) -> bool {
    if !parser.at(SyntaxKind::Identifier) {
        return false;
    }
    let node = parser.start();
    name_part(parser);
    while parser.at(SyntaxKind::Dot) && !parser.nth_at_set(1, AFTER_NAME) {
        parser.bump(SyntaxKind::Dot);
        if parser.at(SyntaxKind::Identifier) {
            name_part(parser);
        } else {
            parser.missing(Expected::Name);
        }
    }
    node.finish(parser, SyntaxKind::Name);
    true
}

/// One word of a name. From Java 9, `_` is a keyword and none (JLS 3.9).
fn name_part(parser: &mut Parser) {
    if parser.at(SyntaxKind::Underscore) {
        parser.invalid(parser.range(), Rule::UnderscoreAsName);
        parser.bump(SyntaxKind::Underscore);
    } else {
        parser.bump(SyntaxKind::Identifier);
    }
}

/// The items of a list with commas between them.
struct Items<'a> {
    /// Whether one starts at the next token.
    starts: fn(&Parser) -> bool,
    /// Reads one, which is at least one token.
    item: &'a dyn Fn(&mut Parser),
    /// What an error calls one.
    expected: Expected,
    /// Whether a comma may come after the last one.
    may_end_in_comma: bool,
}

/// What a list never passes over: what comes after it is waiting for it.
const LIST_END: TokenSet = TokenSet::new(&[
    SyntaxKind::Semi,
    SyntaxKind::RParen,
    SyntaxKind::RBracket,
    SyntaxKind::RBrace,
]);

/// The same for a list that nothing closes. It also ends at what the constructs around it have next: the
/// body of a declaration or of a statement, another statement, or another member.
const OPEN_LIST_END: TokenSet = LIST_END
    .union(MEMBER_ONLY)
    .with(SyntaxKind::LBrace)
    .with(SyntaxKind::ThrowsKw)
    .with(SyntaxKind::ImplementsKw)
    .with(SyntaxKind::CaseKw)
    .with(SyntaxKind::AssertKw)
    .with(SyntaxKind::BreakKw)
    .with(SyntaxKind::CatchKw)
    .with(SyntaxKind::ContinueKw)
    .with(SyntaxKind::DefaultKw)
    .with(SyntaxKind::DoKw)
    .with(SyntaxKind::ElseKw)
    .with(SyntaxKind::FinallyKw)
    .with(SyntaxKind::ForKw)
    .with(SyntaxKind::IfKw)
    .with(SyntaxKind::ReturnKw)
    .with(SyntaxKind::SynchronizedKw)
    .with(SyntaxKind::ThrowKw)
    .with(SyntaxKind::TryKw)
    .with(SyntaxKind::WhileKw);

/// What a list never passes over, when what opens it is next.
fn list_end(parser: &Parser) -> TokenSet {
    if parser.closer(0).is_some() {
        LIST_END
    } else {
        OPEN_LIST_END
    }
}

/// Modifiers that a member can have, and nothing in a block.
const MEMBER_ONLY: TokenSet = TokenSet::new(&[
    SyntaxKind::PublicKw,
    SyntaxKind::ProtectedKw,
    SyntaxKind::PrivateKw,
    SyntaxKind::StaticKw,
    SyntaxKind::TransientKw,
    SyntaxKind::VolatileKw,
    SyntaxKind::NativeKw,
]);

/// Items with commas between them in brackets, the first of which is next. There may be no item.
///
/// It ends at the bracket that the table of closers has, whatever is before that, because the grammar
/// looks past brackets through that table.
fn bracketed(parser: &mut Parser, closer: SyntaxKind, items: &Items<'_>) {
    let stop = list_end(parser);
    parser.in_brackets(|parser, end| {
        parser.bump_any();
        if items.may_end_in_comma {
            lone_comma(parser, items.expected);
        }
        list(parser, closer, stop, items);
        if let Some(end) = end {
            parser.skip_to(end, Expected::Token(closer));
        }
        parser.expect(closer);
    });
}

/// A `,` alone where a list of constants or of values would be, which may be there (JLS 8.9.1, 9.7.1
/// and 10.6).
fn lone_comma(parser: &mut Parser, expected: Expected) {
    const AFTER: TokenSet = TokenSet::new(&[SyntaxKind::Semi, SyntaxKind::RBrace]);
    if parser.at(SyntaxKind::Comma) {
        if !parser.nth_at_set(1, AFTER) {
            parser.missing(expected);
        }
        parser.bump(SyntaxKind::Comma);
    }
}

/// Items with commas between them, up to a closing token, which is left to be read, or to another token
/// that nothing passes over. There may be none.
fn list(parser: &mut Parser, closer: SyntaxKind, stop: TokenSet, items: &Items<'_>) {
    let mut end = stop.with(closer);
    let mut closers = TokenSet::new(&[]).with(closer);
    if closer == SyntaxKind::Gt {
        // What reads the list says that this cannot end it.
        end = end.with(SyntaxKind::GtEq);
        closers = closers.with(SyntaxKind::GtEq);
    }
    let mut progress = Parser::progress();
    while !parser.at_set(closers) && progress.goes_on(parser) {
        if (items.starts)(parser) {
            (items.item)(parser);
        } else if parser.at(SyntaxKind::Comma) {
            parser.missing(items.expected);
        } else {
            parser.skip_until(end.with(SyntaxKind::Comma), items.expected);
        }
        if parser.at_set(closers) {
            break;
        }
        if !parser.at(SyntaxKind::Comma) && (items.starts)(parser) {
            parser.missing(Expected::Token(SyntaxKind::Comma));
            continue;
        }
        parser.skip_until(end.with(SyntaxKind::Comma), Expected::Token(closer));
        if !parser.eat(SyntaxKind::Comma) {
            break;
        }
        if parser.at_set(closers) && !items.may_end_in_comma {
            parser.missing(items.expected);
        }
    }
}
