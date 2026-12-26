//! Requests to format a document.

use std::io::Cursor;

use expect_test::expect;
use ferrocup_diagnostics::Subject;
use ferrocup_lsp::{read_message, serve};
use serde_json::{Value, json};

use crate::editor_model::{EditorModel, Position, Unit};
use crate::project::{Project, toml};
use crate::{EXIT, INITIALIZE, SHUTDOWN, check, frames, run};

pub(crate) const IN_BYTES: &str = r#"{"id":1,"method":"initialize","params":{"capabilities":{"general":{"positionEncodings":["utf-8"]}}}}"#;

pub(crate) fn open(uri: &str, text: &str) -> String {
    let document = json!({ "uri": uri, "languageId": "java", "version": 1, "text": text });
    json!({ "method": "textDocument/didOpen", "params": { "textDocument": document } }).to_string()
}

pub(crate) fn format(id: u32, uri: &str) -> String {
    // What an editor says of tabs is not read, so it may be anything.
    let params = json!({ "textDocument": { "uri": uri }, "options": "odd" });
    json!({ "id": id, "method": "textDocument/formatting", "params": params }).to_string()
}

/// What the server answers to the request with this id.
fn answer(bodies: &[&str], id: u32) -> Value {
    let mut answers = messages(bodies);
    answers.retain(|message| message["id"] == id);
    assert_eq!(answers.len(), 1);
    answers.remove(0)
}

/// The messages of the server. The input of the session ends after `bodies`, and the server then
/// finishes what it was asked for.
pub(crate) fn messages(bodies: &[&str]) -> Vec<Value> {
    let mut output = Vec::new();
    let log = |_: Subject<'_>, diagnostic| panic!("{diagnostic:?}");
    serve(Cursor::new(frames(bodies)), &mut output, log, || None);
    let mut output = &output[..];
    let mut messages = Vec::new();
    while let Some(body) = read_message(&mut output).unwrap() {
        messages.push(serde_json::from_slice(&body).unwrap());
    }
    messages
}

/// The text that an editor has once it asked for the format of `text` and made the edits.
fn formatted(uri: &str, text: &str, initialize: &str, unit: Unit) -> String {
    let answer = answer(&[initialize, &open(uri, text), &format(7, uri)], 7);
    let edits: Vec<(Position, Position, String)> = answer["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edit| {
            let at = |end: &str| {
                let number = |name: &str| {
                    let number = edit["range"][end][name].as_u64().unwrap();
                    u32::try_from(number).unwrap()
                };
                (number("line"), number("character"))
            };
            let text = edit["newText"].as_str().unwrap().to_owned();
            (at("start"), at("end"), text)
        })
        .collect();
    let mut model = EditorModel::new(text, unit);
    assert!(model.apply(&edits), "{edits:?}");
    model.text()
}

#[test]
fn the_edits_give_the_formatted_text_in_each_unit_and_with_each_line_ending() {
    let endings = [("lf", "\n"), ("crlf", "\r\n"), ("cr", "\r")];
    let text = |ending: &str| {
        // The layout of nothing here is in question: a comment stays as it is.
        ["/* é中😀 */", "// 😀", "class A {}", "// 😀 é", ""].join(ending)
    };
    for (name, configured) in endings {
        let project = Project::new(&format!("[formatter]\nline-ending = \"{name}\"\n"));
        let uri = project.uri("src/A.java");
        for (_, used) in endings {
            for (initialize, unit) in [(IN_BYTES, Unit::Bytes), (INITIALIZE, Unit::Utf16)] {
                assert_eq!(
                    formatted(&uri, &text(used), initialize, unit),
                    text(configured),
                    "{used:?} to {name}"
                );
            }
        }
    }
}

#[test]
fn the_text_is_the_editors_and_the_settings_are_those_on_the_disk() {
    let project = Project::new("");
    // Neither is what the server is asked about.
    project.file("A.java", "not Java");
    let (uri, settings) = (project.uri("A.java"), project.uri("ferrocup.toml"));
    let unsaved = open(&settings, &toml("[formatter]\nline-ending = \"crlf\"\n"));
    let answer = answer(
        &[
            INITIALIZE,
            &unsaved,
            &open(&uri, "\nclass A {}\n"),
            &format(7, &uri),
        ],
        7,
    );
    expect![[
        r#"{"id":7,"jsonrpc":"2.0","result":[{"newText":"","range":{"end":{"character":0,"line":1},"start":{"character":0,"line":0}}}]}"#
    ]]
    .assert_eq(&answer.to_string());
}

