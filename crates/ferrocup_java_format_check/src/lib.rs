//! The check that formatting kept the program and its comments.
//!
//! [`kept`] compares the tree of a file with the tree of what the formatter made of it: every node,
//! every token and every comment. It shares no code with the formatter and never asks it what it
//! did, so one mistake cannot be in both.
//!
//! The design document is `docs/design/formatter.md`.

mod directives;
mod entries;
mod imports;
mod modifiers;
mod regions;
mod removals;

use std::fmt;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::SyntaxTree;
use ferrocup_text::TextRange;

use entries::entries;

/// What the result of formatting has that the file did not, or the reverse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difference {
    /// The two trees were read as two Java versions, so they cannot be compared.
    Version,
    /// The file or the result has a syntax error that its tree shows.
    SyntaxError,
    /// A node, a token or a comment is not the same. This is the first.
    Changed {
        /// Where it is in the file.
        before: TextRange,
        /// Where it is in the result.
        after: TextRange,
    },
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version => f.write_str("the two were read as two versions of Java"),
            Self::SyntaxError => f.write_str("the file or the result has a syntax error"),
            Self::Changed { before, after } => {
                write!(
                    f,
                    "what is at {before} is not what is at {after} of the result"
                )
            }
        }
    }
}

impl std::error::Error for Difference {}

/// Checks that `after`, the tree of a formatted file, is the program that `before` is, with the same
/// comments.
///
/// The layout may differ: the whitespace between tokens. What of it is written as a Unicode escape
/// has to be the same, but for half of a line terminator whose other half is a byte, and for the
/// Ctrl-Z that ends a file. In a comment and in a text block, the line endings may differ, and the
/// spaces before one or between one and an escaped line feed. The later lines of a comment may have
/// moved together, and a `//` may have got a space after it, where `docs/design/format-style.md` has
/// one.
///
/// While their options are on, the imports may be in another order, each with its comments, and one
/// that adds nothing may be gone. The directives of a module may be in the guide's order, each with
/// its comments. Keyword modifiers with no annotation between them may be in the style's order, with
/// the comments among them where they were. The suffix of a `long` literal may have become `L`.
/// Semicolons that declare and do nothing may be gone, and the empty parentheses of an annotation.
/// Everything else has to be the same too, in the same order.
///
/// A tree does not show every error of its file. The caller has the list that the parser gives with
/// each tree. It never formats a file with an error, and takes a result with one for a difference
/// without asking here.
///
/// # Errors
///
/// Gives the first difference.
pub fn kept(
    before: &SyntaxTree,
    after: &SyntaxTree,
    settings: &FormatterSettings,
) -> Result<(), Difference> {
    if before.version() != after.version() {
        return Err(Difference::Version);
    }
    // The tree of a file with an error can have the nodes and the tokens of another program.
    if before.has_errors() || after.has_errors() {
        return Err(Difference::SyntaxError);
    }
    let (before_tree, after_tree) = (before, after);
    let (mut before, after) = (entries(before, settings), entries(after, settings));
    removals::allow(&mut before, &after, settings);
    imports::allow((before_tree, &mut before), (after_tree, &after), settings);
    directives::allow(before_tree, &mut before, &after, settings);
    modifiers::allow(&mut before, &after, settings);
    let pairs = || before.iter().zip(&after);
    // Both lists end in the end of the file, which is nowhere else, so when one is longer, a pair
    // before that differs. A node around a difference has another number of entries too, and says
    // less of where it is.
    let changed = pairs()
        .find(|(before, after)| !before.is_like(after))
        .or_else(|| pairs().find(|(before, after)| before.beneath != after.beneath));
    match changed {
        Some((before, after)) => Err(Difference::Changed {
            before: before.range,
            after: after.range,
        }),
        None => Ok(()),
    }
}
