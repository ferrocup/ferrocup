//! Whole sessions, run through the server's one entry point in the test's own process: what an
//! editor sends, what the server must send back, and how it stops.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "a helper of these tests stops at the first thing that is wrong"
)]

#[expect(dead_code, reason = "no test here changes a document in a random way")]
#[path = "../../src/editor_model.rs"]
mod editor_model;
mod formatting;
mod log;
mod problems;
mod project;

use std::fmt::Write as _;
use std::io::{self, Cursor, Read};

use expect_test::{Expect, expect};
use ferrocup_diagnostics::{Diagnostic, Subject};
use ferrocup_lsp::{Stopped, read_message, serve, write_message};
use serde_json::Value;

const INITIALIZE: &str = r#"{"id":1,"method":"initialize","params":{"capabilities":{}}}"#;
const SHUTDOWN: &str = r#"{"id":2,"method":"shutdown"}"#;
const OPEN: &str = r#"{"method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///A.java","languageId":"java","version":1,"text":"a😀\nb"}}}"#;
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
    let log = |_: Subject<'_>, diagnostic: Diagnostic| {
        writeln!(said, "!! {}", diagnostic.message()).unwrap();
    };
    let stopped = serve(stream, &mut output, log, || None);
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

/// A change of `file:///A.java` to `version`, made of `changes`.
fn change(version: &str, changes: &str) -> String {
    format!(
        r#"{{"method":"textDocument/didChange","params":{{"textDocument":{{"uri":"file:///A.java","version":{version}}},"contentChanges":{changes}}}}}"#
    )
}

/// What the server sends once it was initialized, in a session that opens a document, sends
/// `bodies` and ends.
fn check_open(bodies: &[&str], expected: &Expect) {
    let bodies = [&[INITIALIZE, OPEN], bodies, &[EXIT]].concat();
    let story = run(Cursor::new(frames(&bodies)));
    let (_, story) = story.split_once('\n').unwrap();
    expected.assert_eq(story);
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
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"documentFormattingProvider":true,"documentRangeFormattingProvider":true,"experimental":{"protocolVersion":1},"positionEncoding":"utf-16","textDocumentSync":{"change":2,"openClose":true}},"serverInfo":{"name":"ferrocup","version":"…"}}}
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
        let log = |_: Subject<'_>, diagnostic| panic!("{diagnostic:?}");
        serve(Cursor::new(frames(bodies)), io::sink(), log, || None)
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
    let stopped = serve(Cursor::new(stream), io::sink(), |_, _| {}, || None);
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
    let log = |_: Subject<'_>, diagnostic: Diagnostic| said.push(diagnostic.message().to_owned());
    let stopped = serve(stream, Closed, log, || None);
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
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"documentFormattingProvider":true,"documentRangeFormattingProvider":true,"experimental":{"protocolVersion":1},"positionEncoding":"utf-16","textDocumentSync":{"change":2,"openClose":true}},"serverInfo":{"name":"ferrocup","version":"…"}}}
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
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"documentFormattingProvider":true,"documentRangeFormattingProvider":true,"experimental":{"protocolVersion":1},"positionEncoding":"utf-16","textDocumentSync":{"change":2,"openClose":true}},"serverInfo":{"name":"ferrocup","version":"…"}}}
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
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"documentFormattingProvider":true,"documentRangeFormattingProvider":true,"experimental":{"protocolVersion":1},"positionEncoding":"utf-16","textDocumentSync":{"change":2,"openClose":true}},"serverInfo":{"name":"ferrocup","version":"…"}}}
            <- {"id":2,"jsonrpc":"2.0","result":null}
            <- {"error":{"code":-32600,"message":"the server is shutting down"},"id":3,"jsonrpc":"2.0"}
            <- {"error":{"code":-32600,"message":"the server is shutting down"},"id":4,"jsonrpc":"2.0"}
            <- {"error":{"code":-32600,"message":"the server is shutting down"},"id":5,"jsonrpc":"2.0"}
            AfterShutdown
        "#]],
    );
}

