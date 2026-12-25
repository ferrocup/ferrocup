//! Fuzzes whole sessions of the language server. No run of messages may make it panic or hang, and
//! for every run:
//!
//! - what it writes is JSON in frames;
//! - each request is answered once, unless the server stopped first, and nothing else is answered
//!   but a message that is not understood;
//! - it lets a document go when a model of the editor says that its text can no longer be known, and
//!   at no other time;
//! - it stops as the messages say it must.
//!
//! The first byte of an input says how the rest is read. An odd one makes it the stream itself. An
//! even one makes each byte of the rest pick a message, and gives each request an id of its own. A
//! message about a document takes more bytes, which say what is changed and to what.
#![no_main]
#![expect(
    clippy::disallowed_types,
    reason = "`fuzz_target!` expands to code that opens a file"
)]

#[expect(
    dead_code,
    reason = "a session shows when a document is let go, and not its text"
)]
#[path = "../../../../crates/ferrocup_lsp/src/editor_model.rs"]
mod editor_model;

use std::collections::BTreeMap;
use std::io::Cursor;

use ferrocup_lsp::{Stopped, read_message, serve, write_message};
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

use editor_model::{EditorModel, Position, Unit};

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

/// The documents that a message can be about.
const DOCUMENTS: [&str; 2] = ["file:///A.java", "file:///b/ferrocup.toml"];

/// The texts that a document is opened with, or that a change puts in.
const TEXTS: &[&str] = &[
    "",
    "a",
    "\n",
    "\r",
    "\r\n",
    "é",
    "中\n",
    "😀",
    "\u{FEFF}",
    "ab\r\ncd\ref\ngh",
];

/// What the server must write, in order.
#[derive(Debug, PartialEq, Eq)]
enum Written {
    /// The answer to a request, or to a message that is not understood, which has no id.
    Answer(Option<u64>),
    /// The line in the log that a document was opened again.
    OpenedAgain,
    /// The line in the log and the warning that one document was let go, or all of them.
    LetGo(Option<&'static str>),
}

/// A document as the editor has it.
enum Held {
    Open { version: i32, model: EditorModel },
    LetGo,
}

/// A session, and what it must bring about.
struct Session {
    stream: Vec<u8>,
    written: Vec<Written>,
    unit: Unit,
    documents: BTreeMap<&'static str, Held>,
    is_open: bool,
    is_shut_down: bool,
    has_ended: bool,
}

impl Session {
    /// The session that the bytes of an input pick.
    fn new(data: &[u8]) -> Option<Self> {
        let mut session = Self {
            stream: Vec::new(),
            written: Vec::new(),
            unit: Unit::Utf16,
            documents: BTreeMap::new(),
            is_open: false,
            is_shut_down: false,
            has_ended: false,
        };
        let mut data = data.iter().map(|&byte| usize::from(byte));
        let mut id = 0;
        while let Some(pick) = data.next() {
            // Half of the bytes pick a message about a document.
            if pick < 128 {
                session.simple(pick % MESSAGES.len(), id)?;
                id += 1;
            } else {
                session.document(pick, &mut data)?;
            }
        }
        Some(session)
    }

    fn send(&mut self, message: &str) -> Option<()> {
        write_message(&mut self.stream, message.as_bytes()).ok()
    }

    fn simple(&mut self, pick: usize, id: u64) -> Option<()> {
        let message = MESSAGES.get(pick)?.replace("ID", &id.to_string());
        self.send(&message)?;
        self.has_ended |= message.contains("exit");
        if self.has_ended {
        } else if pick >= MESSAGES.len() - NOT_UNDERSTOOD {
            let mut let_go = false;
            for held in self.documents.values_mut() {
                let_go |= matches!(held, Held::Open { .. });
                *held = Held::LetGo;
            }
            if let_go {
                self.written.push(Written::LetGo(None));
            }
            self.written.push(Written::Answer(None));
        } else if message.contains("id") && message.contains("method") {
            self.written.push(Written::Answer(Some(id)));
            if message.contains("initialize") && !self.is_open {
                self.is_open = true;
                if message.contains("utf-8") {
                    self.unit = Unit::Bytes;
                }
            } else if message.contains("shutdown") && self.is_open {
                self.is_shut_down = true;
                self.documents.clear();
            }
        }
        Some(())
    }

