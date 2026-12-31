//! Formatting a whole file.

use std::collections::{BTreeMap, BTreeSet};

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::SyntaxTree;
use ferrocup_text::{TextEdit, TextRange};

use crate::edits::Printed;
use crate::error::FormatError;
use crate::formatter::Formatter;
use crate::printer::{PrintOptions, print};
use crate::ranges::touched;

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

/// The edits of [`format()`] that lay out what the ranges touch: each statement, member, import or other
/// unit of the file, as a whole. `docs/design/formatter.md` says what a unit is. The ranges can be in
/// any order and can overlap. One that holds no more than whitespace gives no edit.
///
/// The indent of the line after a unit stays as it is when the ranges do not touch that line, so an edit
/// can be less than the one that [`format()`] has there.
///
/// # Errors
///
/// Those of [`format()`], wherever in the file the reason is.
pub fn format_ranges(
    tree: &SyntaxTree,
    settings: &FormatterSettings,
    ranges: &[TextRange],
) -> Result<Vec<TextEdit>, FormatError> {
    let printed = print_tree(tree, settings)?;
    let is_touched = touched(tree, &printed, ranges);
    let is_kept = |piece| is_touched.get(piece) == Some(&true);
    Ok(printed.edits_of(tree.text(), is_kept)?)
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
    // Documentation comments whose layouts turn out not to read back. The file is laid out again with
    // them only moved. That is no round of the strings, and each time there are more of them.
    let mut refused = BTreeSet::new();
    loop {
        let mut formatter = Formatter::new(tree, settings)
            .with_pieces(pieces.clone())
            .with_refused(refused.clone());
        formatter.node(tree.root());
        let document = formatter.finish()?;
        let mut printed = print(&document, tree, PrintOptions::from(settings))?;
        if !printed.refused.is_empty() {
            refused.extend(printed.refused);
            continue;
        }
        if printed.shorter.is_empty() || rounds == MOST_ROUNDS {
            return Ok(printed);
        }
        pieces.extend(printed.shorter.drain(..));
        rounds += 1;
    }
}

/// How often a file is laid out for its strings at most. One more time is needed for strings that are
/// joined, and again only for some that are inside each other. A documentation comment that is refused
/// causes a layout that is not counted here.
const MOST_ROUNDS: u32 = 8;
