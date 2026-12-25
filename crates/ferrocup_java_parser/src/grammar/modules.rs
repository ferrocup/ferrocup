//! Module declarations (JLS 7.7). Their words are keywords only here (JLS 3.9).

use ferrocup_java_syntax::{SyntaxKind, TokenSet};
use ferrocup_text::TextRange;

use super::declarations::{Modifiers, modifiers_end};
use super::name;
use crate::Construct;
use crate::errors::{Expected, Rule};
use crate::parser::{Marker, Parser};

/// What ends a directive that is wrong.
const DIRECTIVE_END: TokenSet = TokenSet::new(&[SyntaxKind::Semi, SyntaxKind::RBrace]);

/// Whether a declaration of a module starts at the next token, after any annotations and modifiers. As the first
/// declaration of a file, all that starts with one of its words is one to javac's parser.
pub(crate) fn at_first_module(parser: &Parser) -> bool {
    matches!(
        parser.nth_keyword(modifiers_end(parser, 0)),
        Some(SyntaxKind::ModuleKw | SyntaxKind::OpenKw)
    )
}

/// Whether `module a.b {` is next, or `open` before it, which can be nothing else.
pub(crate) fn at_whole_module(parser: &Parser) -> bool {
    let word = usize::from(parser.at(SyntaxKind::OpenKw));
    if parser.nth_keyword(word) != Some(SyntaxKind::ModuleKw) {
        return false;
    }
    let mut end = word + 1;
    while parser.nth_at(end, SyntaxKind::Identifier) && parser.nth_at(end + 1, SyntaxKind::Dot) {
        end += 2;
    }
    parser.nth_at(end, SyntaxKind::Identifier) && parser.nth_at(end + 1, SyntaxKind::LBrace)
}

/// `open module a.b { … }`, after what comes before `open` (JLS 7.7).
pub(crate) fn module(parser: &mut Parser, node: Marker, modifiers: Modifiers, start: TextRange) {
    parser.needs_version(Construct::ModuleDeclaration);
    if modifiers.count > 0 {
        parser.invalid(start, Rule::ModifierOfModule);
    }
    if parser.at(SyntaxKind::OpenKw) {
        parser.bump(SyntaxKind::OpenKw);
    }
    if parser.at(SyntaxKind::ModuleKw) {
        parser.bump(SyntaxKind::ModuleKw);
    } else {
        parser.missing(Expected::Token(SyntaxKind::ModuleKw));
    }
    need_name(parser);
    parser.skip_until(
        DIRECTIVE_END.with(SyntaxKind::LBrace),
        Expected::Token(SyntaxKind::LBrace),
    );
    if parser.at(SyntaxKind::LBrace) {
        let body = parser.start();
        parser.bump(SyntaxKind::LBrace);
        directives(parser);
        parser.expect(SyntaxKind::RBrace);
        body.finish(parser, SyntaxKind::ModuleBody);
    } else {
        parser.missing(Expected::Token(SyntaxKind::LBrace));
    }
    node.finish(parser, SyntaxKind::ModuleDecl);
}

fn need_name(parser: &mut Parser) {
    if !name(parser) {
        parser.missing(Expected::Name);
    }
}

/// The directives of a module, up to the `}`.
fn directives(parser: &mut Parser) {
    let mut progress = Parser::progress();
    while !parser.at(SyntaxKind::RBrace) && progress.goes_on(parser) {
        let kind = match parser.keyword() {
            Some(SyntaxKind::RequiresKw) => SyntaxKind::RequiresDirective,
            Some(SyntaxKind::ExportsKw) => SyntaxKind::ExportsDirective,
            Some(SyntaxKind::OpensKw) => SyntaxKind::OpensDirective,
            Some(SyntaxKind::UsesKw) => SyntaxKind::UsesDirective,
            Some(SyntaxKind::ProvidesKw) => SyntaxKind::ProvidesDirective,
            _ => {
                let is_skipped = !parser.at(SyntaxKind::Semi);
                parser.skip_until(DIRECTIVE_END, Expected::Directive);
                if parser.at(SyntaxKind::Semi) {
                    if !is_skipped {
                        parser.unexpected(Expected::Directive);
                    }
                    parser.error_node(|parser| parser.bump(SyntaxKind::Semi));
                }
                continue;
            }
        };
        directive(parser, kind);
    }
}

/// A directive of a kind, whose first word is next (JLS 7.7).
fn directive(parser: &mut Parser, kind: SyntaxKind) {
    let node = parser.start();
    if let Some(word) = parser.keyword() {
        parser.bump(word);
    }
    if kind == SyntaxKind::RequiresDirective {
        modifiers_of_requires(parser);
    }
    need_name(parser);
    match kind {
        SyntaxKind::ExportsDirective | SyntaxKind::OpensDirective
            if parser.at(SyntaxKind::ToKw) =>
        {
            names(parser, SyntaxKind::ToKw, SyntaxKind::ToClause);
        }
        SyntaxKind::ProvidesDirective if parser.at(SyntaxKind::WithKw) => {
            names(parser, SyntaxKind::WithKw, SyntaxKind::WithClause);
        }
        SyntaxKind::ProvidesDirective => {
            parser.missing(Expected::Token(SyntaxKind::WithKw));
        }
        _ => {}
    }
    if !parser.expect(SyntaxKind::Semi) {
        parser.skip_until(DIRECTIVE_END, Expected::Token(SyntaxKind::Semi));
        parser.eat(SyntaxKind::Semi);
    }
    node.finish(parser, kind);
}

/// `transitive` and `static` (JLS 7.7.1). Before a `;` or a `.`, `transitive` is the name of a module.
fn modifiers_of_requires(parser: &mut Parser) {
    const AFTER_NAME: TokenSet = TokenSet::new(&[SyntaxKind::Semi, SyntaxKind::Dot]);
    let mut seen = TokenSet::default();
    loop {
        let kind = if parser.at(SyntaxKind::StaticKw) {
            SyntaxKind::StaticKw
        } else if parser.at(SyntaxKind::TransitiveKw) && !parser.nth_at_set(1, AFTER_NAME) {
            SyntaxKind::TransitiveKw
        } else {
            return;
        };
        if seen.contains(kind) {
            parser.invalid(parser.range(), Rule::RepeatedModifier);
        }
        seen = seen.with(kind);
        parser.bump(kind);
    }
}

/// `to a, b.c` or `with a, b.c` (JLS 7.7.2 and 7.7.4).
fn names(parser: &mut Parser, word: SyntaxKind, kind: SyntaxKind) {
    let node = parser.start();
    parser.bump(word);
    need_name(parser);
    while parser.eat(SyntaxKind::Comma) {
        need_name(parser);
    }
    node.finish(parser, kind);
}
