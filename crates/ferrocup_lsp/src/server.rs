//! The loop of the server. One thread reads messages, and the loop handles them in the order they
//! arrived. The loop holds all state, and alone writes.

use std::io::{self, BufReader, Read, Write};
use std::ops::ControlFlow;
use std::sync::mpsc;
use std::thread;

use ferrocup_diagnostics::Diagnostic;
use ferrocup_text::ColumnUnit;
use gen_lsp_types::{
    ErrorCodes, InitializeResult, MessageType, PositionEncodingKind, ServerCapabilities,
    ServerInfo, TextDocumentSync, TextDocumentSyncKind, TextDocumentSyncOptions,
};
use serde_json::{Value, json};

use crate::documents::{Change, Documents, Doubt};
use crate::framing::{FrameError, read_message, write_message};
use crate::message::{self, Incoming, MessageError, Params, RequestId};

/// The version of the server's own protocol, which it reports in its answer to `initialize`.
///
/// It covers what an extension relies on beyond the Language Server Protocol, and is neither the
/// version of that protocol nor that of Ferrocup. It is raised by a change that an extension made
/// for the earlier number cannot work with.
pub const PROTOCOL_VERSION: u32 = 1;

/// How the server was stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// By `exit` or by the end of the input, after a `shutdown`.
    AfterShutdown,
    /// By `exit` or by the end of the input, without a `shutdown`.
    WithoutShutdown,
    /// A message could not be read from the input or written to the output.
    StreamBroken,
}

const DID_OPEN: &str = "textDocument/didOpen";
const DID_CHANGE: &str = "textDocument/didChange";
const DID_CLOSE: &str = "textDocument/didClose";

/// What the thread that reads hands to the loop.
enum Event {
    /// The body of a message.
    Message(Vec<u8>),
    /// A frame could not be read. Nothing comes after it.
    Broken(FrameError),
    /// The input ended between two messages. Nothing comes after it.
    Ended,
}

/// Where the server is in the protocol's life cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// No `initialize` has come.
    Starting,
    /// `initialize` was answered.
    Running,
    /// `shutdown` was answered. Only `exit` is left.
    ShutDown,
}

/// Whether the server goes on after a message.
type Next = ControlFlow<()>;

/// Runs the server: reads messages from `input` and writes its own to `output`, until it is
/// stopped or a stream breaks.
///
/// `log` is handed what cannot go through the protocol, such as why a stream broke.
///
/// The input is read on a thread of its own. That thread is not waited for, because a read cannot
/// be interrupted: when `exit` stops the server, it may be waiting for more input still.
pub fn serve(
    input: impl Read + Send + 'static,
    output: impl Write,
    mut log: impl FnMut(Diagnostic),
) -> Stopped {
    let (sender, events) = mpsc::channel();
    let reader = thread::Builder::new()
        .name("ferrocup-lsp-reader".to_owned())
        .spawn(move || read_all(input, &sender));
    if reader.is_err() {
        log(Diagnostic::error(
            "the thread that reads the editor's messages could not be started",
        ));
        return Stopped::StreamBroken;
    }
    let mut server = Server {
        output,
        stage: Stage::Starting,
        documents: Documents::new(ColumnUnit::Utf16),
    };
    for event in events {
        match event {
            Event::Message(body) => match server.message(&body) {
                Ok(ControlFlow::Continue(())) => {}
                Ok(ControlFlow::Break(())) => return server.stopped(),
                Err(_) => {
                    log(Diagnostic::error(
                        "a message to the editor could not be written",
                    ));
                    return Stopped::StreamBroken;
                }
            },
            Event::Broken(error) => {
                log(Diagnostic::error(format!(
                    "the editor's messages can no longer be read: {error}"
                )));
                return Stopped::StreamBroken;
            }
            Event::Ended => return server.stopped(),
        }
    }
    // The thread that reads always says how the input ended, unless it panicked.
    Stopped::StreamBroken
}

/// Reads every message of `input`. It stops early when the loop is gone.
fn read_all(input: impl Read, events: &mpsc::Sender<Event>) {
    let mut input = BufReader::new(input);
    loop {
        let (event, is_last) = match read_message(&mut input) {
            Ok(Some(body)) => (Event::Message(body), false),
            Ok(None) => (Event::Ended, true),
            Err(error) => (Event::Broken(error), true),
        };
        if events.send(event).is_err() || is_last {
            return;
        }
    }
}