    /// Sends a message about a document, which `data` says more about.
    fn document(&mut self, pick: usize, data: &mut impl Iterator<Item = usize>) -> Option<()> {
        let uri = *DOCUMENTS.get(pick % DOCUMENTS.len())?;
        let is_heard = self.is_open && !self.is_shut_down && !self.has_ended;
        let mut next = || data.next().unwrap_or(0);
        match pick / DOCUMENTS.len() % 8 {
            0 => {
                let text = *TEXTS.get(next() % TEXTS.len())?;
                let document = json!({ "uri": uri, "version": 1, "text": text });
                self.send(&notice("didOpen", &json!({ "textDocument": document })))?;
                if is_heard {
                    let model = EditorModel::new(text, self.unit);
                    let held = Held::Open { version: 1, model };
                    if let Some(Held::Open { .. }) = self.documents.insert(uri, held) {
                        self.written.push(Written::OpenedAgain);
                    }
                }
            }
            1 => {
                self.send(&notice(
                    "didClose",
                    &json!({ "textDocument": { "uri": uri } }),
                ))?;
                if is_heard {
                    self.documents.remove(uri);
                }
            }
            _ => {
                let change = next();
                let text = *TEXTS.get(change % TEXTS.len())?;
                let mut position = || -> Position { (small(next()), small(next())) };
                let range = (change < 240).then(|| (position(), position()));
                // Every version but one in 64 is higher than the one before it.
                let is_newer = change % 64 != 63;
                let held = self.documents.remove(uri).filter(|_| is_heard);
                let (version, is_kept, held) = match held {
                    Some(Held::Open { version, mut model }) => {
                        let version = version + i32::from(is_newer);
                        let is_kept = is_newer && model.replace(range, text);
                        (version, is_kept, Some(Held::Open { version, model }))
                    }
                    held => (2, false, held),
                };
                self.send(&notice(
                    "didChange",
                    &json!({
                        "textDocument": { "uri": uri, "version": version },
                        "contentChanges": [change_of(range, text)],
                    }),
                ))?;
                if is_heard {
                    if !is_kept && !matches!(held, Some(Held::LetGo)) {
                        self.written.push(Written::LetGo(Some(uri)));
                    }
                    let held = held.filter(|_| is_kept).unwrap_or(Held::LetGo);
                    self.documents.insert(uri, held);
                }
            }
        }
        Some(())
    }

    fn stopped(&self) -> Stopped {
        if self.is_shut_down {
            Stopped::AfterShutdown
        } else {
            Stopped::WithoutShutdown
        }
    }
}

fn small(number: usize) -> u32 {
    u32::try_from(number % 8).unwrap_or(0)
}

fn notice(method: &str, params: &Value) -> String {
    json!({ "method": format!("textDocument/{method}"), "params": params }).to_string()
}

fn change_of(range: Option<(Position, Position)>, text: &str) -> Value {
    let position = |(line, character)| json!({ "line": line, "character": character });
    match range {
        Some((start, end)) => {
            json!({ "range": { "start": position(start), "end": position(end) }, "text": text })
        }
        None => json!({ "text": text }),
    }
}

/// What the messages of the server say. A document let go is said twice, in the log and in a
/// warning, which count as one.
fn written(messages: &[Value]) -> Vec<Written> {
    let mut written = Vec::new();
    let mut messages = messages.iter();
    while let Some(message) = messages.next() {
        let Some(method) = message.get("method") else {
            written.push(Written::Answer(message.get("id").and_then(Value::as_u64)));
            continue;
        };
        assert_eq!(
            method, "window/logMessage",
            "a warning follows its line in the log"
        );
        if message.to_string().contains("opened again") {
            written.push(Written::OpenedAgain);
            continue;
        }
        let warning = messages.next();
        assert_eq!(
            warning.and_then(|warning| warning.get("method")),
            Some(&json!("window/showMessage"))
        );
        let warning = warning.map_or_default(Value::to_string);
        let uri = DOCUMENTS.into_iter().find(|uri| warning.contains(uri));
        written.push(Written::LetGo(uri));
    }
    written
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
    let Some(session) = Session::new(rest) else {
        return;
    };
    let (messages, stopped) = run(session.stream.clone());
    assert_eq!(stopped, session.stopped());
    assert_eq!(written(&messages), session.written);
});
