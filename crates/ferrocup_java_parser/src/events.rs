//! What the grammar records, and the loop that makes a tree of it.

use std::sync::Arc;

use ferrocup_java_lexer::Lexed;
use ferrocup_java_syntax::{BuildError, SyntaxKind, SyntaxTree, TreeBuilder};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

/// One step of the grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// A node starts here, and its kind is not known yet. When it is given up it stays this, and
    /// starts nothing.
    Open,
    /// A node of a kind starts here.
    Start {
        kind: SyntaxKind,
        /// Where the event of the node that was put around this one later is. That node starts here
        /// too.
        wrapper: Option<usize>,
    },
    /// The next token is read as a kind.
    Token(SyntaxKind),
    /// The innermost open node finishes.
    Finish,
    /// The innermost open node lacks something.
    Missing,
}

/// Makes the tree that the events describe.
pub(crate) fn build(
    mut events: Vec<Event>,
    text: Arc<SourceText>,
    lexed: Lexed,
    version: JavaVersion,
) -> Result<SyntaxTree, BuildError> {
    let mut builder = TreeBuilder::new(text, lexed, version);
    let mut starts = Vec::new();
    for index in 0..events.len() {
        match events.get(index) {
            None | Some(Event::Open) => {}
            Some(Event::Start { .. }) => {
                // The node, then what was put around it, then around that. Each event is taken once,
                // so that a wrapper does not start again at its own place.
                let mut next = Some(index);
                while let Some(event) = next.and_then(|index| events.get_mut(index))
                    && let Event::Start { kind, wrapper } = *event
                {
                    *event = Event::Open;
                    starts.push(kind);
                    next = wrapper;
                }
                while let Some(kind) = starts.pop() {
                    builder.start_node(kind);
                }
            }
            Some(&Event::Token(kind)) => builder.token(kind),
            Some(Event::Finish) => builder.finish_node(),
            Some(Event::Missing) => builder.mark_error(),
        }
    }
    builder.finish()
}
