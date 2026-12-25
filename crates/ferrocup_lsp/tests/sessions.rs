//! Whole sessions, run through the server's one entry point in the test's own process: what an
//! editor sends, what the server must send back, and how it stops.

#![expect(
    clippy::unwrap_used,
    reason = "a helper of these tests stops at the first thing that is wrong"
)]

use std::fmt::Write as _;
use std::io::{self, Cursor, Read};

use expect_test::{Expect, expect};
use ferrocup_lsp::{Stopped, read_message, serve, write_message};
use serde_json::Value;

const INITIALIZE: &str = r#"{"id":1,"method":"initialize","params":{"capabilities":{}}}"#;
const SHUTDOWN: &str = r#"{"id":2,"method":"shutdown"}"#;
const EXIT: &str = r#"{"method":"exit"}"#;

/// The bytes of `bodies`, each in a frame of its own.
fn frames(bodies: &[&str]) -> Vec<u8> {
    let mut stream = Vec::new();
    for body in bodies {
        write_message(&mut stream, body.as_bytes()).unwrap();
    }
    stream
}

/// Runs a session on `stream` and tells what came of it: a line with `<-` for each message that the
/// server sent, one with `!!` for each thing it said outside the protocol, and how it stopped.
fn run(stream: impl Read + Send + 'static) -> String {
    let mut output = Vec::new();
    let mut said = String::new();
    let stopped = serve(stream, &mut output, |diagnostic| {
        writeln!(said, "!! {}", diagnostic.message()).unwrap();
    });
    let mut story = String::new();
    let mut output = &output[..];
    while let Some(body) = read_message(&mut output).unwrap() {
        let message: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(message.get("jsonrpc"), Some(&Value::from("2.0")));
        let version = format!("\"version\":\"{}\"", env!("CARGO_PKG_VERSION"));
        let message = message.to_string().replace(&version, "\"version\":\"…\"");
        writeln!(story, "<- {message}").unwrap();
    }
    writeln!(story, "{said}{stopped:?}").unwrap();
    story
}

fn check(bodies: &[&str], expected: &Expect) {
    expected.assert_eq(&run(Cursor::new(frames(bodies))));
}

#[test]
fn a_session_opens_and_ends() {
    check(
        &[
            INITIALIZE,
            r#"{"method":"initialized","params":{}}"#,
            SHUTDOWN,
            EXIT,
        ],
        &expect![[r#"
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"experimental":{"protocolVersion":1},"positionEncoding":"utf-16"},"serverInfo":{"name":"ferrocup","version":"…"}}}
            <- {"id":2,"jsonrpc":"2.0","result":null}
            AfterShutdown
        "#]],
    );
}