/// The state of the server.
struct Server<W> {
    output: W,
    stage: Stage,
    documents: Documents,
}

impl<W: Write> Server<W> {
    /// How the server was stopped, when it is stopped now and no stream broke.
    fn stopped(&self) -> Stopped {
        match self.stage {
            Stage::ShutDown => Stopped::AfterShutdown,
            Stage::Starting | Stage::Running => Stopped::WithoutShutdown,
        }
    }

    /// Handles one message.
    fn message(&mut self, body: &[u8]) -> io::Result<Next> {
        match message::read(body) {
            Ok(Incoming::Request { id, method, params }) => {
                // A request with the method of such a notice is refused, so a change is lost.
                if matches!(method.as_str(), DID_OPEN | DID_CHANGE | DID_CLOSE) {
                    self.let_go_of_all(
                        "a request took the place of a notification about a document",
                    )?;
                }
                self.request(&id, &method, params)?;
            }
            Ok(Incoming::Notice { method, .. }) if method == "exit" => return Ok(Next::Break(())),
            Ok(Incoming::Notice { method, params }) if self.stage == Stage::Running => {
                self.notice(&method, params)?;
            }
            // Before `initialize` and after `shutdown`, the protocol has every notice but `exit`
            // dropped.
            Ok(Incoming::Notice { .. } | Incoming::Answer) => {}
            Err(error) => {
                // It may have been a change to a document, and nothing says to which.
                self.let_go_of_all("a message from the editor could not be read")?;
                let code = match error {
                    MessageError::NotJson => ErrorCodes::ParseError,
                    MessageError::NotAMessage => ErrorCodes::InvalidRequest,
                };
                self.refuse(None, code, &error.to_string())?;
            }
        }
        Ok(Next::Continue(()))
    }

    fn request(&mut self, id: &RequestId, method: &str, params: Params) -> io::Result<()> {
        match (self.stage, method) {
            (Stage::Starting, "initialize") => {
                let unit = column_unit(params);
                self.documents = Documents::new(unit);
                self.stage = Stage::Running;
                self.send(&message::answer(id, &initialize_result(unit)))
            }
            (Stage::Starting, _) => self.refuse(
                Some(id),
                ErrorCodes::ServerNotInitialized,
                "the server has not been initialized",
            ),
            (Stage::Running, "initialize") => self.refuse(
                Some(id),
                ErrorCodes::InvalidRequest,
                "the server is initialized already",
            ),
            (Stage::Running, "shutdown") => {
                self.stage = Stage::ShutDown;
                self.documents = Documents::new(ColumnUnit::Utf16);
                self.send(&message::answer(id, &Value::Null))
            }
            (Stage::Running, _) => self.refuse(
                Some(id),
                ErrorCodes::MethodNotFound,
                &format!("the server does not answer `{method}`"),
            ),
            (Stage::ShutDown, _) => self.refuse(
                Some(id),
                ErrorCodes::InvalidRequest,
                "the server is shutting down",
            ),
        }
    }

    /// Handles a notice that comes between `initialize` and `shutdown`.
    fn notice(&mut self, method: &str, params: Params) -> io::Result<()> {
        match method {
            DID_OPEN | DID_CHANGE | DID_CLOSE => self.document_notice(method, params),
            // The protocol has a notice that the server does not know dropped.
            _ => Ok(()),
        }
    }

    /// Handles a notice that a document was opened, changed or closed.
    fn document_notice(&mut self, method: &str, mut params: Params) -> io::Result<()> {
        // It is read first, so that the document is known when the rest can't be read.
        let Ok(uri) = params.take::<String>(&["textDocument", "uri"]) else {
            let reason = "a message about a document does not say which one";
            if self.let_go_of_all(reason)? {
                return Ok(());
            }
            return self.log(reason);
        };
        let result = match method {
            DID_OPEN => {
                let was_open = self.documents.close(&uri);
                let result = self.did_open(&uri, params);
                if was_open && result.is_ok() {
                    self.log(&format!(
                        "`{uri}` was opened again without being closed; its new text is used"
                    ))?;
                }
                result
            }
            DID_CHANGE => self.did_change(&uri, params),
            _ => {
                self.documents.close(&uri);
                Ok(())
            }
        };
        match result {
            Ok(()) => Ok(()),
            Err(doubt) => self.let_go(&uri, &doubt),
        }
    }

