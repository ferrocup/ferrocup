//! Fuzzes the reading of the language server's messages from a stream. No bytes may make it panic
//! or hang, and for every stream, until the reader gives an error or the end:
//!
//! - a body is the bytes that follow its header, and nothing past it is read;
//! - no body has more bytes than the limit;
//! - a body that is written again reads back the same.
//!
//! The first byte of an input says how the rest is read. An odd one makes it the stream itself. An
//! even one makes each byte of the rest pick a piece of a frame, because random bytes seldom make a
//! header.
#![no_main]
#![expect(
    clippy::disallowed_types,
    reason = "`fuzz_target!` expands to code that opens a file"
)]

use ferrocup_lsp::{FrameError, MAX_BODY, read_message, write_message};
use libfuzzer_sys::fuzz_target;

/// The pieces that a byte picks from.
const PIECES: &[&str] = &[
    "Content-Length: ",
    "content-length:",
    "Content-Type: x",
    "\r\n",
    "\r\n\r\n",
    "\n",
    "\r",
    ":",
    " ",
    "0",
    "1",
    "2",
    "7",
    "67108864",
    "67108865",
    "99999999999999999999",
    "+",
    "{}",
    "null",
    "é",
    "a line that is not short, so that a few of them are over the limit of a header line",
    "Content-Length: 2\r\n\r\n{}",
];

/// The stream that an input describes.
fn stream(data: &[u8]) -> Vec<u8> {
    match data.split_first() {
        Some((mode, rest)) if mode & 1 == 0 => rest
            .iter()
            .filter_map(|&byte| PIECES.get(usize::from(byte) % PIECES.len()))
            .flat_map(|piece| piece.bytes())
            .collect(),
        Some((_, rest)) => rest.to_vec(),
        None => Vec::new(),
    }
}

fuzz_target!(|data: &[u8]| {
    let stream = stream(data);
    let mut input = &stream[..];
    loop {
        let before = input;
        match read_message(&mut input) {
            Ok(Some(body)) => {
                assert!(body.len() <= MAX_BODY);
                let read = before.strip_suffix(input);
                let header = read.and_then(|read| read.strip_suffix(&body[..]));
                assert!(header.is_some_and(|header| header.ends_with(b"\n")));

                let mut written = Vec::new();
                assert!(write_message(&mut written, &body).is_ok());
                let mut written = &written[..];
                assert_eq!(read_message(&mut written), Ok(Some(body)));
                assert_eq!(read_message(&mut written), Ok(None));
            }
            Ok(None) => {
                assert_eq!(before, b"");
                break;
            }
            Err(error) => {
                assert_ne!(error, FrameError::Unreadable, "memory can always be read");
                break;
            }
        }
    }
});