#[test]
fn bytes_are_the_unit_when_the_editor_offers_them() {
    let offer = |units: &str| {
        let initialize = format!(
            r#"{{"id":1,"method":"initialize","params":{{"capabilities":{{"general":{{"positionEncodings":{units}}}}}}}}}"#
        );
        let story = run(Cursor::new(frames(&[&initialize, EXIT])));
        let chosen = ["utf-8", "utf-16", "utf-32"]
            .map(|unit| story.contains(&format!("\"positionEncoding\":\"{unit}\"")));
        assert!(story.ends_with("WithoutShutdown\n"), "{story}");
        chosen
    };
    let (utf8, utf16) = ([true, false, false], [false, true, false]);
    assert_eq!(offer(r#"["utf-16","utf-8"]"#), utf8);
    assert_eq!(offer(r#"["utf-32",7,"utf-8"]"#), utf8);
    assert_eq!(offer(r#"["utf-16"]"#), utf16);
    assert_eq!(offer(r#"["utf-32"]"#), utf16);
    assert_eq!(offer("[]"), utf16);
    assert_eq!(offer("null"), utf16);
    assert_eq!(offer(r#""utf-8""#), utf16);
}

#[test]
fn a_value_that_is_not_used_may_be_anything() {
    let odd = r#"{"id":"a","method":"initialize","params":{"processId":"x","rootUri":[1],"capabilities":{"textDocument":7}}}"#;
    let story = run(Cursor::new(frames(&[odd, EXIT])));
    assert!(story.contains(r#""id":"a""#), "{story}");
    // Nor does the server need any parameters.
    let none = r#"{"id":1,"method":"initialize"}"#;
    assert!(run(Cursor::new(frames(&[none, EXIT]))).contains("utf-16"));
}

#[test]
fn how_the_server_stops_says_whether_a_shutdown_came() {
    let end = |bodies: &[&str]| {
        serve(Cursor::new(frames(bodies)), io::sink(), |diagnostic| {
            panic!("{diagnostic:?}")
        })
    };
    assert_eq!(end(&[]), Stopped::WithoutShutdown);
    assert_eq!(end(&[EXIT]), Stopped::WithoutShutdown);
    assert_eq!(end(&[INITIALIZE]), Stopped::WithoutShutdown);
    assert_eq!(end(&[INITIALIZE, EXIT]), Stopped::WithoutShutdown);
    // A shutdown before the opening exchange is no shutdown.
    assert_eq!(end(&[SHUTDOWN, EXIT]), Stopped::WithoutShutdown);
    assert_eq!(end(&[INITIALIZE, SHUTDOWN]), Stopped::AfterShutdown);
    assert_eq!(end(&[INITIALIZE, SHUTDOWN, EXIT]), Stopped::AfterShutdown);
}

#[test]
fn nothing_after_exit_is_read() {
    let mut stream = frames(&[INITIALIZE, SHUTDOWN, EXIT]);
    stream.extend_from_slice(b"no frame at all\n");
    let stopped = serve(Cursor::new(stream), io::sink(), |_| {});
    assert_eq!(stopped, Stopped::AfterShutdown);
}

#[test]
fn a_frame_that_cannot_be_read_ends_the_server() {
    let mut stream = frames(&[INITIALIZE, SHUTDOWN]);
    stream.extend_from_slice(b"Content-Type: x\r\n\r\n{}");
    let story = run(Cursor::new(stream));
    let end = story.lines().skip(2).collect::<Vec<_>>().join("\n");
    expect![[r"
        !! the editor's messages can no longer be read: a message's header has no usable `Content-Length`
        StreamBroken"]].assert_eq(&end);
}

/// Refuses everything that is written to it.
struct Closed;

impl io::Write for Closed {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_message_that_cannot_be_written_ends_the_server() {
    let mut said = Vec::new();
    let stream = Cursor::new(frames(&[INITIALIZE, SHUTDOWN, EXIT]));
    let stopped = serve(stream, Closed, |diagnostic| {
        said.push(diagnostic.message().to_owned());
    });
    assert_eq!(stopped, Stopped::StreamBroken);
    assert_eq!(said, ["a message to the editor could not be written"]);
}

#[test]
fn a_message_that_cannot_be_understood_is_answered_with_a_null_id() {
    check(
        &[
            "not JSON",
            "[]",
            r#"[{"id":1,"method":"initialize"}]"#,
            r#"{"id":null,"method":"initialize"}"#,
            r#"{"id":1}"#,
            INITIALIZE,
            "",
            SHUTDOWN,
            "{",
            EXIT,
        ],
        &expect![[r#"
            <- {"error":{"code":-32700,"message":"the message is not JSON"},"id":null,"jsonrpc":"2.0"}
            <- {"error":{"code":-32600,"message":"the message is not a request, a notification or a response"},"id":null,"jsonrpc":"2.0"}
            <- {"error":{"code":-32600,"message":"the message is not a request, a notification or a response"},"id":null,"jsonrpc":"2.0"}
            <- {"error":{"code":-32600,"message":"the message is not a request, a notification or a response"},"id":null,"jsonrpc":"2.0"}
            <- {"error":{"code":-32600,"message":"the message is not a request, a notification or a response"},"id":null,"jsonrpc":"2.0"}
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"experimental":{"protocolVersion":1},"positionEncoding":"utf-16"},"serverInfo":{"name":"ferrocup","version":"…"}}}
            <- {"error":{"code":-32700,"message":"the message is not JSON"},"id":null,"jsonrpc":"2.0"}
            <- {"id":2,"jsonrpc":"2.0","result":null}
            <- {"error":{"code":-32700,"message":"the message is not JSON"},"id":null,"jsonrpc":"2.0"}
            AfterShutdown
        "#]],
    );
}

#[test]
fn before_initialize_a_request_is_refused_and_a_notice_is_dropped() {
    check(
        &[
            SHUTDOWN,
            r#"{"id":"x","method":"textDocument/formatting","params":{}}"#,
            r#"{"method":"textDocument/didOpen","params":{}}"#,
            r#"{"method":"unknown"}"#,
            r#"{"id":1,"result":null}"#,
            EXIT,
        ],
        &expect![[r#"
            <- {"error":{"code":-32002,"message":"the server has not been initialized"},"id":2,"jsonrpc":"2.0"}
            <- {"error":{"code":-32002,"message":"the server has not been initialized"},"id":"x","jsonrpc":"2.0"}
            WithoutShutdown
        "#]],
    );
}

#[test]
fn a_second_initialize_and_an_unknown_request_are_refused() {
    check(
        &[
            INITIALIZE,
            INITIALIZE,
            r#"{"id":3,"method":"textDocument/hover","params":{}}"#,
            r#"{"id":4,"method":"$/unknown"}"#,
            r#"{"method":"$/setTrace","params":{"value":"off"}}"#,
            r#"{"method":"unknown"}"#,
            r#"{"id":5,"error":{"code":1,"message":"no"}}"#,
            EXIT,
        ],
        &expect![[r#"
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"experimental":{"protocolVersion":1},"positionEncoding":"utf-16"},"serverInfo":{"name":"ferrocup","version":"…"}}}
            <- {"error":{"code":-32600,"message":"the server is initialized already"},"id":1,"jsonrpc":"2.0"}
            <- {"error":{"code":-32601,"message":"the server does not answer `textDocument/hover`"},"id":3,"jsonrpc":"2.0"}
            <- {"error":{"code":-32601,"message":"the server does not answer `$/unknown`"},"id":4,"jsonrpc":"2.0"}
            WithoutShutdown
        "#]],
    );
}

#[test]
fn after_shutdown_only_exit_is_acted_on() {
    check(
        &[
            INITIALIZE,
            SHUTDOWN,
            r#"{"id":3,"method":"shutdown"}"#,
            r#"{"id":4,"method":"initialize"}"#,
            r#"{"id":5,"method":"unknown"}"#,
            r#"{"method":"unknown"}"#,
            EXIT,
        ],
        &expect![[r#"
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"experimental":{"protocolVersion":1},"positionEncoding":"utf-16"},"serverInfo":{"name":"ferrocup","version":"…"}}}
            <- {"id":2,"jsonrpc":"2.0","result":null}
            <- {"error":{"code":-32600,"message":"the server is shutting down"},"id":3,"jsonrpc":"2.0"}
            <- {"error":{"code":-32600,"message":"the server is shutting down"},"id":4,"jsonrpc":"2.0"}
            <- {"error":{"code":-32600,"message":"the server is shutting down"},"id":5,"jsonrpc":"2.0"}
            AfterShutdown
        "#]],
    );
}
