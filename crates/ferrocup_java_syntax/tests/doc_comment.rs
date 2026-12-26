//! The documentation comments of trees made by hand. The parser's tests have more of them, in trees
//! that are parsed from Java.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose trees are always right"
)]

mod common;

use ferrocup_java_syntax::SyntaxKind::{
    CompilationUnit, Eof, Identifier, ImportDecl, ImportKw, Name, PackageDecl, PackageKw, Semi,
};
use ferrocup_java_syntax::{
    DocCommentForm, NodeId, SyntaxToken, SyntaxTree, doc_comment, doc_comments,
};
use ferrocup_java_version::JavaVersion;

use common::Call::{Finish, Mark, Start, Take};
use common::build;

/// The tree of one package declaration, or of one import, and of what is around it.
fn tree(text: &str, version: JavaVersion) -> SyntaxTree {
    let (declaration, keyword) = if text.contains("import") {
        (ImportDecl, ImportKw)
    } else {
        (PackageDecl, PackageKw)
    };
    let calls = [
        Start(CompilationUnit),
        Start(declaration),
        Take(keyword),
        Start(Name),
        Take(Identifier),
        Finish,
        Take(Semi),
        Finish,
        Take(Eof),
        Finish,
    ];
    build(text, version, &calls).unwrap()
}

fn documentation(text: &str, version: JavaVersion) -> Option<String> {
    let tree = tree(text, version);
    let declaration = tree.root().first_child().unwrap();
    let comment = doc_comment(declaration.id(), &tree)?;
    assert!(doc_comments(&tree).contains(&comment));
    let range = comment.range(&tree).to_usize();
    tree.text().as_str().get(range).map(str::to_owned)
}

#[test]
fn a_comment_is_found_before_a_declaration() {
    let newest = JavaVersion::NEWEST;
    let of = |text| documentation(text, newest);
    assert_eq!(of("/** a */ package b;"), Some("/** a */".to_owned()));
    assert_eq!(
        of("//\n/// a\n\t/// b\npackage c;"),
        Some("/// a\n\t/// b".to_owned())
    );
    assert_eq!(of("package b; /** a */"), None);
    assert_eq!(of("package /** a */ b;"), None);
    assert_eq!(of("/** a */ import b;"), None);
}

#[test]
fn text_that_starts_no_token_ends_the_search() {
    assert_eq!(
        documentation("/** a */ # package b;", JavaVersion::NEWEST),
        None
    );
}

#[test]
fn a_node_that_is_no_declaration_has_none() {
    let tree = tree("/** a */ package b;", JavaVersion::NEWEST);
    assert_eq!(doc_comment(NodeId::ROOT, &tree), None);
    let name = tree.nodes().last().unwrap();
    assert_eq!(name.kind(), Name);
    assert_eq!(doc_comment(name.id(), &tree), None);
}

#[test]
fn a_comment_says_which_tokens_it_is() {
    let text = "/// a\n /// b\npackage c;";
    let tree = tree(text, JavaVersion::JAVA_23);
    let all = doc_comments(&tree);
    let [comment] = all[..] else {
        panic!("{all:?}");
    };
    assert_eq!(comment.form(), DocCommentForm::Markdown);
    let tokens: Vec<_> = comment.tokens(&tree).map(SyntaxToken::id).collect();
    assert_eq!(tokens, [comment.first(), comment.last()]);
    assert_eq!(comment.last().index(), 3);
    assert_eq!(documentation(text, JavaVersion::JAVA_22), None);
}

#[test]
fn a_declaration_with_an_error_has_its_comment_too() {
    let calls = [
        Start(CompilationUnit),
        Start(PackageDecl),
        Take(PackageKw),
        Mark,
        Finish,
        Take(Eof),
        Finish,
    ];
    let tree = build("/** a */ package", JavaVersion::JAVA_8, &calls).unwrap();
    let declaration = tree.root().first_child().unwrap();
    assert!(declaration.holds_error());
    assert!(doc_comment(declaration.id(), &tree).is_some());
}
