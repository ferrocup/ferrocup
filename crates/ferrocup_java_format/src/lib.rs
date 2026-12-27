//! The formatter.
//!
//! [`format`](format()) takes the syntax tree of a file and the options, and gives the edits that lay
//! the file out. It reads no file and parses nothing.
//!
//! Each kind of node has a rule, which describes a layout. A layout is described as a [`Document`], a flat list of elements that a [`DocumentBuilder`] is
//! given one by one. The text of a document comes from the file's tokens, and the builder counts
//! them: a document that drops a token, holds one twice or has two in the wrong order is not
//! finished, and is an [`InternalError`].
//!
//! [`print()`] turns a document into text. It decides which lines break. The [`Printed`] text gives
//! the edits that make the file into it.
//!
//! The design document is `docs/design/formatter.md`.

mod braces;
mod count;
mod directives;
mod doc_comments;
mod doc_lines;
mod document;
mod edits;
mod error;
mod format;
mod formatter;
mod imports;
mod lines;
mod modifiers;
mod parts;
mod printer;
mod ranges;
mod regions;
mod removals;
mod rewrites;
mod rules;
mod strings;
mod text_blocks;
mod tokens;
mod tree;

pub use document::{Document, DocumentBuilder, GroupId, IndentKind};
pub use edits::Printed;
pub use error::{FormatError, InternalError};
pub use format::{format, format_ranges, print_tree};
pub use printer::{PrintOptions, TooLarge, print};
pub use rewrites::{MadeText, RewriteKind};
pub use tokens::Tokens;

/// The count of the steps that a thread's documents have taken, for the tests that the work grows
/// with the file and no faster.
#[cfg(test)]
mod work {
    use std::cell::Cell;

    thread_local! {
        static STEPS: Cell<usize> = const { Cell::new(0) };
    }

    /// Counts `steps` more.
    pub(crate) fn add(steps: usize) {
        STEPS.set(STEPS.get() + steps);
    }

    /// How many steps `run` takes.
    pub(crate) fn of(run: impl FnOnce()) -> usize {
        let before = STEPS.get();
        run();
        STEPS.get() - before
    }
}
