//! Every decision about one file's result, for every caller that formats.
//!
//! There are two steps. [`admit`] says from the facts of a path whether its text is read at all, or is
//! left out, or is reported. [`format`](format()) then says what becomes of the text: it is formatted,
//! or it is reported and left as it is, or Ferrocup itself failed on it.
//!
//! This crate is given values and returns a value. It reads no file, starts no thread, prints
//! nothing, and can't tell what its caller does with the result. So a file on the disk, standard
//! input and a document in an editor get the same one.
//!
//! The design document is `docs/design/engine.md`.

mod admit;
mod format;
mod reported;

pub use admit::{Admission, Skipped, admit};
pub use format::{Failure, FileResult, Part, format};
pub use reported::{Reason, Reported, SYNTAX_ERRORS_SHOWN};
