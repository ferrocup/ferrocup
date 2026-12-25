//! The framing of messages: a header, an empty line, and the body.
//!
//! The header is the "base protocol" of the Language Server Protocol specification, version 3.17:
//! lines of the form `Name: value`, of which `Content-Length` gives the number of bytes in the
//! body.

use std::fmt;
use std::io::{self, BufRead, Read, Write};

/// The most bytes in a line of a header, its line ending included.
pub const MAX_HEADER_LINE: usize = 1024;

/// The most bytes in the body of a message.
pub const MAX_BODY: usize = 64 * 1024 * 1024;

/// Why a frame could not be read. The stream is then at an unknown place, so nothing after it can
/// be read either.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    /// Reading from the stream failed.
    Unreadable,
    /// The input ended inside a frame.
    EndedInside,
    /// A line of the header has more than [`MAX_HEADER_LINE`] bytes.
    LongHeaderLine,
    /// A line of the header has no colon.
    NoColon,
    /// The header has no `Content-Length`, or its last one is not a number.
    NoLength,
    /// The last `Content-Length` is more than [`MAX_BODY`].
    LongBody,
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => write!(f, "the input could not be read"),
            Self::EndedInside => write!(f, "the input ended inside a message"),
            Self::LongHeaderLine => write!(
                f,
                "a line of a message's header has more than {MAX_HEADER_LINE} bytes"
            ),
            Self::NoColon => write!(f, "a line of a message's header has no colon"),
            Self::NoLength => write!(f, "a message's header has no usable `Content-Length`"),
            Self::LongBody => write!(f, "a message has more than {MAX_BODY} bytes"),
        }
    }
}

impl std::error::Error for FrameError {}

/// Reads one message and gives its body, or `None` when the input ends before another starts.
///
/// It reads nothing past the end of the body. The body is only bytes: nothing here looks into it.
///
/// # Errors
///
/// Refuses a frame that is broken or over a limit. A length over the limit is refused before any of
/// the body is read.
pub fn read_message(input: &mut impl BufRead) -> Result<Option<Vec<u8>>, FrameError> {
    let Some(length) = read_header(input)? else {
        return Ok(None);
    };
    // The body grows as it arrives, so memory is taken for what was sent and not for what the
    // header says.
    let mut body = Vec::new();
    Read::take(&mut *input, length as u64)
        .read_to_end(&mut body)
        .map_err(|_| FrameError::Unreadable)?;
    if body.len() < length {
        return Err(FrameError::EndedInside);
    }
    Ok(Some(body))
}

/// Reads a header and the empty line after it, and gives the length of the body.
fn read_header(input: &mut impl BufRead) -> Result<Option<usize>, FrameError> {
    let mut length = Err(FrameError::NoLength);
    let mut line = Vec::new();
    let mut is_first = true;
    loop {
        line.clear();
        let read = Read::take(&mut *input, MAX_HEADER_LINE as u64)
            .read_until(b'\n', &mut line)
            .map_err(|_| FrameError::Unreadable)?;
        if read == 0 && is_first {
            return Ok(None);
        }
        is_first = false;
        let Some(content) = line.strip_suffix(b"\n") else {
            return Err(if read == MAX_HEADER_LINE {
                FrameError::LongHeaderLine
            } else {
                FrameError::EndedInside
            });
        };
        let content = content.strip_suffix(b"\r").unwrap_or(content);
        if content.is_empty() {
            return length.map(Some);
        }
        let mut parts = content.splitn(2, |&byte| byte == b':');
        let (Some(name), Some(value)) = (parts.next(), parts.next()) else {
            return Err(FrameError::NoColon);
        };
        if name.trim_ascii().eq_ignore_ascii_case(b"content-length") {
            length = parse_length(value.trim_ascii());
        }
    }
}

