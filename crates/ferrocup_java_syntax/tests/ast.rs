//! The typed views of trees made by hand, with each child there and with each one missing.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose trees are always right"
)]

mod common;

use ferrocup_java_syntax::SyntaxKind::{
    self, CompilationUnit, Dot, Eof, Error, Identifier, ImportDecl, ImportKw, ModuleKw, Name,
    PackageDecl, PackageKw, Semi, Star, StaticKw,
};
use ferrocup_java_syntax::ast::{self, TypedNode as _};
use ferrocup_java_syntax::{SyntaxNode, SyntaxToken, SyntaxTree, check};
use ferrocup_java_version::JavaVersion;

use common::Call::{self, Finish, Mark, Start, Take};
use common::build;

fn tree(text: &str, calls: &[Call]) -> SyntaxTree {
    let calls = [&[Start(CompilationUnit)], calls, &[Take(Eof), Finish]].concat();
    let tree = build(text, JavaVersion::NEWEST, &calls).unwrap();
    assert_eq!(check(&tree), Ok(()));
    tree
}

/// The calls for a node that holds tokens, among them one name of one part. A node with no name is
/// marked, as the parser marks one that lacks a child.
fn node(kind: SyntaxKind, tokens: &[SyntaxKind]) -> Vec<Call> {
    let mut calls = vec![Start(kind)];
    for &token in tokens {
        if token == Identifier {
            calls.extend([Start(Name), Take(token), Finish]);
        } else {
            calls.push(Take(token));
        }
    }
    if !tokens.contains(&Identifier) {
        calls.push(Mark);
    }
    calls.push(Finish);
    calls
}

fn text<'t>(view: Option<impl ast::TypedNode<'t>>) -> Option<&'t str> {
    view.map(|view| view.syntax().text())
}

#[test]
fn a_file_gives_its_declarations() {
    let mut calls = node(PackageDecl, &[PackageKw, Identifier, Semi]);
    calls.push(Take(Semi));
    calls.extend(node(ImportDecl, &[ImportKw, Identifier, Semi]));
    calls.extend(node(ImportDecl, &[ImportKw, Identifier, Semi]));
    let tree = tree("package a;;import b;import c;", &calls);
    let file = ast::CompilationUnit::cast(tree.root()).unwrap();
    assert_eq!(text(file.package_decl()), Some("package a;"));
    let names: Vec<_> = file
        .import_decls()
        .map(|import| text(import.name()).unwrap())
        .collect();
    assert_eq!(names, ["b", "c"]);
    assert_eq!(file.syntax(), tree.root());
}

#[test]
fn a_file_without_declarations_gives_none() {
    let tree = tree("", &[]);
    let file = ast::CompilationUnit::cast(tree.root()).unwrap();
    assert_eq!(file.package_decl(), None);
    assert_eq!(file.import_decls().count(), 0);
}

#[test]
fn a_package_declaration_gives_its_name() {
    for (source, tokens, name) in [
        ("package a;", &[PackageKw, Identifier, Semi][..], Some("a")),
        ("package ;", &[PackageKw, Semi], None),
    ] {
        let tree = tree(source, &node(PackageDecl, tokens));
        let package = ast::PackageDecl::cast(tree.root().first_child().unwrap()).unwrap();
        assert_eq!(text(package.name()), name);
    }
}

#[test]
fn an_import_gives_each_of_its_parts() {
    type Row<'a> = (&'a str, &'a [SyntaxKind], [Option<&'a str>; 4]);
    let rows: &[Row<'_>] = &[
        (
            "import static a.*;",
            &[ImportKw, StaticKw, Identifier, Dot, Star, Semi],
            [Some("static"), None, Some("a"), Some("*")],
        ),
        (
            "import module a;",
            &[ImportKw, ModuleKw, Identifier, Semi],
            [None, Some("module"), Some("a"), None],
        ),
        ("import", &[ImportKw], [None; 4]),
        (
            "import static .*;",
            &[ImportKw, StaticKw, Dot, Star, Semi],
            [Some("static"), None, None, Some("*")],
        ),
    ];
    for &(source, tokens, expected) in rows {
        let tree = tree(source, &node(ImportDecl, tokens));
        let import = ast::ImportDecl::cast(tree.root().first_child().unwrap()).unwrap();
        let token = |token: Option<SyntaxToken<'_>>| token.map(|token| token.text().to_owned());
        let found = [
            token(import.static_kw()),
            token(import.module_kw()),
            text(import.name()).map(str::to_owned),
            token(import.star()),
        ];
        assert_eq!(found.each_ref().map(Option::as_deref), expected, "{source}");
    }
}

#[test]
fn a_name_gives_its_parts() {
    let calls = [
        Start(Error),
        Start(Name),
        Take(Identifier),
        Take(Dot),
        Take(Identifier),
        Take(Dot),
        Finish,
        Finish,
    ];
    let tree = tree("a /**/ . b.", &calls);
    let error = tree.root().first_child().unwrap();
    let name = ast::Name::cast(error.first_child().unwrap()).unwrap();
    let parts: Vec<_> = name.parts().map(SyntaxToken::text).collect();
    assert_eq!(parts, ["a", "b"]);
    assert_eq!(ast::Error::cast(error).unwrap().syntax(), error);
}

#[test]
fn a_node_of_another_kind_has_no_view() {
    let tree = tree("a", &node(Error, &[Identifier]));
    let views = |node: SyntaxNode<'_>| {
        [
            ast::CompilationUnit::cast(node).is_some(),
            ast::PackageDecl::cast(node).is_some(),
            ast::ImportDecl::cast(node).is_some(),
            ast::Name::cast(node).is_some(),
            ast::Error::cast(node).is_some(),
        ]
    };
    let found: Vec<_> = tree.nodes().map(views).collect();
    assert_eq!(
        found,
        [
            [true, false, false, false, false],
            [false, false, false, false, true],
            [false, false, false, true, false],
        ]
    );
}