#[test]
fn changes_that_fit_are_made_without_a_word() {
    let insert =
        r#"{"range":{"start":{"line":0,"character":3},"end":{"line":0,"character":3}},"text":"é"}"#;
    // With the first change made, column 4 is no longer inside a character.
    let after =
        r#"{"range":{"start":{"line":0,"character":4},"end":{"line":1,"character":1}},"text":""}"#;
    check_open(
        &[
            &change("2", &format!("[{insert},{after}]")),
            &change("7", "[]"),
            r#"{"method":"textDocument/didClose","params":{"textDocument":{"uri":"file:///A.java"}}}"#,
            r#"{"method":"textDocument/didClose","params":{"textDocument":{"uri":"file:///B.java"}}}"#,
        ],
        &expect![[r"
            WithoutShutdown
        "]],
    );
}

#[test]
fn a_document_is_let_go_with_one_notice_and_can_be_opened_again() {
    let inside = r#"[{"range":{"start":{"line":0,"character":2},"end":{"line":0,"character":2}},"text":"x"}]"#;
    check_open(
        &[
            &change("2", inside),
            &change("3", r#"[{"text":""}]"#),
            &change("\"odd\"", "[]"),
            OPEN,
            &change("2", r#"[{"text":"whole"}]"#),
            &change("2", r#"[{"text":""}]"#),
        ],
        &expect![[r#"
            <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"the text of `file:///A.java` is no longer known: the range of a change starts or ends inside a character","type":2}}
            <- {"jsonrpc":"2.0","method":"window/showMessage","params":{"message":"Ferrocup can no longer follow the changes to `file:///A.java`. Close it and open it again.","type":2}}
            <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"the text of `file:///A.java` is no longer known: a change has version 2, after version 2","type":2}}
            <- {"jsonrpc":"2.0","method":"window/showMessage","params":{"message":"Ferrocup can no longer follow the changes to `file:///A.java`. Close it and open it again.","type":2}}
            WithoutShutdown
        "#]],
    );
}

#[test]
fn a_document_is_let_go_when_a_message_about_it_cannot_be_read() {
    for unreadable in [
        change("null", "[]"),
        change("2", "null"),
        change("2", r#"[{"text":"a"},{"range":null,"text":"b"}]"#),
    ] {
        let story = run(Cursor::new(frames(&[INITIALIZE, OPEN, &unreadable, EXIT])));
        assert!(story.contains("in a message about it, `"), "{story}");
        assert_eq!(story.matches("window/showMessage").count(), 1, "{story}");
    }
    let open = OPEN.replace("\"text\"", "\"txet\"");
    check_open(
        &[&open, &change("2", "[]")],
        &expect![[r#"
            <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"the text of `file:///A.java` is no longer known: in a message about it, `textDocument.text` is missing or cannot be read","type":2}}
            <- {"jsonrpc":"2.0","method":"window/showMessage","params":{"message":"Ferrocup can no longer follow the changes to `file:///A.java`. Close it and open it again.","type":2}}
            WithoutShutdown
        "#]],
    );
}

#[test]
fn a_change_of_a_document_that_is_not_open_lets_it_go() {
    check(
        &[
            OPEN,
            INITIALIZE,
            &change("2", "[]"),
            &change("3", "[]"),
            EXIT,
        ],
        &expect![[r#"
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"documentFormattingProvider":true,"documentRangeFormattingProvider":true,"experimental":{"protocolVersion":1},"positionEncoding":"utf-16","textDocumentSync":{"change":2,"openClose":true}},"serverInfo":{"name":"ferrocup","version":"…"}}}
            <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"the text of `file:///A.java` is no longer known: it was changed and was not open","type":2}}
            <- {"jsonrpc":"2.0","method":"window/showMessage","params":{"message":"Ferrocup can no longer follow the changes to `file:///A.java`. Close it and open it again.","type":2}}
            WithoutShutdown
        "#]],
    );
}

#[test]
fn every_document_is_let_go_with_one_notice_when_nothing_says_which_changed() {
    let second = OPEN.replace("A.java", "B.java");
    check_open(
        &[&second, "not JSON", "not JSON", &change("2", "[]")],
        &expect![[r#"
            <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"the text of every open document is no longer known: a message from the editor could not be read","type":2}}
            <- {"jsonrpc":"2.0","method":"window/showMessage","params":{"message":"Ferrocup can no longer follow the changes to any open document. Close every open document and open it again.","type":2}}
            <- {"error":{"code":-32700,"message":"the message is not JSON"},"id":null,"jsonrpc":"2.0"}
            <- {"error":{"code":-32700,"message":"the message is not JSON"},"id":null,"jsonrpc":"2.0"}
            WithoutShutdown
        "#]],
    );
    for lost in [
        "[]",
        r#"{"method":"textDocument/didChange"}"#,
        r#"{"method":"textDocument/didOpen","params":{"textDocument":{"uri":1}}}"#,
        // Each of the three as a request is refused, so what it told of is lost.
        r#"{"id":3,"method":"textDocument/didOpen","params":{}}"#,
        r#"{"id":3,"method":"textDocument/didChange","params":{}}"#,
        r#"{"id":3,"method":"textDocument/didClose","params":{}}"#,
    ] {
        let story = run(Cursor::new(frames(&[
            INITIALIZE, OPEN, &second, lost, EXIT,
        ])));
        assert_eq!(story.matches("window/showMessage").count(), 1, "{story}");
        assert_eq!(
            story.matches("every open document is no").count(),
            1,
            "{story}"
        );
        let is_refused = story.contains(r#"<- {"error":{"code":-32601,"#);
        assert_eq!(is_refused, lost.contains(r#""id":3"#), "{story}");
    }
}

#[test]
fn after_shutdown_nothing_is_said_about_a_document() {
    check_open(
        &[SHUTDOWN, "not JSON", &change("0", "[]")],
        &expect![[r#"
            <- {"id":2,"jsonrpc":"2.0","result":null}
            <- {"error":{"code":-32700,"message":"the message is not JSON"},"id":null,"jsonrpc":"2.0"}
            AfterShutdown
        "#]],
    );
}

#[test]
fn a_column_counts_in_the_unit_that_the_server_announced() {
    let in_bytes = r#"{"id":1,"method":"initialize","params":{"capabilities":{"general":{"positionEncodings":["utf-8"]}}}}"#;
    // In `a😀`, column 3 is the end of the line in code units, and inside the last character in
    // bytes. Column 2 is inside it in both.
    let insert = |column: u32| {
        let at = format!(r#"{{"line":0,"character":{column}}}"#);
        let change_at = format!(r#"[{{"range":{{"start":{at},"end":{at}}},"text":""}}]"#);
        change("2", &change_at)
    };
    let is_let_go = |initialize: &str, column| {
        let story = run(Cursor::new(frames(&[
            initialize,
            OPEN,
            &insert(column),
            EXIT,
        ])));
        story.contains("inside a character")
    };
    assert_eq!(
        [1, 2, 3, 4, 5].map(|at| is_let_go(in_bytes, at)),
        [false, true, true, true, false]
    );
    assert_eq!(
        [1, 2, 3, 4, 5].map(|at| is_let_go(INITIALIZE, at)),
        [false, true, false, false, false]
    );
}

#[test]
fn a_closed_document_is_no_longer_open() {
    let close =
        r#"{"method":"textDocument/didClose","params":{"textDocument":{"uri":"file:///A.java"}}}"#;
    // Opened again after it was closed, it gets no line in the log.
    check_open(
        &[
            close,
            OPEN,
            close,
            &change("2", "[]"),
            close,
            &change("2", "[]"),
        ],
        &expect![[r#"
            <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"the text of `file:///A.java` is no longer known: it was changed and was not open","type":2}}
            <- {"jsonrpc":"2.0","method":"window/showMessage","params":{"message":"Ferrocup can no longer follow the changes to `file:///A.java`. Close it and open it again.","type":2}}
            <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"the text of `file:///A.java` is no longer known: it was changed and was not open","type":2}}
            <- {"jsonrpc":"2.0","method":"window/showMessage","params":{"message":"Ferrocup can no longer follow the changes to `file:///A.java`. Close it and open it again.","type":2}}
            WithoutShutdown
        "#]],
    );
}

#[test]
fn a_document_opened_twice_is_in_the_log_and_its_new_text_is_used() {
    let longer = OPEN.replace("a😀", "0123456789");
    // Inside a character of the first text.
    let at = r#"{"line":0,"character":2}"#;
    let end = format!(r#"[{{"range":{{"start":{at},"end":{at}}},"text":""}}]"#);
    check_open(
        &[&longer, &change("2", &end)],
        &expect![[r#"
        <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"`file:///A.java` was opened again without being closed; its new text is used","type":2}}
        WithoutShutdown
    "#]],
    );
}

#[test]
fn a_message_that_names_no_document_is_in_the_log_when_none_is_open() {
    let lost = r#"{"method":"textDocument/didOpen","params":{"textDocument":{"uri":1}}}"#;
    let story = run(Cursor::new(frames(&[INITIALIZE, lost, EXIT])));
    assert!(story.contains("does not say which one"), "{story}");
    assert!(!story.contains("window/showMessage"), "{story}");
}

#[test]
fn a_number_of_workers_that_is_none_is_refused_and_the_editor_may_try_again() {
    let initialize = |id: u32, workers: &str| {
        format!(
            r#"{{"id":{id},"method":"initialize","params":{{"initializationOptions":{{"workers":{workers}}}}}}}"#
        )
    };
    check(
        &[&initialize(1, "\"4\""), &initialize(2, "4"), EXIT],
        &expect![[r#"
            <- {"error":{"code":-32602,"message":"the initialization option `workers` must be a whole number, or `0` for as many as the system can run at once"},"id":1,"jsonrpc":"2.0"}
            <- {"id":2,"jsonrpc":"2.0","result":{"capabilities":{"documentFormattingProvider":true,"documentRangeFormattingProvider":true,"experimental":{"protocolVersion":1},"positionEncoding":"utf-16","textDocumentSync":{"change":2,"openClose":true}},"serverInfo":{"name":"ferrocup","version":"…"}}}
            WithoutShutdown
        "#]],
    );
}