/// The length that the value of a `Content-Length` line gives.
fn parse_length(value: &[u8]) -> Result<usize, FrameError> {
    if value.is_empty() || !value.iter().all(u8::is_ascii_digit) {
        return Err(FrameError::NoLength);
    }
    // There are only digits, so what does not parse is too large for the type.
    str::from_utf8(value)
        .ok()
        .and_then(|digits| digits.parse().ok())
        .filter(|&length| length <= MAX_BODY)
        .ok_or(FrameError::LongBody)
}

/// Writes one message whole, and flushes it.
///
/// # Errors
///
/// Passes on a failure of `output`. Part of the message may have been written by then.
pub fn write_message(output: &mut impl Write, body: &[u8]) -> io::Result<()> {
    write!(output, "Content-Length: {}\r\n\r\n", body.len())?;
    output.write_all(body)?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use std::io::{self, BufReader, Read};

    use super::{FrameError, MAX_BODY, MAX_HEADER_LINE, read_message, write_message};

    /// The bodies of the messages in `input`, and how reading them ended.
    fn read_all(mut input: impl io::BufRead) -> (Vec<String>, Result<(), FrameError>) {
        let mut bodies = Vec::new();
        loop {
            match read_message(&mut input) {
                Ok(Some(body)) => bodies.push(String::from_utf8(body).unwrap()),
                Ok(None) => return (bodies, Ok(())),
                Err(error) => return (bodies, Err(error)),
            }
        }
    }

    fn refusal(input: &[u8]) -> FrameError {
        let (bodies, end) = read_all(input);
        assert!(bodies.is_empty(), "{bodies:?}");
        end.unwrap_err()
    }

    /// Gives one byte for each read, and can fail at the end.
    struct Trickle<'a> {
        bytes: &'a [u8],
        fails: bool,
    }

    impl Read for Trickle<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            match self.bytes.split_first() {
                Some((&first, rest)) => {
                    buffer[0] = first;
                    self.bytes = rest;
                    Ok(1)
                }
                None if self.fails => Err(io::Error::other("gone")),
                None => Ok(0),
            }
        }
    }

    const TWO_MESSAGES: &[u8] = b"Content-Length: 2\r\n\r\n{}Content-Length: 4\r\n\
        Content-Type: application/vscode-jsonrpc; charset=utf-8\r\n\r\nnull";

    #[test]
    fn messages_are_read_one_after_another() {
        let two = vec!["{}".to_owned(), "null".to_owned()];
        assert_eq!(read_all(TWO_MESSAGES), (two.clone(), Ok(())));
        let slow = Trickle {
            bytes: TWO_MESSAGES,
            fails: false,
        };
        assert_eq!(read_all(BufReader::new(slow)), (two, Ok(())));
        assert_eq!(read_all(&b""[..]), (vec![], Ok(())));
    }

    #[test]
    fn nothing_is_read_past_the_body() {
        let mut input = &b"Content-Length: 2\r\n\r\n{}rest"[..];
        assert_eq!(read_message(&mut input), Ok(Some(b"{}".to_vec())));
        assert_eq!(input, b"rest");
    }

    #[test]
    fn a_cut_anywhere_but_between_two_messages_is_an_error() {
        let first = TWO_MESSAGES.iter().position(|&byte| byte == b'}').unwrap() + 1;
        for end in 0..=TWO_MESSAGES.len() {
            let is_between = [0, first, TWO_MESSAGES.len()].contains(&end);
            let expected = if is_between {
                Ok(())
            } else {
                Err(FrameError::EndedInside)
            };
            assert_eq!(read_all(&TWO_MESSAGES[..end]).1, expected, "cut at {end}");
        }
    }

    #[test]
    fn a_name_is_read_in_any_case_and_a_line_may_end_with_a_line_feed_alone() {
        for header in [
            "content-LENGTH:2\n\n",
            "Content-Length:\t2 \r\n\n",
            "X: a: b\nContent-Length: 0002\n\r\n",
            ": é\r\nContent-Length: 2\r\n\r\n",
        ] {
            let input = format!("{header}{{}}");
            assert_eq!(
                read_all(input.as_bytes()),
                (vec!["{}".to_owned()], Ok(())),
                "{header:?}"
            );
        }
        // Bytes that are not UTF-8 are no trouble in a line that is not used.
        let input = b"X: \xFF\r\nContent-Length: 2\r\n\r\n{}";
        assert_eq!(read_all(&input[..]), (vec!["{}".to_owned()], Ok(())));
    }

    #[test]
    fn the_last_length_wins() {
        for first in ["9", "x", "99999999999999999999999999"] {
            let input = format!("Content-Length: {first}\r\nContent-Length: 2\r\n\r\n{{}}");
            assert_eq!(read_all(input.as_bytes()), (vec!["{}".to_owned()], Ok(())));
        }
        let input = b"Content-Length: 2\r\nContent-Length: x\r\n\r\n{}";
        assert_eq!(refusal(input), FrameError::NoLength);
    }

    #[test]
    fn a_header_with_no_usable_length_is_refused() {
        for header in [
            "\r\n",
            "Content-Type: x\r\n\r\n",
            "Content-Length:\r\n\r\n",
            "Content-Length: two\r\n\r\n",
            "Content-Length: +2\r\n\r\n",
            "Content-Length: -2\r\n\r\n",
            "Content-Length: 2 2\r\n\r\n",
        ] {
            assert_eq!(refusal(header.as_bytes()), FrameError::NoLength, "{header}");
        }
    }

    #[test]
    fn a_line_with_no_colon_is_refused() {
        assert_eq!(refusal(b"nonsense\r\n\r\n"), FrameError::NoColon);
        // The carriage return alone ends no line.
        assert_eq!(refusal(b"\rContent-Length\n"), FrameError::NoColon);
    }

    #[test]
    fn a_header_line_has_a_limit() {
        let line = |len: usize| {
            let mut input = b"X:".to_vec();
            input.resize(len - 2, b'a');
            input.extend_from_slice(b"\r\nContent-Length: 2\r\n\r\n{}");
            input
        };
        let longest = line(MAX_HEADER_LINE);
        assert_eq!(read_all(&longest[..]), (vec!["{}".to_owned()], Ok(())));
        let too_long = line(MAX_HEADER_LINE + 1);
        assert_eq!(refusal(&too_long), FrameError::LongHeaderLine);
        // It is refused with no more read than the limit, so a line that never ends is no trouble.
        let endless = io::repeat(b'a');
        let mut endless = BufReader::new(endless);
        assert_eq!(read_message(&mut endless), Err(FrameError::LongHeaderLine));
    }

    #[test]
    fn a_body_over_the_limit_is_refused_before_it_is_read() {
        for length in [
            (MAX_BODY + 1).to_string(),
            "99999999999999999999999999".to_owned(),
        ] {
            let input = format!("Content-Length: {length}\r\n\r\n");
            assert_eq!(refusal(input.as_bytes()), FrameError::LongBody);
        }
        let mut input = format!("Content-Length: {MAX_BODY}\r\n\r\n").into_bytes();
        let header = input.len();
        input.resize(header + MAX_BODY, b' ');
        let body = read_message(&mut &input[..]).unwrap().unwrap();
        assert_eq!(body.len(), MAX_BODY);
    }

    #[test]
    fn a_read_that_fails_is_an_error() {
        for bytes in [&b""[..], b"Content-", b"Content-Length: 9\r\n\r\n{"] {
            let input = Trickle { bytes, fails: true };
            assert_eq!(
                read_all(BufReader::new(input)).1,
                Err(FrameError::Unreadable)
            );
        }
    }

    #[test]
    fn a_message_is_written_with_its_length_in_bytes() {
        let mut output = Vec::new();
        write_message(&mut output, "\"é\"".as_bytes()).unwrap();
        assert_eq!(output, "Content-Length: 4\r\n\r\n\"é\"".as_bytes());
    }

    #[test]
    fn a_write_that_fails_is_passed_on() {
        let mut full = [0; 10];
        assert!(write_message(&mut full.as_mut_slice(), b"{}").is_err());
    }
}
