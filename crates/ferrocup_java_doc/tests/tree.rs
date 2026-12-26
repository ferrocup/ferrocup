//! Tests of the tree of a documentation comment, which is built here by hand.
#![expect(clippy::unwrap_used, reason = "a test stops at a tree that is refused")]

use std::sync::Arc;

use expect_test::expect;
use ferrocup_java_doc::{
    BuildError, DocBuilder, DocComment, DocElement, DocNode, DocPiece, DocProblem, DocProblemKind,
    NodeKind, PieceKind, check,
};
use ferrocup_text::{Offset, SourceText, TextRange};

fn range(start: u32, end: u32) -> TextRange {
    TextRange::new(Offset::new(start), Offset::new(end)).unwrap()
}

/// A builder for the comment at `at` in `text`.
fn builder(text: &str, at: TextRange) -> DocBuilder {
    let text = SourceText::from_string(text.to_owned()).unwrap();
    DocBuilder::new(Arc::new(text), at)
}

/// The tree of the comment in `int a; /** b {@code c} */ int d;`.
fn small() -> DocComment {
    let mut builder = builder("int a; /** b {@code c} */ int d;", range(7, 25));
    builder.start_node(NodeKind::Comment);
    builder.piece(PieceKind::Open, range(7, 10));
    builder.piece(PieceKind::Whitespace, range(10, 11));
    builder.start_node(NodeKind::Description);
    builder.piece(PieceKind::Text, range(11, 12));
    builder.piece(PieceKind::Whitespace, range(12, 13));
    builder.start_node(NodeKind::InlineTag);
    builder.piece(PieceKind::Mark, range(13, 15));
    builder.piece(PieceKind::Name, range(15, 19));
    builder.piece(PieceKind::Whitespace, range(19, 20));
    builder.piece(PieceKind::Text, range(20, 21));
    builder.piece(PieceKind::Mark, range(21, 22));
    builder.finish_node();
    builder.finish_node();
    builder.piece(PieceKind::Whitespace, range(22, 23));
    builder.piece(PieceKind::Close, range(23, 25));
    builder.finish_node();
    builder.problem(DocProblem {
        kind: DocProblemKind::UnexpectedContent,
        range: range(20, 21),
    });
    builder.finish().unwrap()
}

