//! Trees made by hand, for the tests of the tree and of its builder.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose texts are always right"
)]

use std::sync::Arc;

use ferrocup_java_lexer::{Lexed, lex};
use ferrocup_java_syntax::{BuildError, SyntaxKind, SyntaxTree, TreeBuilder};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

/// One call of the builder.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Call {
    Start(SyntaxKind),
    Take(SyntaxKind),
    Finish,
    Mark,
}

/// What the builder makes of a text, lexed as a Java version, and of these calls.
pub(crate) fn build(
    text: &str,
    version: JavaVersion,
    calls: &[Call],
) -> Result<SyntaxTree, BuildError> {
    let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
    let lexed = lex(&text, version);
    build_lexed(text, lexed, version, calls)
}

/// The same, of tokens made by hand.
pub(crate) fn build_lexed(
    text: Arc<SourceText>,
    lexed: Lexed,
    version: JavaVersion,
    calls: &[Call],
) -> Result<SyntaxTree, BuildError> {
    let mut builder = TreeBuilder::new(text, lexed, version);
    for &call in calls {
        match call {
            Call::Start(kind) => builder.start_node(kind),
            Call::Take(kind) => builder.token(kind),
            Call::Finish => builder.finish_node(),
            Call::Mark => builder.mark_error(),
        }
    }
    builder.finish()
}
