//! Reads the text of a `ferrocup.toml`.
//!
//! [`read`] turns the text into [`Settings`], and each value keeps the place it was written. When
//! the text has mistakes, it gives every one of them as a [`Problem`] instead.
//!
//! This crate is given text and returns values. It reads no file, no environment variable and no
//! clock, so what a file says depends on its text alone.
//!
//! The design document is `docs/design/config.md`.

mod closest;
mod keys;
mod problem;
mod read;
mod settings;
mod version_line;

pub use problem::{KeyAdvice, Problem, ProblemKind};
pub use read::{ConfigFile, read};
pub use settings::{Entry, Origin, Setting, Settings};
pub use version_line::{FERROCUP_VERSION, FERROCUP_VERSION_EXPRESSION};