#[test]
fn a_document_that_stays_as_it_is_gets_no_edits() {
    let project = Project::new("exclude = [\"out\"]\n");
    project.file(".gitignore", "gen/\n");
    project.file("broken/ferrocup.toml", "java-version = \n");
    // A folder is there in the place of the file.
    project.file("unreadable/ferrocup.toml/x", "");
    let nowhere = Project::without_settings();
    let text = "\nclass A {}\r\n";
    for (uri, text) in [
        (project.uri("A.java"), "class A {}\n"),
        (project.uri("A.java"), "\nclass A {\n"),
        (project.uri("A.java"), "\u{FEFF}class A {}\r\n"),
        (project.uri("gen/A.java"), text),
        (project.uri("out/A.java"), text),
        (project.uri("notes.txt"), text),
        (project.uri("broken/A.java"), text),
        (project.uri("unreadable/A.java"), text),
        (project.uri("ferrocup.toml"), text),
        (nowhere.uri("A.java"), text),
    ] {
        let answer = answer(&[INITIALIZE, &open(&uri, text), &format(7, &uri)], 7);
        assert_eq!(answer["result"], json!([]), "{uri}: {answer}");
    }
}

#[test]
fn a_document_whose_text_or_path_is_not_known_gets_an_error() {
    let lost = r#"{"method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///B.java","version":2},"contentChanges":[]}}"#;
    check(
        &[
            &format(5, "file:///A.java"),
            INITIALIZE,
            &format(6, "file:///A.java"),
            lost,
            &format(7, "file:///B.java"),
            &open("untitled:Untitled-1", ""),
            &format(8, "untitled:Untitled-1"),
            r#"{"method":"textDocument/didClose","params":{"textDocument":{"uri":"untitled:Untitled-1"}}}"#,
            &format(11, "untitled:Untitled-1"),
            r#"{"id":9,"method":"textDocument/formatting","params":{}}"#,
            SHUTDOWN,
            &format(10, "untitled:Untitled-1"),
            EXIT,
        ],
        &expect![[r#"
            <- {"error":{"code":-32002,"message":"the server has not been initialized"},"id":5,"jsonrpc":"2.0"}
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"documentFormattingProvider":true,"experimental":{"protocolVersion":1},"positionEncoding":"utf-16","textDocumentSync":{"change":2,"openClose":true}},"serverInfo":{"name":"ferrocup","version":"…"}}}
            <- {"error":{"code":-32803,"message":"`file:///A.java` is not open"},"id":6,"jsonrpc":"2.0"}
            <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"the text of `file:///B.java` is no longer known: it was changed and was not open","type":2}}
            <- {"jsonrpc":"2.0","method":"window/showMessage","params":{"message":"Ferrocup can no longer follow the changes to `file:///B.java`. Close it and open it again.","type":2}}
            <- {"error":{"code":-32803,"message":"Ferrocup can no longer follow the changes to `file:///B.java`. Close it and open it again."},"id":7,"jsonrpc":"2.0"}
            <- {"error":{"code":-32803,"message":"`untitled:Untitled-1` is no file on this machine, so no settings apply to it"},"id":8,"jsonrpc":"2.0"}
            <- {"error":{"code":-32803,"message":"`untitled:Untitled-1` is not open"},"id":11,"jsonrpc":"2.0"}
            <- {"error":{"code":-32602,"message":"`textDocument.uri` is missing or cannot be read"},"id":9,"jsonrpc":"2.0"}
            <- {"id":2,"jsonrpc":"2.0","result":null}
            <- {"error":{"code":-32600,"message":"the server is shutting down"},"id":10,"jsonrpc":"2.0"}
            AfterShutdown
        "#]],
    );
}

#[test]
fn an_editor_that_can_register_later_is_told_then_what_is_formatted() {
    let can_register = r#"{"id":1,"method":"initialize","params":{"capabilities":{"textDocument":{"formatting":{"dynamicRegistration":true}}}}}"#;
    check(
        &[
            can_register,
            r#"{"method":"initialized"}"#,
            r#"{"id":"ferrocup-registration","result":null}"#,
            r#"{"method":"initialized"}"#,
            r#"{"id":"another","error":{"code":1,"message":"no"}}"#,
            r#"{"id":"ferrocup-registration","error":{"code":1,"message":"no"}}"#,
            r#"{"id":"ferrocup-registration","error":{}}"#,
            EXIT,
        ],
        &expect![[r#"
            <- {"id":1,"jsonrpc":"2.0","result":{"capabilities":{"experimental":{"protocolVersion":1},"positionEncoding":"utf-16","textDocumentSync":{"change":2,"openClose":true}},"serverInfo":{"name":"ferrocup","version":"…"}}}
            <- {"id":"ferrocup-registration","jsonrpc":"2.0","method":"client/registerCapability","params":{"registrations":[{"id":"textDocument/formatting","method":"textDocument/formatting","registerOptions":{"documentSelector":[{"language":"java","scheme":"file"}]}}]}}
            <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"the editor will not ask Ferrocup to format, because it refused the registration: no","type":2}}
            <- {"jsonrpc":"2.0","method":"window/logMessage","params":{"message":"the editor will not ask Ferrocup to format, because it refused the registration: it does not say why","type":2}}
            WithoutShutdown
        "#]],
    );
    for cannot in ["false", "null", "7"] {
        let initialize = can_register.replace("true", cannot);
        let initialized = r#"{"method":"initialized"}"#;
        let story = run(Cursor::new(frames(&[&initialize, initialized, EXIT])));
        assert!(story.contains("\"documentFormattingProvider\":true"));
        assert!(!story.contains("registerCapability"));
    }
}
