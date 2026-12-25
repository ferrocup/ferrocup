//! The grammar: a function for each construct, which reads it and says what node it is.
//! `java.grammar` in `ferrocup_java_syntax` says what each node holds.

use ferrocup_java_syntax::{SyntaxKind, TokenSet};
use ferrocup_java_version::JavaVersion;

use crate::Construct;
use crate::errors::{Expected, Rule};
use crate::parser::Parser;

/// What can start an item of a file.
const ITEM_START: TokenSet = TokenSet::new(&[SyntaxKind::ImportKw, SyntaxKind::Semi]);

/// A whole file (JLS 7.3).
pub(crate) fn compilation_unit(parser: &mut Parser) {
    let node = parser.start();
    if parser.at(SyntaxKind::PackageKw) {
        package_declaration(parser);
    }
    let mut progress = Parser::progress();
    while progress.goes_on(parser) {
        if parser.at(SyntaxKind::ImportKw) {
            import_declaration(parser);
        } else if parser.at(SyntaxKind::Semi) {
            semicolons(parser);
        } else {
            parser.skip_until(ITEM_START, Expected::Import);
            // It ends what was skipped, and does not stand alone.
            parser.eat(SyntaxKind::Semi);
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

/// `package a.b;` (JLS 7.4).
fn package_declaration(parser: &mut Parser) {
    let node = parser.start();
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
            // The name stopped before the `*`.
            parser.bump(SyntaxKind::Dot);
            parser.bump(SyntaxKind::Star);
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

/// `a.b.c` (JLS 6.5), up to a `.` with a `*` after it. Gives whether there is a name at all, and reads
/// nothing if not.
fn name(parser: &mut Parser) -> bool {
    if !parser.at(SyntaxKind::Identifier) {
        return false;
    }
    let node = parser.start();
    name_part(parser);
    while parser.at(SyntaxKind::Dot) && !parser.nth_at(1, SyntaxKind::Star) {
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
