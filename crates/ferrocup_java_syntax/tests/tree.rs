//! A finished tree, read in every way there is.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose trees are always right"
)]

mod common;

use std::sync::Arc;
use std::thread;

use expect_test::{Expect, expect};
use ferrocup_java_lexer::{TokenKind, lex};
use ferrocup_java_syntax::SyntaxKind::{
    CompilationUnit, Dot, Eof, Error, Identifier, ImportDecl, ImportKw, Minus, Name, NonSealedKw,
    PackageDecl, PackageKw, RecordKw, Semi, Star, StaticKw,
};
use ferrocup_java_syntax::{NodeId, SyntaxElement, SyntaxKind, SyntaxTree, WalkEvent, check};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

use common::Call::{self, Finish, Mark, Start, Take};
use common::{build, build_lexed};

const TEXT: &str = "// a\npackage b /* c */ . d;\n\nimport static e.*; // f\n";

/// The tree of [`TEXT`].
fn sample() -> SyntaxTree {
    let tree = build(
        TEXT,
        JavaVersion::NEWEST,
        &[
            Start(CompilationUnit),
            Start(PackageDecl),
            Take(PackageKw),
            Start(Name),
            Take(Identifier),
            Take(Dot),
            Take(Identifier),
            Finish,
            Take(Semi),
            Finish,
            Start(ImportDecl),
            Take(ImportKw),
            Take(StaticKw),
            Start(Name),
            Take(Identifier),
            Finish,
            Take(Dot),
            Take(Star),
            Take(Semi),
            Finish,
            Take(Eof),
            Finish,
        ],
    )
    .unwrap();
    assert_eq!(check(&tree), Ok(()));
    tree
}

/// Compares the printed form of a tree that holds only the tokens given.
fn prints(text: &str, calls: &[Call], expected: &Expect) {
    let tree = build(text, JavaVersion::NEWEST, calls).unwrap();
    assert_eq!(check(&tree), Ok(()));
    expected.assert_eq(&format!("{tree:?}"));
}

fn range(start: u32, end: u32) -> TextRange {
    TextRange::new(Offset::new(start), Offset::new(end)).unwrap()
}

