//! The Markdown inside the hand-written comments whose files are named `commonmark-*`.

use std::fmt::Write as _;
use std::iter;

use expect_test::expect_file;
use ferrocup_java_doc::{DocNode, DocPiece, NodeKind, PieceKind, parse_markdown};
use ferrocup_java_version::JavaVersion;

use crate::{comments, inputs, is_markdown};

/// What the lines of a file have before the content of a comment.
const MARGIN: &str = "\n    ///";

/// The nodes that each comment gives. They were compared with those of the JDK's parser.
#[test]
fn the_nodes_of_every_comment_are_as_they_were() {
    let mut written = String::new();
    for (name, text, _) in inputs() {
        if !name.starts_with("commonmark-") {
            continue;
        }
        writeln!(written, "## {name}").expect("a string can be written to");
        for lines in comments(&text, JavaVersion::NEWEST) {
            if !is_markdown(&text, lines[0]) {
                continue;
            }
            let comment = parse_markdown(&text, &lines, JavaVersion::NEWEST).expect(&name);
            let shown = |node: DocNode<'_>| {
                let text = &text.as_str()[node.range().to_usize()];
                text.replace(MARGIN, "\n")
            };
            writeln!(written, "\n{:?}", shown(comment.root())).expect("a string can be written to");
            for node in comment.nodes() {
                if matches!(node.kind(), NodeKind::Comment | NodeKind::Description) {
                    continue;
                }
                let around = iter::successors(node.parent(), |node| node.parent());
                let indentation = "  ".repeat(around.count());
                writeln!(written, "{indentation}{:?} {:?}", node.kind(), shown(node))
                    .expect("a string can be written to");
            }
            let marks = comment.pieces();
            let marks = marks.filter(|piece| piece.kind() == PieceKind::Mark);
            let marks: Vec<&str> = marks.map(DocPiece::text).collect();
            writeln!(written, "    marks: {}", marks.join(" "))
                .expect("a string can be written to");
        }
        written.push('\n');
    }
    expect_file![concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/snapshots/commonmark.txt"
    )]
    .assert_eq(&written);
}
