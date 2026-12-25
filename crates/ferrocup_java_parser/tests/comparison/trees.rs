//! Ferrocup's tree in the terms of javac's.
//!
//! Each rule is what the javac of the version gave for the hand-written inputs.

use ferrocup_java_lexer::units;
use ferrocup_java_syntax::ast::{
    Annotation, AnnotationArgument, AnnotationArguments, CompilationUnit, ElementValue, Expr,
    ImportDecl, LiteralExpr, Name, PackageDecl, TypedNode as _,
};
use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxToken, SyntaxTree};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, TextRange};

use crate::answers::{Range, Tree};
use crate::tokens::javac_range;

/// The trees that the version's own javac would give for a file without errors.
pub(crate) fn in_javac_terms(tree: &SyntaxTree) -> Vec<Tree<'static>> {
    let mut writer = Writer {
        text: tree.text(),
        version: tree.version(),
        depth: 0,
        records: Vec::new(),
    };
    writer.compilation_unit(CompilationUnit::cast(tree.root()).expect("the root is a file"));
    writer.records
}

struct Writer<'t> {
    text: &'t SourceText,
    version: JavaVersion,
    /// How many trees are around the next one.
    depth: u32,
    records: Vec<Tree<'static>>,
}

impl Writer<'_> {
    fn range(&self, range: TextRange) -> Range {
        javac_range(self.text, range, self.version)
    }

    /// Writes a tree, and the trees that a function writes inside it.
    fn tree(&mut self, kind: &'static str, range: TextRange, inside: impl FnOnce(&mut Self)) {
        let (start, end) = self.range(range);
        self.records.push(Tree {
            depth: self.depth,
            start: Some(start),
            end: Some(end),
            kind,
        });
        self.depth += 1;
        inside(self);
        self.depth -= 1;
    }

    fn compilation_unit(&mut self, unit: CompilationUnit<'_>) {
        self.records.push(Tree {
            depth: 0,
            start: None,
            end: None,
            kind: "COMPILATION_UNIT",
        });
        self.depth = 1;
        if let Some(package) = unit.package_decl() {
            self.package(package);
        }
        for import in unit.import_decls() {
            self.import(import);
        }
        let elements: Vec<_> = unit
            .syntax()
            .children_with_tokens()
            .filter(|element| match element {
                SyntaxElement::Node(_) => true,
                SyntaxElement::Token(token) => token.kind() == SyntaxKind::Semi,
            })
            .collect();
        let is_semicolon = |element: &&SyntaxElement<'_>| element.kind() == SyntaxKind::Semi;
        // Up to JDK 20 a `;` on its own is a declaration, which imports cannot stand after. javac
        // gives what is left from the first one on once more, among the declarations.
        let last = if self.version <= JavaVersion::JAVA_20 {
            let first = elements.iter().position(|element| is_semicolon(&element));
            for element in elements.iter().skip(first.unwrap_or(elements.len())) {
                match element.node().and_then(ImportDecl::cast) {
                    Some(import) => self.import(import),
                    None => self.tree("EMPTY_STATEMENT", element.range(), |_| {}),
                }
            }
            elements.last()
        } else {
            // From JDK 21 on it is nothing, and the file ends where its last declaration does.
            let mut nodes = elements.iter().filter(|element| !is_semicolon(element));
            nodes.next_back().or(elements.last())
        };
        let file = &mut self.records[0];
        if let (Some(first), Some(last)) = (elements.first(), last) {
            file.start = Some(javac_range(self.text, first.range(), self.version).0);
            file.end = Some(javac_range(self.text, last.range(), self.version).1);
        } else {
            // A file with nothing in it starts at its end, and ends at its start.
            file.start = Some(end_of_file(unit.syntax().tree()));
            file.end = Some(0);
        }
    }

    fn package(&mut self, package: PackageDecl<'_>) {
        let name = package.name().expect("a package without errors has a name");
        let inside = |writer: &mut Self| {
            for annotation in package.annotations() {
                writer.annotation(annotation);
            }
            writer.name(name);
        };
        // JDK 8 has no tree for a package.
        if self.version == JavaVersion::JAVA_8 {
            inside(self);
        } else {
            self.tree("PACKAGE", package.syntax().range(), inside);
        }
    }

    fn import(&mut self, import: ImportDecl<'_>) {
        let name = import.name().expect("an import without errors has a name");
        self.tree("IMPORT", import.syntax().range(), |writer| {
            if let Some(star) = import.star() {
                // The `*` is one more name after a dot.
                let range = TextRange::new(name.syntax().range().start(), star.range().end())
                    .expect("the star is after the name");
                writer.tree("MEMBER_SELECT", range, |writer| writer.name(name));
            } else {
                writer.name(name);
            }
        });
    }

    fn annotation(&mut self, annotation: Annotation<'_>) {
        let name = annotation
            .name()
            .expect("an annotation without errors has a name");
        self.tree("ANNOTATION", annotation.syntax().range(), |writer| {
            writer.name(name);
            let arguments = annotation.annotation_arguments().into_iter();
            for argument in arguments.flat_map(AnnotationArguments::arguments) {
                match argument {
                    AnnotationArgument::ElementValue(value) => writer.element_value(value),
                    AnnotationArgument::ElementPair(pair) => {
                        writer.tree("ASSIGNMENT", pair.syntax().range(), |writer| {
                            writer.identifier(pair.name().expect("a pair has a name"));
                            writer.element_value(pair.value().expect("a pair has a value"));
                        });
                    }
                }
            }
        });
    }

    fn element_value(&mut self, value: ElementValue<'_>) {
        match value {
            ElementValue::Expr(expression) => self.expression(expression),
            ElementValue::Annotation(annotation) => self.annotation(annotation),
            ElementValue::ElementArray(array) => {
                self.tree("NEW_ARRAY", array.syntax().range(), |writer| {
                    for value in array.values() {
                        writer.element_value(value);
                    }
                });
            }
        }
    }

    fn expression(&mut self, expression: Expr<'_>) {
        match expression {
            Expr::NameExpr(name) => self.identifier(name.name().expect("it has a name")),
            Expr::LiteralExpr(literal) => self.literal(literal),
        }
    }

    fn literal(&mut self, literal: LiteralExpr<'_>) {
        let token = literal.literal().expect("it has a literal");
        let kind = match token.kind() {
            SyntaxKind::IntLiteral => "INT_LITERAL",
            SyntaxKind::LongLiteral => "LONG_LITERAL",
            SyntaxKind::FloatLiteral => "FLOAT_LITERAL",
            SyntaxKind::DoubleLiteral => "DOUBLE_LITERAL",
            SyntaxKind::CharLiteral => "CHAR_LITERAL",
            SyntaxKind::StringLiteral | SyntaxKind::TextBlock => "STRING_LITERAL",
            SyntaxKind::True | SyntaxKind::False => "BOOLEAN_LITERAL",
            SyntaxKind::Null => "NULL_LITERAL",
            kind => panic!("{kind:?} is no literal"),
        };
        self.tree(kind, token.range(), |_| {});
    }

    fn identifier(&mut self, name: SyntaxToken<'_>) {
        self.tree("IDENTIFIER", name.range(), |_| {});
    }

    /// Writes `a.b.c` as `a.b` inside it and `a` inside that.
    fn name(&mut self, name: Name<'_>) {
        let depth = self.depth;
        let parts: Vec<_> = name.parts().collect();
        let start = name.syntax().range().start();
        for (index, part) in parts.iter().enumerate().rev() {
            let range = TextRange::new(start, part.range().end()).expect("a name has an order");
            let kind = if index == 0 {
                "IDENTIFIER"
            } else {
                "MEMBER_SELECT"
            };
            self.tree(kind, range, |_| {});
            self.depth += 1;
        }
        self.depth = depth;
    }
}

/// Where javac has the end of a file. From JDK 16 on a Ctrl-Z that ends the file is no part of it,
/// unless it is in a comment.
fn end_of_file(tree: &SyntaxTree) -> u32 {
    let text = tree.text();
    let end = tree.root().last_token().range();
    let ctrl_z = tree
        .tokens()
        .rfind(|token| token.kind() != SyntaxKind::Eof)
        .filter(|token| token.kind() == SyntaxKind::Whitespace)
        .and_then(|token| units(text, token.range())?.last())
        .filter(|unit| unit.is('\u{1A}'));
    let range = match ctrl_z {
        Some(unit) if tree.version() >= JavaVersion::JAVA_16 => unit.range,
        _ => end,
    };
    javac_range(text, range, tree.version()).0
}