#[test]
fn a_skipped_token_goes_to_the_innermost_node_around_it() {
    expect![[r#"
        CompilationUnit@0..53
          LineComment@0..4 "// a"
          LineTerminator@4..5 "\n"
          PackageDecl@5..27
            PackageKw@5..12 "package"
            Whitespace@12..13 " "
            Name@13..26
              Identifier@13..14 "b"
              Whitespace@14..15 " "
              BlockComment@15..22 "/* c */"
              Whitespace@22..23 " "
              Dot@23..24 "."
              Whitespace@24..25 " "
              Identifier@25..26 "d"
            Semi@26..27 ";"
          LineTerminator@27..28 "\n"
          LineTerminator@28..29 "\n"
          ImportDecl@29..47
            ImportKw@29..35 "import"
            Whitespace@35..36 " "
            StaticKw@36..42 "static"
            Whitespace@42..43 " "
            Name@43..44
              Identifier@43..44 "e"
            Dot@44..45 "."
            Star@45..46 "*"
            Semi@46..47 ";"
          Whitespace@47..48 " "
          LineComment@48..52 "// f"
          LineTerminator@52..53 "\n"
          Eof@53..53 ""

    "#]]
    .assert_debug_eq(&sample());
}

#[test]
fn an_error_marks_its_node_and_every_node_around_it() {
    // The parser found something missing in the package declaration.
    prints(
        "package a;import",
        &[
            Start(CompilationUnit),
            Start(PackageDecl),
            Take(PackageKw),
            Start(Name),
            Take(Identifier),
            Mark,
            Finish,
            Take(Semi),
            Finish,
            Start(ImportDecl),
            Take(ImportKw),
            Finish,
            Take(Eof),
            Finish,
        ],
        &expect![[r#"
            CompilationUnit!@0..16
              PackageDecl!@0..10
                PackageKw@0..7 "package"
                Whitespace@7..8 " "
                Name!@8..9
                  Identifier@8..9 "a"
                Semi@9..10 ";"
              ImportDecl@10..16
                ImportKw@10..16 "import"
              Eof@16..16 ""
        "#]],
    );
    // The lexer found text that starts no token, inside the name, and an unclosed comment.
    prints(
        "package a.#b; /*",
        &[
            Start(CompilationUnit),
            Start(PackageDecl),
            Take(PackageKw),
            Start(Name),
            Take(Identifier),
            Take(Dot),
            Take(Identifier),
            Finish,
            Take(Semi),
            Finish,
            Take(Eof),
            Finish,
        ],
        &expect![[r##"
            CompilationUnit!@0..16
              PackageDecl!@0..13
                PackageKw@0..7 "package"
                Whitespace@7..8 " "
                Name!@8..12
                  Identifier@8..9 "a"
                  Dot@9..10 "."
                  ErrorToken@10..11 "#"
                  Identifier@11..12 "b"
                Semi@12..13 ";"
              Whitespace@13..14 " "
              BlockComment@14..16 "/*"
              Eof@16..16 ""
        "##]],
    );
    // The parser could not place a token.
    prints(
        "-",
        &[
            Start(CompilationUnit),
            Start(Error),
            Take(Minus),
            Finish,
            Take(Eof),
            Finish,
        ],
        &expect![[r#"
            CompilationUnit!@0..1
              Error!@0..1
                Minus@0..1 "-"
              Eof@1..1 ""
        "#]],
    );
    assert!(!sample().has_errors());
}

#[test]
fn an_error_of_the_lexer_at_the_end_of_the_text_marks_the_root() {
    let text = Arc::new(SourceText::from_string(String::new()).unwrap());
    let mut lexed = lex(&text, JavaVersion::NEWEST);
    lexed.errors.push(ferrocup_java_lexer::LexError {
        kind: ferrocup_java_lexer::LexErrorKind::UnexpectedCharacters,
        range: range(0, 0),
    });
    let calls = [Start(CompilationUnit), Take(Eof), Finish];
    let tree = build_lexed(text, lexed, JavaVersion::NEWEST, &calls).unwrap();
    assert!(tree.has_errors());
}

#[test]
fn a_contextual_keyword_keeps_its_token_and_changes_its_kind() {
    // An escape, and a zero-width space, which a name ignores.
    let record = concat!("rec\\", "u006frd\u{200B}");
    let sealed = concat!("non\\", "u002dsealed");
    let tree = build(
        &format!("{record} {sealed}"),
        JavaVersion::NEWEST,
        &[
            Start(CompilationUnit),
            Start(Error),
            Take(RecordKw),
            Take(NonSealedKw),
            Take(NonSealedKw),
            Take(NonSealedKw),
            Finish,
            Take(Eof),
            Finish,
        ],
    )
    .unwrap();
    assert_eq!(check(&tree), Ok(()));
    let tokens: Vec<_> = tree
        .tokens()
        .map(|token| (token.kind(), token.lexer_kind()))
        .collect();
    assert_eq!(
        tokens,
        [
            (RecordKw, TokenKind::Identifier),
            (SyntaxKind::Whitespace, TokenKind::Whitespace),
            (NonSealedKw, TokenKind::Identifier),
            (NonSealedKw, TokenKind::Minus),
            (NonSealedKw, TokenKind::Identifier),
            (Eof, TokenKind::Eof),
        ]
    );
}

#[test]
fn the_tree_keeps_its_text_and_its_version() {
    let tree = build(
        "",
        JavaVersion::JAVA_11,
        &[Start(CompilationUnit), Take(Eof), Finish],
    )
    .unwrap();
    assert_eq!(check(&tree), Ok(()));
    assert_eq!(tree.version(), JavaVersion::JAVA_11);
    assert_eq!(tree.root().range(), range(0, 0));
    assert_eq!(sample().text().as_str(), TEXT);
    let joined: String = sample()
        .tokens()
        .map(ferrocup_java_syntax::SyntaxToken::text)
        .collect();
    assert_eq!(joined, TEXT);
}

#[test]
fn a_node_gives_its_neighbours() {
    let tree = sample();
    let [package, import] = tree.root().children().collect::<Vec<_>>()[..] else {
        panic!("two declarations")
    };
    assert_eq!(package.kind(), PackageDecl);
    assert_eq!(package.text(), "package b /* c */ . d;");
    assert_eq!(package.next_sibling(), Some(import));
    assert_eq!(import.next_sibling(), None);
    assert_eq!(tree.root().next_sibling(), None);
    assert_eq!(tree.root().parent(), None);
    assert_eq!(import.parent(), Some(tree.root()));

    let name = import.first_child().unwrap();
    assert_eq!(name.first_child(), None);
    assert_eq!(
        name.ancestors()
            .map(ferrocup_java_syntax::SyntaxNode::kind)
            .collect::<Vec<_>>(),
        [Name, ImportDecl, CompilationUnit]
    );
    assert!(import.contains(name) && import.contains(import));
    assert!(!name.contains(import) && !package.contains(name));
    assert_eq!(import.first_token().kind(), ImportKw);
    assert_eq!(import.last_token().kind(), Semi);

    let kinds: Vec<_> = import
        .children_with_tokens()
        .filter(|child| !child.kind().is_skipped())
        .map(SyntaxElement::kind)
        .collect();
    assert_eq!(kinds, [ImportKw, StaticKw, Name, Dot, Star, Semi]);
}

#[test]
fn a_walk_enters_and_leaves_each_node() {
    let tree = sample();
    let import = tree.root().children().last().unwrap();
    let name = import.first_child().unwrap();
    assert_eq!(
        import.walk().collect::<Vec<_>>(),
        [
            WalkEvent::Enter(import),
            WalkEvent::Enter(name),
            WalkEvent::Leave(name),
            WalkEvent::Leave(import),
        ]
    );
    assert_eq!(tree.root().walk().count(), 2 * tree.nodes().len());
}

#[test]
fn a_token_gives_its_neighbours_and_the_node_that_holds_it() {
    let tree = sample();
    let tokens: Vec<_> = tree.tokens().collect();
    for pair in tokens.windows(2) {
        assert_eq!(pair[0].next(), Some(pair[1]));
        assert_eq!(pair[1].previous(), Some(pair[0]));
    }
    assert_eq!(tokens[0].previous(), None);
    assert_eq!(tokens[tokens.len() - 1].next(), None);
    let backwards: Vec<_> = tree.tokens().rev().collect();
    assert!(backwards.iter().rev().eq(&tokens));

    let holders: Vec<_> = tokens
        .iter()
        .filter(|token| token.text().starts_with('/'))
        .map(|token| (token.text(), token.parent().kind()))
        .collect();
    assert_eq!(
        holders,
        [
            ("// a", CompilationUnit),
            ("/* c */", Name),
            ("// f", CompilationUnit),
        ]
    );
}

#[test]
fn a_place_gives_its_token_and_the_node_around_it() {
    let tree = sample();
    let token = |at| {
        tree.token_at(Offset::new(at))
            .map(ferrocup_java_syntax::SyntaxToken::text)
    };
    assert_eq!(token(0), Some("// a"));
    assert_eq!(token(3), Some("// a"));
    assert_eq!(token(4), Some("\n"));
    assert_eq!(token(5), Some("package"));
    let end = u32::try_from(TEXT.len()).unwrap();
    assert_eq!(token(end), Some(""));
    assert_eq!(token(end + 1), None);

    let node = |start, end| {
        tree.covering_node(range(start, end))
            .map(ferrocup_java_syntax::SyntaxNode::kind)
    };
    assert_eq!(node(13, 14), Some(Name));
    assert_eq!(node(13, 26), Some(Name));
    assert_eq!(node(12, 14), Some(PackageDecl));
    assert_eq!(node(5, 27), Some(PackageDecl));
    assert_eq!(node(4, 6), Some(CompilationUnit));
    assert_eq!(node(26, 26), Some(PackageDecl));
    assert_eq!(node(end, end), Some(CompilationUnit));
    assert_eq!(node(0, end), Some(CompilationUnit));
    assert_eq!(node(0, end + 1), None);
}

#[test]
fn a_number_leads_back_to_its_node_or_token() {
    let tree = sample();
    for node in tree.nodes() {
        assert_eq!(tree.node(node.id()), Some(node));
    }
    for (index, token) in tree.tokens().enumerate() {
        assert_eq!(token.id().index(), index);
        assert_eq!(tree.token(token.id()), Some(token));
    }
    assert_eq!(tree.node(NodeId::ROOT), Some(tree.root()));
    // A number of another tree may have no node here, and two trees never share one.
    let small = build(
        "",
        JavaVersion::NEWEST,
        &[Start(CompilationUnit), Take(Eof), Finish],
    )
    .unwrap();
    let last = tree.nodes().last().unwrap();
    assert_eq!(small.node(last.id()), None);
    assert_eq!(small.token(tree.root().last_token().id()), None);
    assert_ne!(small.root(), tree.root());
}

#[test]
fn a_tree_a_million_nodes_deep_uses_no_more_stack_than_a_shallow_one() {
    const DEPTH: usize = 1_000_000;
    let work = || {
        let mut calls = vec![Start(CompilationUnit)];
        calls.extend([Start(Error)].repeat(DEPTH));
        calls.push(Take(Identifier));
        calls.extend([Finish].repeat(DEPTH));
        calls.extend([Take(Eof), Finish]);
        let tree = build(" a ", JavaVersion::NEWEST, &calls).unwrap();

        // Every way to walk a tree, but its printed form: that indents each line by its depth.
        assert_eq!(check(&tree), Ok(()));
        let deepest = tree.nodes().last().unwrap();
        assert_eq!(deepest.ancestors().count(), DEPTH + 1);
        assert_eq!(tree.covering_node(range(1, 2)), Some(deepest));
        assert_eq!(tree.root().walk().count(), 2 * (DEPTH + 1));
        drop(tree);
    };
    thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(work)
        .unwrap()
        .join()
        .unwrap();
}
