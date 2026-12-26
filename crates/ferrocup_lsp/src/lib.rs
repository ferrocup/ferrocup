//! The language server: what an editor talks to, in the Language Server Protocol, over a stream of
//! bytes in and one out.
//!
//! [`serve`] runs the whole server on the streams it is handed, and says how it was stopped. This
//! crate never opens standard input or standard output, and never exits.
//!
//! A message is read from its frame and written into one by [`read_message`] and
//! [`write_message`], which the fuzz target for the framing calls too.
//!
//! [`file_path`] turns the address that an editor gives a document into a path.
//!
//! The design document is `docs/design/language-server.md`.

mod address;
mod documents;
#[cfg(test)]
mod editor_model;
mod edits;
mod framing;
mod message;
mod problems;
mod server;
mod work;
mod workers;

pub use address::file_path;
pub use framing::{FrameError, MAX_BODY, MAX_HEADER_LINE, read_message, write_message};
pub use server::{PROTOCOL_VERSION, Stopped, serve};
pub use workers::PanicReport;
