//! One form for every error and finding, and how it is shown.
//!
//! Whoever finds a problem builds a [`Diagnostic`] from what it knows: how serious the problem is,
//! what is wrong, and where in the text. It never learns the path of what it read, so a diagnostic
//! holds none.
//!
//! [`to_text`] turns the diagnostics of one file into the text a person reads: one line that a
//! script can read too, the line of source with a marker under the part meant, and notes. It is
//! given the path and the text.
//!
//! This crate returns text and never prints it. It reads no file, no folder and no clock.
//!
//! The design document is `docs/design/diagnostics.md`.

mod cut;
mod diagnostic;
mod text_form;

pub use diagnostic::{Diagnostic, Note, NoteKind, Severity, sort};
pub use text_form::{Part, ShowError, Shown, Subject, to_text};