#[test]
fn a_tree_is_printed_with_its_nodes_its_pieces_and_its_problems() {
    let comment = small();
    check(&comment).unwrap();
    expect![[r#"
        Comment@7..25
          Open@7..10 "/**"
          Whitespace@10..11 " "
          Description@11..22
            Text@11..12 "b"
            Whitespace@12..13 " "
            InlineTag@13..22
              Mark@13..15 "{@"
              Name@15..19 "code"
              Whitespace@19..20 " "
              Text@20..21 "c"
              Mark@21..22 "}"
          Whitespace@22..23 " "
          Close@23..25 "*/"
        UnexpectedContent@20..21
    "#]]
    .assert_eq(&format!("{comment:?}"));
}

#[test]
fn a_tree_is_read_by_its_handles() {
    let comment = small();
    let kinds: Vec<_> = comment.nodes().map(DocNode::kind).collect();
    assert_eq!(
        kinds,
        [
            NodeKind::Comment,
            NodeKind::Description,
            NodeKind::InlineTag
        ]
    );
    let description = comment.root().children().next().unwrap();
    assert_eq!(description.text(), "b {@code c}");
    assert_eq!(description.parent(), Some(comment.root()));
    assert_eq!(comment.root().parent(), None);
    let tag = description.children().next().unwrap();
    assert_eq!(tag.pieces().count(), 5);
    assert_eq!(tag.children().count(), 0);
    let held: Vec<_> = description
        .children_with_pieces()
        .map(|child| match child {
            DocElement::Node(node) => node.text(),
            DocElement::Piece(piece) => piece.text(),
        })
        .collect();
    assert_eq!(held, ["b", " ", "{@code c}"]);
    let words: String = comment
        .pieces()
        .filter(|piece| !piece.kind().is_frame())
        .map(DocPiece::text)
        .collect();
    assert_eq!(words, " b {@code c} ");
    // A handle is of one tree, and not of another that looks alike.
    assert_ne!(small().root(), comment.root());
}

/// What the builder says of `/** a */` when `calls` are made inside its root.
fn refused(calls: impl FnOnce(&mut DocBuilder)) -> BuildError {
    let mut builder = builder("/** a */", range(0, 8));
    builder.start_node(NodeKind::Comment);
    calls(&mut builder);
    builder.finish_node();
    builder.finish().unwrap_err()
}

#[test]
fn a_tree_that_does_not_cover_every_byte_is_refused() {
    let text = |builder: &mut DocBuilder, start, end| {
        builder.piece(PieceKind::Text, range(start, end));
    };
    // A gap at the start, between two pieces and at the end.
    assert_eq!(
        refused(|builder| text(builder, 1, 8)),
        BuildError::WrongPiece(range(1, 8))
    );
    assert_eq!(
        refused(|builder| {
            text(builder, 0, 3);
            text(builder, 4, 8);
        }),
        BuildError::WrongPiece(range(4, 8))
    );
    assert_eq!(
        refused(|builder| text(builder, 0, 7)),
        BuildError::NotCovered(Offset::new(7))
    );
    // A byte in two pieces, a piece that is empty, and one that leaves the comment.
    assert_eq!(
        refused(|builder| {
            text(builder, 0, 4);
            text(builder, 3, 8);
        }),
        BuildError::WrongPiece(range(3, 8))
    );
    assert_eq!(
        refused(|builder| text(builder, 0, 0)),
        BuildError::WrongPiece(range(0, 0))
    );
    assert_eq!(
        refused(|builder| text(builder, 0, 9)),
        BuildError::WrongPiece(range(0, 9))
    );
}

#[test]
fn a_piece_that_cuts_a_character_is_refused() {
    let mut builder = builder("/**é*/", range(0, 7));
    builder.start_node(NodeKind::Comment);
    builder.piece(PieceKind::Text, range(0, 4));
    // The first wrong call is the one that is told.
    builder.finish_node();
    builder.finish_node();
    assert_eq!(
        builder.finish().unwrap_err(),
        BuildError::WrongPiece(range(0, 4))
    );
}

#[test]
fn nodes_that_do_not_nest_are_refused() {
    let open = |builder: &mut DocBuilder| builder.piece(PieceKind::Open, range(0, 8));
    assert_eq!(
        refused(|builder| {
            builder.start_node(NodeKind::Description);
            open(builder);
        }),
        BuildError::UnfinishedNodes(1)
    );
    assert_eq!(
        refused(|builder| {
            builder.start_node(NodeKind::Entity);
            builder.finish_node();
        }),
        BuildError::EmptyNode(NodeKind::Entity)
    );
    assert_eq!(
        refused(|builder| builder.start_node(NodeKind::Comment)),
        BuildError::NotOneRoot
    );
    assert_eq!(
        refused(|builder| {
            open(builder);
            builder.finish_node();
        }),
        BuildError::NoOpenNode
    );
    // A second node beside the root, and a piece outside it.
    assert_eq!(
        refused(|builder| {
            open(builder);
            builder.finish_node();
            builder.start_node(NodeKind::Description);
        }),
        BuildError::NotOneRoot
    );
    assert_eq!(
        refused(|builder| {
            builder.piece(PieceKind::Open, range(0, 3));
            builder.finish_node();
            builder.piece(PieceKind::Text, range(3, 8));
        }),
        BuildError::NoOpenNode
    );
}

#[test]
fn a_builder_with_no_comment_is_refused() {
    let with = |text, at| builder(text, at).finish().unwrap_err();
    assert_eq!(with("/***/", range(0, 5)), BuildError::NotOneRoot);
    assert_eq!(
        with("/***/", range(0, 6)),
        BuildError::NotInTheText(range(0, 6))
    );
    assert_eq!(
        with("é", range(1, 2)),
        BuildError::NotInTheText(range(1, 2))
    );
    let mut outer = builder("/***/", range(0, 5));
    outer.start_node(NodeKind::Description);
    assert_eq!(outer.finish().unwrap_err(), BuildError::NotOneRoot);
}

#[test]
fn a_problem_outside_the_comment_is_refused() {
    let problem = DocProblem {
        kind: DocProblemKind::MalformedHtml,
        range: range(6, 9),
    };
    assert_eq!(
        refused(|builder| {
            builder.piece(PieceKind::Open, range(0, 8));
            builder.problem(problem);
        }),
        BuildError::ProblemOutside(problem)
    );
}

#[test]
fn a_deep_tree_is_built_printed_and_checked_without_recursion() {
    const DEPTH: usize = 2_000;
    let build = || {
        let mut builder = builder("/***/", range(0, 5));
        builder.start_node(NodeKind::Comment);
        for _ in 0..DEPTH {
            builder.start_node(NodeKind::Description);
        }
        builder.piece(PieceKind::Open, range(0, 5));
        for _ in 0..=DEPTH {
            builder.finish_node();
        }
        let comment = builder.finish().unwrap();
        check(&comment).unwrap();
        assert_eq!(comment.nodes().count(), DEPTH + 1);
        assert_eq!(format!("{comment:?}").lines().count(), DEPTH + 2);
    };
    // A frame for each level would not fit.
    let thread = std::thread::Builder::new().stack_size(64 * 1024);
    thread.spawn(build).unwrap().join().unwrap();
}
