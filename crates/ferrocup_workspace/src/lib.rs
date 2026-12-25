//! Touches the file system, for every other crate of Ferrocup.
//!
//! A [`FilePath`] is the one form of a path. It is worked out from the text that a person gave, and
//! gives the text that is shown and the text that patterns are matched against. [`current_folder`]
//! gives the folder that a relative path starts from.
//!
//! No other crate that ships touches the file system, and the lints in `clippy.toml` hold that. Here
//! one private module does.
//!
//! The design document is `docs/design/workspace.md`.

mod disk;
mod path;

pub use disk::current_folder;
pub use path::{FilePath, PathError};
