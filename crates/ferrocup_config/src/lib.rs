//! Reads the text of a `ferrocup.toml`, and matches a path against patterns.
//!
//! [`read`] turns the text into [`Settings`], and each value keeps the place it was written. When
//! the text has mistakes, it gives every one of them as a [`Problem`] instead.
//! [`Settings::to_toml`] writes settings as such a text again.
//!
//! A [`PatternList`] holds the patterns of one list of a `ferrocup.toml` or of one `.gitignore` file,
//! and [`find_match`] says which of them matches a path. [`left_out`](left_out()) says from them what
//! leaves a path out.
//!
//! [`PathFacts`] is what is known about a path: its [`Settings`] or why it has none, and what leaves
//! it out. Whoever reads the files fills it in. The words for a path without settings, and for one
//! whose facts cannot be given, are here, so that every caller shows the same.
//!
//! This crate is given text and returns values. It reads no file, no environment variable and no
//! clock, so what a file says depends on its text alone.
//!
//! The design document is `docs/design/config.md`.

mod closest;
mod facts;
mod formatter;
mod keys;
mod left_out;
mod line;
mod patterns;
mod problem;
mod read;
mod settings;
mod text_path;
mod version_line;
mod write;

pub use facts::{
    FactsError, FactsErrorKind, FactsWarning, NoSettings, PathFacts, ReadFailure, closest,
};
pub use formatter::{FormatterSettings, LineEnding, MarkerFault};
pub use left_out::{ConfigurationHit, GitignoreHit, LeftOut, left_out};
pub use line::PatternFault;
pub use patterns::{Entry, Match, PatternList, find_match};
pub use problem::{KeyAdvice, Problem, ProblemKind, to_diagnostics};
pub use read::{ConfigFile, read};
pub use settings::{Origin, Setting, Settings};
pub use text_path::{Kind, TextPath};
pub use version_line::{FERROCUP_VERSION, FERROCUP_VERSION_EXPRESSION};
pub use write::toml_string;
