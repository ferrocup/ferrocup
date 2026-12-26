//! Touches the file system, for every other crate of Ferrocup.
//!
//! A [`FilePath`] is the one form of a path. It is worked out from the text that a person gave, and
//! gives the text that is shown and the text that patterns are matched against. [`current_folder`]
//! gives the folder that a relative path starts from. A [`Workspace`] reads files as text,
//! and gives the [facts](Workspace::facts) of a path: the settings that apply to it, from the closest
//! `ferrocup.toml`, and what leaves it out, with the `.gitignore` files up to its root.
//! It also [walks](Workspace::walk) from the paths that a person names to the Java files below them,
//! says why a walk does [not reach](Workspace::not_reached) a file, and [writes](Workspace::write) a
//! new text into a file. Once a [`StopFlag`] is set, a walk ends and no write starts.
//!
//! [`run`] shares out work on many files, such as those of a walk, between threads.
//!
//! No other crate that ships touches the file system, and the lints in `clippy.toml` hold that. Here
//! one private module does.
//!
//! The design document is `docs/design/workspace.md`.

mod disk;
mod facts;
mod folders;
mod path;
mod run;
mod stop;
mod walk;
mod workspace;
mod write;

pub use disk::current_folder;
pub use facts::{FERROCUP_TOML, GITIGNORE};
pub use path::{FilePath, PathError};
pub use run::{Outcome, SpawnError, available_threads, run};
pub use stop::StopFlag;
pub use walk::{Found, NotReached, PassedOver, Walk, WalkError, WalkErrorKind};
pub use workspace::{ReadError, Workspace};
pub use write::{WriteError, WriteFailure, Written};
