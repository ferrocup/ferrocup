//! Reads the text of one Java file into a syntax tree and a list of syntax errors.
//!
//! [`parse`] gives a tree for any text, and the tree's text is the file's, byte for byte. Its work
//! grows with the size of the file and no faster: the feature `count-looks` counts it. It recurses over
//! nested Java, so its caller gives it a thread with [`STACK_SIZE`] bytes of stack, and
//! [`NESTING_LIMIT`] bounds how deep it goes.
//!
//! The design document is `docs/design/parser.md`.

mod constructs;
mod errors;
mod events;
mod grammar;
mod parser;
mod tokens;

use std::fmt;
use std::sync::Arc;

use ferrocup_java_lexer::lex;
use ferrocup_java_syntax::{BuildError, SyntaxTree};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

pub use constructs::{Construct, PreviewConstruct};
pub use errors::{Expected, Found, Rule, SyntaxError, SyntaxErrorKind};
pub use ferrocup_java_syntax::STACK_SIZE;

use parser::Parser;

/// How deep nodes may nest in a tree, the root and one last error node included.
///
/// It is 32 times the depth of the deepest tree in the corpus. `docs/design/parser.md` has the rules
/// that set it, together with [`STACK_SIZE`]. Windows is not measured yet.
pub const NESTING_LIMIT: usize = 1_000;

/// What the parser makes of a file.
#[derive(Debug)]
pub struct Parsed {
    /// The tree, which holds every byte of the file, whatever is wrong with it.
    pub tree: SyntaxTree,
    /// What is wrong, the lexer's errors included, in order of where each starts. A file has a syntax
    /// error when there is one here, whatever the marks of the tree say.
    pub errors: Vec<SyntaxError>,
    /// How many times the parser looked at a token. The same file gives the same number everywhere.
    #[cfg(feature = "count-looks")]
    pub looks: u64,
}

/// The parser described a tree that the builder refused. It is a mistake in Ferrocup, and says
/// nothing about the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParserBug(pub BuildError);

impl fmt::Display for ParserBug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the parser described a wrong tree: {}", self.0)
    }
}

impl std::error::Error for ParserBug {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

/// Parses a file as a Java version.
///
/// Call it on a thread that was started with [`STACK_SIZE`] bytes of stack. On a smaller one, a file
/// that is nested close to [`NESTING_LIMIT`] may overflow the stack, which ends the process.
///
/// # Errors
///
/// Gives an error only for a mistake in Ferrocup. Any text gives a tree, however broken it is.
pub fn parse(text: &Arc<SourceText>, version: JavaVersion) -> Result<Parsed, ParserBug> {
    let lexed = lex(text, version);
    let mut parser = Parser::new(text, &lexed, version);
    grammar::compilation_unit(&mut parser);
    let output = parser.finish();
    let tree = events::build(output.events, Arc::clone(text), lexed, version).map_err(ParserBug)?;
    Ok(Parsed {
        tree,
        errors: output.errors,
        #[cfg(feature = "count-looks")]
        looks: output.looks,
    })
}
