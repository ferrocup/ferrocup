//! Positions in a file's text, and what is worked out from them.
//!
//! Every part of Ferrocup points into a file the same way: by a byte offset into the text as it was
//! read, or by a range of two of them. A file's bytes become a [`SourceText`] in one place, which
//! refuses what Ferrocup does not read. Lines and columns are worked out when they are asked for,
//! with the column in the unit the caller names. Every change to a text is a list of edits.
//!
//! What a person is shown of a text is its printed form, and the column in display cells is counted
//! from that form.
//!
//! This crate knows nothing of Java, of paths or of files.
//!
//! The design document is `docs/design/text.md`.

mod edit;
mod lines;
mod printed;
mod range;
mod source;
mod width;

pub use edit::{EditError, TextEdit, apply_edits};
pub use lines::{ColumnUnit, LineColumn, LineIndex, PositionError};
pub use printed::{PrintedCharacter, PrintedKind, printed_form};
pub use range::{Offset, TextRange};
pub use source::{SourceText, TextError};
pub use width::text_width;
