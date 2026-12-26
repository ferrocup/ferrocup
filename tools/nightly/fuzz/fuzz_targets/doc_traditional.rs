//! Parses any text as a traditional documentation comment, and checks what the parser promises of a
//! result.
//!
//! The first byte picks the Java version, and its highest bit picks how the rest is read: as text, or
//! as a list of the parts that a documentation comment is made of.
#![no_main]
#![expect(
    clippy::disallowed_types,
    reason = "`fuzz_target!` expands to code that opens a file, which no code of Ferrocup does here"
)]
#![expect(clippy::expect_used, reason = "a target stops at what is wrong")]

use std::sync::Arc;

use ferrocup_java_doc::{DocError, NESTING_LIMIT, NodeKind, check, parse_traditional};
use ferrocup_text::{Offset, SourceText, TextRange};
use ferrocup_tool_fuzz::{doc_text, java_version};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let content = if first < 0x80 {
        String::from_utf8_lossy(rest).into_owned()
    } else {
        doc_text(rest)
    };
    // What is around the comment is not the parser's to read.
    let text = format!("/**{content}*/ /** a */");
    let end = text.len() - " /** a */".len();
    let Ok(text) = SourceText::from_string(text) else {
        return;
    };
    let text = Arc::new(text);
    let offset = |at| Offset::from_usize(at).expect("the text is small enough to be a file");
    let range = TextRange::new(offset(0), offset(end)).expect("it starts before it ends");
    let version = java_version(first);
    let comment = parse_traditional(&text, range, version);
    // The content can end so that the `*/` is something else.
    if matches!(comment, Err(DocError::NotAComment(_))) {
        return;
    }
    let comment = comment.expect("the parser describes a right tree");
    // The pieces are the comment, no piece is empty or cuts anything, nodes nest and problems are
    // inside.
    assert_eq!(check(&comment), Ok(()));
    assert!(
        comment
            .problems()
            .is_sorted_by_key(|problem| problem.range.start())
    );
    for node in comment.nodes() {
        let around = std::iter::successors(Some(node), |node| node.parent());
        let tags = around.filter(|node| node.kind() == NodeKind::InlineTag);
        assert!(tags.count() <= NESTING_LIMIT);
    }
    let again = parse_traditional(&text, range, version).expect("it was parsed before");
    assert_eq!(comment.problems(), again.problems());
    let nodes = comment.nodes().map(|node| (node.kind(), node.range()));
    assert!(nodes.eq(again.nodes().map(|node| (node.kind(), node.range()))));
    let pieces = comment.pieces().map(|piece| (piece.kind(), piece.range()));
    assert!(pieces.eq(again.pieces().map(|piece| (piece.kind(), piece.range()))));
});
