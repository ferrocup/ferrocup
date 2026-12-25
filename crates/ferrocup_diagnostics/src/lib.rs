//! One form for every error and finding.
//!
//! Whoever finds a problem builds a [`Diagnostic`] from what it knows: how serious the problem is,
//! what is wrong, and where in the text. It never learns the path of what it read, so a diagnostic
//! holds none.
//!
//! This crate prints nothing, and reads no file, no folder and no clock.
//!
//! The design document is `docs/design/diagnostics.md`.

mod diagnostic;

pub use diagnostic::{Diagnostic, Note, NoteKind, Severity, sort};
