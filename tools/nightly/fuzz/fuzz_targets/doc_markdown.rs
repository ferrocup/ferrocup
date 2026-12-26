//! Parses any text as a Markdown documentation comment, and checks what the parser promises of a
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

use ferrocup_java_doc::{DocError, parse_markdown};
use ferrocup_text::{Offset, SourceText, TextRange};
use ferrocup_tool_fuzz::{check_comment, java_version, markdown_text};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let content = if first < 0x80 {
        String::from_utf8_lossy(rest).into_owned()
    } else {
        markdown_text(rest)
    };
    // What is around the lines is not the parser's to read.
    let mut text = "a".to_owned();
    let mut lines = Vec::new();
    for line in content.split(['\n', '\r']) {
        text.push_str("\n ");
        let start = text.len();
        text.push_str("///");
        text.push_str(line);
        lines.push((start, text.len()));
    }
    let Ok(text) = SourceText::from_string(text) else {
        return;
    };
    let text = Arc::new(text);
    let offset = |at| Offset::from_usize(at).expect("the text is small enough to be a file");
    let range = |(start, end)| {
        TextRange::new(offset(start), offset(end)).expect("it starts before it ends")
    };
    let lines: Vec<TextRange> = lines.into_iter().map(range).collect();
    let version = java_version(first);
    let comment = parse_markdown(&text, &lines, version);
    // A Unicode escape in a line can end it.
    if matches!(comment, Err(DocError::NotAComment(_))) {
        return;
    }
    let comment = comment.expect("the parser describes a right tree");
    let again = parse_markdown(&text, &lines, version).expect("it was parsed before");
    check_comment(&comment, &again);
});
