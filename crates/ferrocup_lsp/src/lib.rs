//! The language server: what an editor talks to, in the Language Server Protocol, over a stream of
//! bytes in and one out.
//!
//! A message is read from its frame and written into one by [`read_message`] and
//! [`write_message`]. This crate never opens standard input or standard output: it is handed the
//! streams.
//!
//! The design document is `docs/design/language-server.md`.

mod framing;

pub use framing::{FrameError, MAX_BODY, MAX_HEADER_LINE, read_message, write_message};
