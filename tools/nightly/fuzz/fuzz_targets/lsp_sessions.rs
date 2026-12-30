//! Fuzzes whole sessions of the language server. No run of messages may make it panic or hang, and
//! for every run:
//!
//! - what it writes is JSON in frames;
//! - each request is answered once, unless the server stopped first, and nothing else is answered
//!   but a message that is not understood;
//! - it lets a document go when a model of the editor says that its text can no longer be known, and
//!   at no other time;
//! - the edits that format a document or a range of it, made in the text of that model, give what the
//!   engine makes of that text and of the bytes that the model says the range covers, so the text that
//!   the server holds is the editor's;
//! - the problems it shows last of a `ferrocup.toml` are as many as that text has, or the first 100 and
//!   one that says how many more there are, and none when the file is closed or let go;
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
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a target stops at what is wrong"
)]

#[path = "../../../../crates/ferrocup_lsp/src/editor_model.rs"]
mod editor_model;

use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::sync::{Arc, LazyLock};

use ferrocup_config::{FERROCUP_VERSION, Settings};
use ferrocup_engine::{FileResult, Part, format};
use ferrocup_lsp::{Stopped, read_message, serve, write_message};
use ferrocup_text::{Offset, SourceText, TextRange, apply_edits};
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

use editor_model::{EditorModel, Position, Unit};

/// The messages that a byte picks from. `ID` stands for an id that no other message has. The last
/// ones cannot be understood.
const MESSAGES: &[&str] = &[
    r#"{"id":ID,"method":"initialize"}"#,
    r#"{"id":ID,"method":"initialize","params":{"initializationOptions":{"workers":1}}}"#,
    r#"{"id":ID,"method":"initialize","params":{"initializationOptions":{"workers":"1"}}}"#,
    r#"{"id":ID,"method":"initialize","params":{"capabilities":{"general":{"positionEncodings":["utf-8"]}}}}"#,
    r#"{"id":ID,"method":"initialize","params":{"capabilities":{"textDocument":{"formatting":{"dynamicRegistration":true},"rangeFormatting":{"dynamicRegistration":true}}}}}"#,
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
static DOCUMENTS: LazyLock<[String; 2]> = LazyLock::new(|| {
    let folder = PROJECT.0.as_str();
    [
        format!("file://{folder}/A.java"),
        format!("file://{folder}/b/ferrocup.toml"),
    ]
});

/// A folder with a `ferrocup.toml`, and the settings in that file. Every line ending in a text is
/// changed by them unless it is the one they name.
static PROJECT: LazyLock<(String, Settings)> = LazyLock::new(project);

#[expect(
    clippy::disallowed_methods,
    reason = "the server reads the settings of a document from the disk"
)]
fn project() -> (String, Settings) {
    // The path has nothing to escape, so it is its own address.
    let folder = std::env::temp_dir().join("ferrocup-fuzz-lsp-sessions");
    let folder = folder.to_str().expect("the folder has a plain name");
    let toml = format!(
        "java-version = 17\nferrocup-version = \"{FERROCUP_VERSION}\"\n\
         [formatter]\nline-ending = \"crlf\"\n"
    );
    // No `.gitignore` file above it is read.
    fs::create_dir_all(format!("{folder}/.git")).expect("the folder can be made");
    // Another run may read the file now, so it is put in place whole.
    let new = format!("{folder}/{}", std::process::id());
    fs::write(&new, &toml).expect("the file can be written");
    fs::rename(new, format!("{folder}/ferrocup.toml")).expect("the file can be put in place");
    let text = SourceText::from_string(toml).expect("the settings are a text");
    let file = ferrocup_config::read(&text);
    let settings = file.settings().expect("the settings are right").clone();
    (folder.to_owned(), settings)
}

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
    "\n// é😀\r",
    "/* 中 */ \r\n",
    ";\r//\n",
    "class  é  {\n int  a ;\r\n /* 😀 */ int  b ;\r int  c ;\n}\n",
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
    /// The request that registers what the server formats.
    Registration,
}

