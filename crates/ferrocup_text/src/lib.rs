//! Positions in a file's text, and what is worked out from them.
//!
//! Every part of Ferrocup points into a file the same way: by a byte offset into the text as it was
//! read, or by a range of two of them. This crate knows nothing of Java, of paths or of files.
//!
//! The design document is `docs/design/text.md`.

mod range;

pub use range::{Offset, TextRange};
