//! The workspace on the disk. Each test makes a folder of its own and removes it.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::unwrap_used,
    reason = "tests make the files that they read, and one that can't fails"
)]

mod gitignore;
mod read;
mod settings;
mod spelling;
mod temp;
mod walk;
mod write;