/// A request to format that a worker has, whose answer comes when it is done.
struct Asked {
    uri: &'static str,
    /// The text of the document when it was asked for.
    model: EditorModel,
    part: Part,
    /// How many things the server had to write before the document changed, if it did since, and before
    /// the request was cancelled, if it was. The request must be answered by then.
    changed_after: Option<usize>,
    cancelled_after: Option<usize>,
}

/// A document as the editor has it.
enum Held {
    Open { version: i32, model: EditorModel },
    LetGo,
}

/// A session, and what it must bring about.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a thing that happened, whatever else did"
)]
struct Session {
    stream: Vec<u8>,
    written: Vec<Written>,
    unit: Unit,
    documents: BTreeMap<&'static str, Held>,
    /// The requests that a worker gets, by their ids.
    asked: BTreeMap<u64, Asked>,
    registers: bool,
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
            asked: BTreeMap::new(),
            registers: false,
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
                session.document(pick, id, &mut data)?;
                id += 1;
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
            self.changed(None);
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
            if message.contains(r#""workers":"1""#) && !self.is_open {
                // It is refused, and the editor may send another.
            } else if message.contains("initialize") && !self.is_open {
                self.is_open = true;
                if message.contains("utf-8") {
                    self.unit = Unit::Bytes;
                }
                self.registers = message.contains("dynamicRegistration");
            } else if message.contains("shutdown") && self.is_open {
                self.is_shut_down = true;
                self.documents.clear();
            }
        } else if message.contains("initialized") && self.is_heard() && self.registers {
            self.registers = false;
            self.written.push(Written::Registration);
        }
        Some(())
    }

    /// Whether the server acts on a message about a document.
    fn is_heard(&self) -> bool {
        self.is_open && !self.is_shut_down && !self.has_ended
    }

    /// Says that a document changed, or that all may have. An answer for its text may be refused.
    fn changed(&mut self, uri: Option<&str>) {
        for asked in self.asked.values_mut() {
            if uri.is_none_or(|uri| uri == asked.uri) {
                asked.changed_after.get_or_insert(self.written.len());
            }
        }
    }

    /// Asks for the format of a document, or of a range of it.
    fn format(
        &mut self,
        uri: &'static str,
        id: u64,
        range: Option<(Position, Position)>,
    ) -> Option<()> {
        let document = json!({ "uri": uri });
        let (method, params) = match range {
            Some(range) => (
                "textDocument/rangeFormatting",
                json!({ "textDocument": document, "range": range_of(range) }),
            ),
            None => (
                "textDocument/formatting",
                json!({ "textDocument": document }),
            ),
        };
        self.send(&json!({ "id": id, "method": method, "params": params }).to_string())?;
        let java = DOCUMENTS.first().map(String::as_str);
        let held = match self.documents.get(uri) {
            Some(Held::Open { model, .. }) if self.is_heard() && Some(uri) == java => {
                part_of(model, range).map(|part| (model, part))
            }
            _ => None,
        };
        match held {
            Some((model, part)) => {
                let asked = Asked {
                    uri,
                    model: model.clone(),
                    part,
                    changed_after: None,
                    cancelled_after: None,
                };
                self.asked.insert(id, asked);
            }
            None if self.has_ended => {}
            // The server answers it at once: with no edits, or with an error.
            None => self.written.push(Written::Answer(Some(id))),
        }
        Some(())
    }

    /// Cancels a request, or what is none.
    fn cancel(&mut self, id: u64) -> Option<()> {
        self.send(&json!({ "method": "$/cancelRequest", "params": { "id": id } }).to_string())?;
        if self.is_heard()
            && let Some(asked) = self.asked.get_mut(&id)
            // A change came first and had it answered.
            && asked.changed_after.is_none()
        {
            asked.cancelled_after.get_or_insert(self.written.len());
        }
        Some(())
    }

    /// Sends a message about a document, which `data` says more about.
    fn document(
        &mut self,
        pick: usize,
        id: u64,
        data: &mut impl Iterator<Item = usize>,
    ) -> Option<()> {
        let uri = DOCUMENTS.get(pick % DOCUMENTS.len())?.as_str();
        let is_heard = self.is_heard();
        let what = pick / DOCUMENTS.len() % 8;
        if what == 2 {
            return self.format(uri, id, None);
        }
        if what == 4 {
            let mut position = || {
                (
                    small(data.next().unwrap_or(0)),
                    small(data.next().unwrap_or(0)),
                )
            };
            return self.format(uri, id, Some((position(), position())));
        }
        if what == 3 {
            let earlier = u64::try_from(data.next().unwrap_or(0)).ok()?;
            return self.cancel(id.saturating_sub(earlier % 8));
        }
        // After `shutdown` the server forgets every document at once.
        self.changed((!self.is_shut_down).then_some(uri));
        let mut next = || data.next().unwrap_or(0);
        match what {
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

    /// The version and the number of the problems of the `ferrocup.toml` when the session ends.
    fn problems(&self) -> (Option<i32>, usize) {
        let uri = DOCUMENTS.last().map(String::as_str);
        match uri.and_then(|uri| self.documents.get(uri)) {
            Some(Held::Open { version, model }) => {
                let text = SourceText::from_string(model.text());
                // A text that is refused has one problem.
                let count = text.map_or(1, |text| ferrocup_config::read(&text).problems().len());
                // Of more than 100, one more says how many are not shown.
                let count = count.min(101);
                (Some(*version), count)
            }
            _ => (None, 0),
        }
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
    match range {
        Some(range) => json!({ "range": range_of(range), "text": text }),
        None => json!({ "text": text }),
    }
}

fn range_of((start, end): (Position, Position)) -> Value {
    let position = |(line, character)| json!({ "line": line, "character": character });
    json!({ "start": position(start), "end": position(end) })
}

/// The part of a text that a request means, or `None` when its range is none of the text.
fn part_of(model: &EditorModel, range: Option<(Position, Position)>) -> Option<Part> {
    let Some(range) = range else {
        return Some(Part::WholeFile);
    };
    let bytes = model.bytes(range)?;
    let range = TextRange::new(
        Offset::from_usize(bytes.start)?,
        Offset::from_usize(bytes.end)?,
    )?;
    Some(Part::Range(range))
}

/// What the messages of the server say. A document let go is said twice, in the log and in a
/// warning, which count as one.
fn written(messages: &[Value]) -> Vec<Written> {
    let mut written = Vec::new();
    let mut messages = messages.iter();
    while let Some(message) = messages.next() {
        let Some(method) = message.get("method") else {
            if let Some(edits) = message.get("result").and_then(Value::as_array) {
                assert!(
                    edits.is_empty(),
                    "a text that the server lacks has no edits"
                );
            }
            written.push(Written::Answer(message.get("id").and_then(Value::as_u64)));
            continue;
        };
        if method == "client/registerCapability" {
            written.push(Written::Registration);
            continue;
        }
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
        let uri = DOCUMENTS.iter().find(|uri| warning.contains(uri.as_str()));
        let uri = uri.map(String::as_str);
        written.push(Written::LetGo(uri));
    }
    written
}

/// The version and the number of the problems in a notice, which is about the `ferrocup.toml`.
fn problems_shown(message: &Value) -> (Option<i32>, usize) {
    let uri = message.pointer("/params/uri").and_then(Value::as_str);
    assert_eq!(uri, DOCUMENTS.last().map(String::as_str));
    let version = message.pointer("/params/version").and_then(Value::as_i64);
    let version = version.map(|version| i32::try_from(version).expect("a version is small"));
    let problems = message.pointer("/params/diagnostics");
    let problems = problems.and_then(Value::as_array);
    (version, problems.expect("the notice has a list").len())
}

/// Whether a message says in the log why a document was left as it is.
fn is_reason(message: &Value) -> bool {
    let text = message.pointer("/params/message").and_then(Value::as_str);
    text.is_some_and(|text| text.starts_with(&PROJECT.0))
}

/// The text that the engine makes of a text, or of a part of it. It is the same one when the engine
/// leaves it as it is.
fn formatted(text: String, part: Part) -> String {
    let source = SourceText::from_string(text.clone()).map(Arc::new);
    match format(source.as_ref(), &PROJECT.1, part) {
        FileResult::Formatted { edits } => {
            apply_edits(&text, &edits).expect("the edits are in order")
        }
        FileResult::Reported(_) => text,
        result => panic!("a text is formatted or reported, and not {result:?}"),
    }
}

/// Checks the answer to a request that a worker had, which came after `before` other things.
fn check_answer(answer: &Value, mut asked: Asked, before: usize) {
    const CONTENT_MODIFIED: i64 = -32801;
    const REQUEST_CANCELLED: i64 = -32800;
    for after in [asked.changed_after, asked.cancelled_after] {
        assert!(
            after.is_none_or(|after| before <= after),
            "it is answered by the time that nobody wants the edits"
        );
    }
    if let Some(error) = answer.get("error") {
        match error.get("code").and_then(Value::as_i64) {
            // A change has a request answered only when it was not cancelled before.
            Some(CONTENT_MODIFIED) => {
                assert!(asked.changed_after.is_some() && asked.cancelled_after.is_none());
            }
            Some(REQUEST_CANCELLED) => assert!(asked.cancelled_after.is_some()),
            _ => panic!("the server failed: {error}"),
        }
        return;
    }
    let edits = answer.get("result").and_then(Value::as_array);
    let edits: Vec<_> = edits
        .expect("an answer has edits")
        .iter()
        .map(|edit| {
            let position = |end: &str| {
                let number = |name: &str| {
                    let number = edit.pointer(&format!("/range/{end}/{name}"));
                    let number = number.and_then(Value::as_u64);
                    let number = number.and_then(|number| u32::try_from(number).ok());
                    number.expect("a position is two numbers")
                };
                (number("line"), number("character"))
            };
            let text = edit.get("newText").and_then(Value::as_str);
            let text = text.expect("an edit has a new text").to_owned();
            (position("start"), position("end"), text)
        })
        .collect();
    let expected = formatted(asked.model.text(), asked.part);
    assert!(asked.model.apply(&edits), "the edits fit the text");
    assert_eq!(asked.model.text(), expected);
}

/// Runs the server, and gives the messages it wrote and how it stopped.
fn run(stream: Vec<u8>) -> (Vec<Value>, Stopped) {
    let mut output = Vec::new();
    let stopped = serve(Cursor::new(stream), &mut output, |_, _| {}, || None);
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
    let Some(mut session) = Session::new(rest) else {
        return;
    };
    let (messages, stopped) = run(session.stream.clone());
    // They come in any order, between the others.
    let mut others = Vec::new();
    // The version and the number of the problems that are shown.
    let mut shown = (None, 0);
    for message in messages {
        if message.get("method") == Some(&json!("textDocument/publishDiagnostics")) {
            shown = problems_shown(&message);
            continue;
        }
        let id = message.get("id").and_then(Value::as_u64);
        match id.and_then(|id| session.asked.remove(&id)) {
            Some(asked) => check_answer(&message, asked, written(&others).len()),
            // Why a document was left as it is. Its text was checked with the answer.
            None if is_reason(&message) => {}
            None => others.push(message),
        }
    }
    assert!(
        session.asked.is_empty() || session.has_ended,
        "every request is answered, unless `exit` came first"
    );
    assert_eq!(stopped, session.stopped());
    assert_eq!(written(&others), session.written);
    if session.is_heard() {
        assert_eq!(shown, session.problems());
    }
});