    fn did_open(&mut self, uri: &str, mut params: Params) -> Result<(), Doubt> {
        let version = params
            .take(&["textDocument", "version"])
            .map_err(Doubt::Unreadable)?;
        let text = params
            .take(&["textDocument", "text"])
            .map_err(Doubt::Unreadable)?;
        self.documents.open(uri.to_owned(), version, text)
    }

    fn did_change(&mut self, uri: &str, mut params: Params) -> Result<(), Doubt> {
        let version = params
            .take(&["textDocument", "version"])
            .map_err(Doubt::Unreadable)?;
        let changes = params
            .take::<Vec<Value>>(&["contentChanges"])
            .and_then(|changes| {
                changes
                    .into_iter()
                    .map(|change| Change::read(Params::new(change)))
                    .collect()
            })
            .map_err(Doubt::Unreadable)?;
        self.documents.change(uri, version, changes)
    }

    /// Lets a document go whose text can no longer be known, and says so once.
    fn let_go(&mut self, uri: &str, doubt: &Doubt) -> io::Result<()> {
        if !self.documents.let_go(uri.to_owned()) {
            return Ok(());
        }
        self.log(&format!("the text of `{uri}` is no longer known: {doubt}"))?;
        self.warn(&format!(
            "Ferrocup can no longer follow the changes to `{uri}`. Close it and open it again."
        ))
    }

    /// Lets every open document go, and says so once for all of them. Gives back whether there was
    /// one: without one, nothing is said.
    fn let_go_of_all(&mut self, reason: &str) -> io::Result<bool> {
        if !self.documents.let_go_of_all() {
            return Ok(false);
        }
        self.log(&format!(
            "the text of every open document is no longer known: {reason}"
        ))?;
        self.warn(
            "Ferrocup can no longer follow the changes to any open document. Close every open \
             document and open it again.",
        )?;
        Ok(true)
    }

    /// Writes a line to the log that the editor keeps for the server.
    fn log(&mut self, text: &str) -> io::Result<()> {
        self.send(&message::window(
            "window/logMessage",
            MessageType::Warning,
            text,
        ))
    }

    /// Has the editor show a warning.
    fn warn(&mut self, text: &str) -> io::Result<()> {
        self.send(&message::window(
            "window/showMessage",
            MessageType::Warning,
            text,
        ))
    }

    /// Answers a request with an error, or a message whose id could not be read.
    fn refuse(
        &mut self,
        id: Option<&RequestId>,
        code: ErrorCodes,
        message: &str,
    ) -> io::Result<()> {
        self.send(&message::error(id, code, message))
    }

    fn send(&mut self, body: &[u8]) -> io::Result<()> {
        write_message(&mut self.output, body)
    }
}

/// The answer to `initialize`, for an editor whose positions count in `unit`.
fn initialize_result(unit: ColumnUnit) -> InitializeResult {
    InitializeResult {
        capabilities: ServerCapabilities {
            position_encoding: Some(match unit {
                ColumnUnit::Utf8 => PositionEncodingKind::UTF8,
                ColumnUnit::Utf16 => PositionEncodingKind::UTF16,
            }),
            text_document_sync: Some(TextDocumentSync::Options(TextDocumentSyncOptions {
                open_close: Some(true),
                change: Some(TextDocumentSyncKind::Incremental),
                ..TextDocumentSyncOptions::default()
            })),
            experimental: Some(json!({ "protocolVersion": PROTOCOL_VERSION })),
            ..ServerCapabilities::default()
        },
        server_info: Some(ServerInfo {
            name: "ferrocup".to_owned(),
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        }),
    }
}

/// What the `character` of a position counts: bytes when the editor offers them, and otherwise
/// UTF-16 code units, which every editor supports. An offer that can't be read is no offer.
fn column_unit(mut params: Params) -> ColumnUnit {
    let offered: Vec<Value> = params
        .take(&["capabilities", "general", "positionEncodings"])
        .unwrap_or_default();
    if offered.iter().any(|unit| unit == "utf-8") {
        ColumnUnit::Utf8
    } else {
        ColumnUnit::Utf16
    }
}
