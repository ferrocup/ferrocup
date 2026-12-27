//! Formatting a whole file.

use std::collections::BTreeMap;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::SyntaxTree;
use ferrocup_text::TextEdit;

use crate::edits::Printed;
use crate::error::FormatError;
use crate::formatter::Formatter;
use crate::printer::{PrintOptions, print};

/// The edits that lay out the file that `tree` is of. They are in order, and there is none when the
/// file is formatted already.
///
/// The formatter works for every value that `settings` can hold.
///
/// A tree does not show every error of its file. The caller has the list that the parser gives with
/// the tree, and formats no file with an error in it.
///
/// Call it on a thread that was started with [`STACK_SIZE`](ferrocup_java_syntax::STACK_SIZE) bytes
/// of stack, because its rules may recurse over nested code.
///
/// # Errors
///
/// Refuses a tree that shows a syntax error, and a result that is too large. A mistake that the
/// formatter finds in its own work is an error too. The file is then to be left as it is.
pub fn format(
    tree: &SyntaxTree,
    settings: &FormatterSettings,
) -> Result<Vec<TextEdit>, FormatError> {
    Ok(print_tree(tree, settings)?.edits(tree.text())?)
}

/// The formatted text that the edits of [`format()`] give, with where each part of it came from.
///
/// # Errors
///
/// Those of [`format()`].
pub fn print_tree(tree: &SyntaxTree, settings: &FormatterSettings) -> Result<Printed, FormatError> {
    if tree.has_errors() {
        return Err(FormatError::SyntaxError);
    }
    // Strings that are joined can fit on a line where they did not before, so that what is around them is
    // laid out once more, with the pieces that they have now. Each time some take less room.
    let mut pieces = BTreeMap::new();
    let mut rounds = 1;
    loop {
        let mut formatter = Formatter::new(tree, settings).with_pieces(pieces.clone());
        formatter.node(tree.root());
        let document = formatter.finish()?;
        let mut printed = print(&document, tree, PrintOptions::from(settings))?;
        if printed.shorter.is_empty() || rounds == MOST_ROUNDS {
            return Ok(printed);
        }
        pieces.extend(printed.shorter.drain(..));
        rounds += 1;
    }
}

/// How often a file is laid out at most. One more time is needed for strings that are joined, and again
/// only for some that are inside each other.
const MOST_ROUNDS: u32 = 8;
