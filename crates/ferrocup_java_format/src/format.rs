//! Formatting a whole file.

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::SyntaxTree;
use ferrocup_text::TextEdit;

use crate::document::DocumentBuilder;
use crate::edits::Printed;
use crate::error::FormatError;
use crate::printer::{PrintOptions, print};
use crate::rules;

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
    let mut builder = DocumentBuilder::new(tree);
    rules::node(&mut builder, tree.root());
    let document = builder.finish()?;
    Ok(print(&document, tree, PrintOptions::from(settings))?)
}
