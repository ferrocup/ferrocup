//! The map of comments of trees made by hand. The parser's tests have more of them, in trees that are
//! parsed from Java.

mod common;

use ferrocup_java_syntax::SyntaxKind::{
    CompilationUnit, Eof, Error, Identifier, LParen, Name, PackageDecl, PackageKw, Semi,
};
use ferrocup_java_syntax::{CommentMap, Element, NodeId, Placement, check_comments};
use ferrocup_java_version::JavaVersion;

use common::Call::{Finish, Mark, Start, Take};
use common::build;

#[test]
fn a_comment_belongs_to_a_child_of_the_node_around_it() {
    let calls = [
        Start(CompilationUnit),
        Start(PackageDecl),
        Take(PackageKw),
        Start(Name),
        Take(Identifier),
        Finish,
        Take(Semi),
        Finish,
        Take(Eof),
        Finish,
    ];
    let text = "// a\npackage /* b */ c /* d */; // e";
    let tree = build(text, JavaVersion::NEWEST, &calls).unwrap();
    assert_eq!(check_comments(&tree), Ok(()));

    let map = CommentMap::new(&tree);
    let package = tree.root().first_child().unwrap();
    let name = package.first_child().unwrap();
    let semi = package.last_token();
    let of = |of: Element| {
        let comments = map.leading(of).iter().chain(map.trailing(of));
        let texts = comments.map(|comment| tree.token(comment.token).unwrap().text());
        texts.collect::<Vec<_>>()
    };
    assert_eq!(of(package.into()), ["// a", "// e"]);
    assert_eq!(of(name.into()), ["/* b */"]);
    assert_eq!(of(semi.into()), ["/* d */"]);
    assert_eq!(of(name.first_token().into()), [""; 0]);
    assert_eq!(map.comments().len(), 4);
}

/// The map without some tokens says what the map of the text without them does.
#[test]
fn a_token_that_is_left_out_has_no_comments() {
    let package = |has_more: bool| {
        let start = [
            Start(CompilationUnit),
            Start(PackageDecl),
            Take(PackageKw),
            Start(Name),
            Take(Identifier),
            Finish,
            Take(Semi),
            Finish,
        ];
        let more = [Start(Error), Take(Semi), Finish];
        let more = if has_more { &more[..] } else { &[] };
        [&start[..], more, &[Take(Eof), Finish]].concat()
    };
    for (text, result) in [
        ("package a; ; // b", "package a;   // b"),
        ("package a; /* b */ ; // c", "package a; /* b */   // c"),
        ("package a;\n// b\n;\n// c", "package a;\n// b\n\n// c"),
        (
            "// a\npackage a; /** b */ ; /* c */",
            "// a\npackage a; /** b */   /* c */",
        ),
    ] {
        let tree = build(text, JavaVersion::NEWEST, &package(true)).unwrap();
        let without = build(result, JavaVersion::NEWEST, &package(false)).unwrap();
        let mut semicolons = tree.tokens().filter(|token| token.kind() == Semi);
        let index = semicolons.next_back().unwrap().id().get();
        let semicolon = index..index + 1;
        let left_out = CommentMap::without(&tree, std::slice::from_ref(&semicolon));
        let places = |map: &CommentMap| {
            let comments = map.comments().iter();
            let places = comments.map(|comment| {
                (
                    comment.placement,
                    comment.element,
                    comment.line_breaks_before,
                    comment.line_breaks_after,
                )
            });
            places.collect::<Vec<_>>()
        };
        assert_eq!(
            places(&left_out),
            places(&CommentMap::new(&without)),
            "{text}"
        );
        assert_ne!(places(&left_out), places(&CommentMap::new(&tree)), "{text}");
    }
}

#[test]
fn a_node_whose_first_token_is_left_out_starts_with_the_next() {
    let calls = [
        Start(CompilationUnit),
        Start(PackageDecl),
        Take(PackageKw),
        Start(Name),
        Take(Identifier),
        Finish,
        Take(Semi),
        Finish,
        Take(Eof),
        Finish,
    ];
    let tree = build("/* a */ package b;", JavaVersion::NEWEST, &calls).unwrap();
    let package = tree.root().first_child().unwrap();
    let keyword = package.first_token().id().get();
    let keyword = keyword..keyword + 1;
    let map = CommentMap::without(&tree, std::slice::from_ref(&keyword));
    assert_eq!(map.leading(package).len(), 1);
}

#[test]
fn a_node_that_ends_in_an_opening_bracket_is_no_edge() {
    let calls = [
        Start(CompilationUnit),
        Start(Error),
        Take(LParen),
        Mark,
        Finish,
        Take(Eof),
        Finish,
    ];
    let tree = build("( /* a */", JavaVersion::NEWEST, &calls).unwrap();
    assert_eq!(check_comments(&tree), Ok(()));
    let map = CommentMap::new(&tree);
    let error = tree.root().first_child().unwrap();
    let [comment] = map.trailing(error) else {
        panic!("{map:?}");
    };
    assert_eq!(comment.placement, Placement::Trailing);
    assert_eq!(comment.enclosing, NodeId::ROOT);
}

#[test]
fn a_file_with_nothing_in_it_has_no_comment() {
    let calls = [Start(CompilationUnit), Take(Eof), Finish];
    let tree = build("", JavaVersion::OLDEST, &calls).unwrap();
    assert_eq!(check_comments(&tree), Ok(()));
    assert_eq!(CommentMap::new(&tree).comments(), []);
}
