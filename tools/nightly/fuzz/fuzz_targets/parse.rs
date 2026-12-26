//! Parses any text, and checks what the parser promises of a result.
//!
//! The first byte picks the Java version, and its highest bit picks how the rest is read: as the
//! bytes of a file, which are dropped when no Java file can hold them, or as a list of words of Java,
//! some of them inside more brackets than the parser's limit.
#![no_main]
#![expect(
    clippy::disallowed_types,
    reason = "`fuzz_target!` expands to code that opens a file, which no code of Ferrocup does here"
)]
#![expect(clippy::expect_used, reason = "a target stops at what is wrong")]

use std::sync::Arc;
use std::thread;

use ferrocup_java_lexer::{LexErrorKind, Token, lex};
use ferrocup_java_parser::{
    Construct, NESTING_LIMIT, Parsed, STACK_SIZE, SyntaxError, SyntaxErrorKind, parse,
};
use ferrocup_java_syntax::{WalkEvent, check, doc_comment, doc_comments};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;
use ferrocup_tool_fuzz::{DEEP, java_version, java_words};
use libfuzzer_sys::fuzz_target;

const _: () = assert!(DEEP > NESTING_LIMIT);

/// The most looks at a token that the parser may take for each token of a file. Runs of this target saw
/// 21 at most, in the four tokens `@::interface@`. A file of a thousand of those takes 19 for each.
const LOOKS_PER_TOKEN: u64 = 40;

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let text = if first < 0x80 {
        SourceText::from_bytes(rest.to_vec())
    } else {
        SourceText::from_string(java_words(rest))
    };
    if let Ok(text) = text {
        let text = Arc::new(text);
        // The code of a fuzz target is instrumented, and may use more stack than `ferr` gives a
        // thread. A panic on this thread ends the target, as on its own.
        thread::scope(|scope| {
            thread::Builder::new()
                .stack_size(4 * STACK_SIZE)
                .spawn_scoped(scope, || check_parser(&text, java_version(first)))
                .expect("the system starts a thread");
        });
    }
});

fn check_parser(text: &Arc<SourceText>, version: JavaVersion) {
    let Parsed {
        tree,
        errors,
        looks,
    } = parse(text, version).expect("the parser describes a right tree");
    assert_eq!(check(&tree), Ok(()));
    assert_eq!(tree.text().as_str(), text.as_str());

    // The tree has the lexer's tokens, one for one.
    let lexed = lex(text, version);
    let count = u64::try_from(lexed.tokens.len()).unwrap_or(u64::MAX);
    let tokens = tree.tokens().map(|token| Token {
        kind: token.lexer_kind(),
        range: token.range(),
    });
    assert!(tokens.eq(lexed.tokens));

    let mut depth = 0;
    for event in tree.root().walk() {
        match event {
            WalkEvent::Enter(_) => depth += 1,
            WalkEvent::Leave(_) => depth -= 1,
        }
        assert!(depth <= NESTING_LIMIT);
    }

    let comments = doc_comments(&tree);
    assert!(comments.is_sorted_by_key(|comment| comment.first()));
    for node in tree.nodes() {
        if let Some(comment) = doc_comment(node.id(), &tree) {
            assert!(comment.last() < node.first_token().id());
            let place = comments.binary_search_by_key(&comment.first(), |comment| comment.first());
            let found = place.ok().and_then(|place| comments.get(place));
            assert_eq!(found, Some(&comment));
        }
    }

    assert!(errors.is_sorted_by_key(|error| error.range.start()));
    for error in &errors {
        assert!(text.as_str().get(error.range.to_usize()).is_some());
    }
    assert!(!tree.has_errors() || !errors.is_empty());
    let reports = |construct: Construct| {
        let is_it = |error: &&SyntaxError| matches!(error.kind, SyntaxErrorKind::NeedsVersion { construct: it, .. } if it == construct);
        errors.iter().filter(is_it).count()
    };
    for error in lexed.errors {
        if let LexErrorKind::NeedsVersion { construct, .. } = error.kind {
            assert_eq!(reports(construct.into()), 1);
        } else {
            let kind = SyntaxErrorKind::Lex(error.kind);
            assert!(errors.contains(&SyntaxError {
                range: error.range,
                kind
            }));
        }
    }
    for &construct in Construct::ALL {
        assert!(reports(construct) <= 1);
    }
    assert!(
        looks <= LOOKS_PER_TOKEN * count,
        "{looks} looks at {count} tokens"
    );
}
