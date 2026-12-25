//! Fuzzes whole sessions of the language server. No run of messages may make it panic or hang, and
//! for every run:
//!
//! - what it writes is JSON in frames;
//! - each request is answered once, unless the server stopped first, and nothing else is answered
//!   but a message that is not understood;
//! - it stops as the messages say it must.
//!
//! The first byte of an input says how the rest is read. An odd one makes it the stream itself. An
//! even one makes each byte of the rest pick a message, and gives each request an id of its own.
#![no_main]
#![expect(
    clippy::disallowed_types,
    reason = "`fuzz_target!` expands to code that opens a file"
)]

use std::io::Cursor;

use ferrocup_lsp::{Stopped, read_message, serve, write_message};
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

/// The messages that a byte picks from. `ID` stands for an id that no other message has. The last
/// ones cannot be understood.
const MESSAGES: &[&str] = &[
    r#"{"id":ID,"method":"initialize"}"#,
    r#"{"id":ID,"method":"initialize","params":{"capabilities":{"general":{"positionEncodings":["utf-8"]}}}}"#,
    r#"{"method":"initialized","params":{}}"#,
    r#"{"id":ID,"method":"shutdown"}"#,
    r#"{"method":"exit"}"#,
    r#"{"id":ID,"method":"unknown"}"#,
    r#"{"method":"unknown"}"#,
    r#"{"id":ID,"result":null}"#,
    r#"{"id":null,"method":"shutdown"}"#,
    "[]",
    "not JSON",
];

/// How many of the messages, at the end of the list, cannot be understood.
const NOT_UNDERSTOOD: usize = 3;

/// What the messages of a session must bring about.
struct Session {
    stream: Vec<u8>,
    /// The ids of the answers, in order. An answer to what is not understood has none.
    answers: Vec<Option<u64>>,
    stopped: Stopped,
}

/// The session that the bytes of an input pick.
fn session(picks: &[u8]) -> Option<Session> {
    let mut stream = Vec::new();
    let mut answers = Vec::new();
    let (mut is_open, mut is_shut_down, mut has_ended) = (false, false, false);
    for (id, &pick) in (0_u64..).zip(picks) {
        let pick = usize::from(pick) % MESSAGES.len();
        let message = MESSAGES.get(pick)?.replace("ID", &id.to_string());
        write_message(&mut stream, message.as_bytes()).ok()?;
        has_ended |= message.contains("exit");
        if has_ended {
            continue;
        }
        if pick >= MESSAGES.len() - NOT_UNDERSTOOD {
            answers.push(None);
        } else if message.contains("id") && message.contains("method") {
            answers.push(Some(id));
            is_shut_down |= is_open && message.contains("shutdown");
            is_open |= message.contains("initialize");
        }
    }
    Some(Session {
        stream,
        answers,
        stopped: if is_shut_down {
            Stopped::AfterShutdown
        } else {
            Stopped::WithoutShutdown
        },
    })
}

/// Runs the server, and gives the messages it wrote and how it stopped.
fn run(stream: Vec<u8>) -> (Vec<Value>, Stopped) {
    let mut output = Vec::new();
    let stopped = serve(Cursor::new(stream), &mut output, drop);
    let mut messages = Vec::new();
    let mut output = &output[..];
    loop {
        match read_message(&mut output) {
            Ok(Some(body)) => {
                let message = serde_json::from_slice(&body);
                assert!(message.is_ok(), "what is written is JSON");
                messages.extend(message);
            }
            end => {
                assert_eq!(end, Ok(None), "what is written is in frames");
                return (messages, stopped);
            }
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((mode, rest)) = data.split_first() else {
        return;
    };
    if mode & 1 != 0 {
        run(rest.to_vec());
        return;
    }
    let Some(session) = session(rest) else {
        return;
    };
    let (messages, stopped) = run(session.stream);
    assert_eq!(stopped, session.stopped);
    let answers: Vec<Option<u64>> = messages
        .iter()
        .map(|message| message.get("id").and_then(Value::as_u64))
        .collect();
    assert_eq!(answers, session.answers);
});
