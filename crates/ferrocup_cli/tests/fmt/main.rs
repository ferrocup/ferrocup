//! `ferr fmt`, run as a person runs it in a folder made for the test. The snapshots are the same on
//! every platform. They hold what every file has afterwards too.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    reason = "tests make the files that `ferr` formats"
)]

mod arguments;
mod check;
mod files;
mod lines;
mod nested;
mod nesting;
mod project;
mod stdin;
mod threads;
