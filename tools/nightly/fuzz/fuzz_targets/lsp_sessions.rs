//! Fuzzes whole sessions of the language server. No run of messages may make it panic or hang, and
//! for every run:
//!
//! - what it writes is JSON in frames;
//! - each answer is for a request that was sent, and no request is answered twice;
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

/// The messages that a byte picks from. `ID` stands for an id that no other request has.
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

/// What the messages of a session must bring about.
struct Session {
    stream: Vec<u8>,
    /// How many requests there are. Their ids are the numbers below it.
    requests: usize,
    stopped: Stopped,
}

/// The session that the bytes of an input pick.
fn session(picks: &[u8]) -> Option<Session> {
    let mut stream = Vec::new();
    let mut requests = 0;
    let (mut is_open, mut is_shut_down, mut has_ended) = (false, false, false);
    for &pick in picks {
        let message = MESSAGES.get(usize::from(pick) % MESSAGES.len())?;
        write_message(
            &mut stream,
            message.replace("ID", &requests.to_string()).as_bytes(),
        )
        .ok()?;
        if message.contains("ID") {
            requests += 1;
        }
        if !has_ended && message.contains("ID") {
            is_shut_down |= is_open && message.contains("shutdown");
            is_open |= message.contains("initialize");
        }
        has_ended |= message.contains("exit");
    }
    Some(Session {
        stream,
        requests,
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
    let mut answered = vec![false; session.requests];
    for message in &messages {
        let id = message.get("id").and_then(Value::as_u64);
        let answer = id
            .and_then(|id| usize::try_from(id).ok())
            .and_then(|id| answered.get_mut(id));
        assert!(answer.is_some(), "an answer is for a request that was sent");
        if let Some(answer) = answer {
            assert!(!*answer, "a request is answered once");
            *answer = true;
        }
    }
});
