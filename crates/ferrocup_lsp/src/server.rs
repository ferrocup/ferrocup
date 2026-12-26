//! The loop of the server. One thread reads messages, and the loop handles them in the order they
//! arrived. The loop holds all state, and alone writes. What would hold it up is done by workers, whose
//! results come to the loop as messages do.

use std::collections::BTreeMap;
use std::io::{self, BufReader, Read, Write};
use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::sync::{Arc, mpsc};
use std::thread;

use ferrocup_diagnostics::Diagnostic;
use ferrocup_text::ColumnUnit;
use ferrocup_workspace::{FERROCUP_TOML, FilePath, available_threads};
use gen_lsp_types::{
    ErrorCodes, InitializeResult, LspErrorCodes, MessageType, PositionEncodingKind,
    ServerCapabilities, ServerInfo, TextDocumentSync, TextDocumentSyncKind,
    TextDocumentSyncOptions,
};
use serde_json::{Value, json};

use crate::address::file_path;
use crate::documents::{Change, Document, Documents, Doubt, NotHeld};
use crate::framing::{FrameError, read_message, write_message};
use crate::message::{self, Incoming, MessageError, Params, RequestId};
use crate::work::{self, Outcome, Task};
use crate::workers::{Dropped, Ended, Finished, NoThread, Workers};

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
const FORMATTING: &str = "textDocument/formatting";

/// The id of the one request that the server makes: to register what it formats.
const REGISTRATION: &str = "ferrocup-registration";

/// What the threads hand to the loop.
enum Event {
    /// The body of a message.
    Message(Vec<u8>),
    /// A frame could not be read. Nothing comes after it.
    Broken(FrameError),
    /// The input ended between two messages. Nothing comes after it.
    Ended,
    /// The thread that reads is gone. This comes after the one of the two above that came, and alone
    /// when that thread panicked.
    ReaderGone,
    /// A worker is done with a piece of work.
    Finished(Finished),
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
/// be interrupted: when `exit` stops the server, it may be waiting for more input still. Every other
/// thread has ended when this returns.
pub fn serve(
    input: impl Read + Send + 'static,
    output: impl Write,
    log: impl FnMut(Diagnostic),
) -> Stopped {
    serve_with(input, output, log, available_threads(), work::run)
}

/// Runs the server with up to `most` workers, and `work` as what each does.
fn serve_with(
    input: impl Read + Send + 'static,
    output: impl Write,
    mut log: impl FnMut(Diagnostic),
    most: NonZeroUsize,
    work: impl Fn(Task) -> Outcome + Send + Sync + 'static,
) -> Stopped {
    let (sender, events) = mpsc::channel();
    let reader = thread::Builder::new().name("ferrocup-lsp-reader".to_owned());
    let to_loop = Reader(sender.clone());
    if reader.spawn(move || read_all(input, &to_loop)).is_err() {
        log(Diagnostic::error(
            "the thread that reads the editor's messages could not be started",
        ));
        return Stopped::StreamBroken;
    }
    let workers = Workers::new(most, work, move |finished| {
        // When the loop is gone, nobody waits for it.
        let _ = sender.send(Event::Finished(finished));
    });
    let mut server = Server::new(output, workers);
    let stopped = server.run(&events, &mut log);
    server.end();
    stopped
}

/// The way of the thread that reads to the loop, which hears of its end however it comes.
struct Reader(mpsc::Sender<Event>);

impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.0.send(Event::ReaderGone);
    }
}

/// Reads every message of `input`. It stops early when the loop is gone.
fn read_all(input: impl Read, to_loop: &Reader) {
    let mut input = BufReader::new(input);
    loop {
        let (event, is_last) = match read_message(&mut input) {
            Ok(Some(body)) => (Event::Message(body), false),
            Ok(None) => (Event::Ended, true),
            Err(error) => (Event::Broken(error), true),
        };
        if to_loop.0.send(event).is_err() || is_last {
            return;
        }
    }
}

/// The state of the server.
struct Server<W> {
    output: W,
    stage: Stage,
    documents: Documents,
    /// Whether the server registers what it formats once the editor says that it is ready.
    registers_formatting: bool,
    workers: Workers,
    /// The number of the last piece of work.
    last_number: u64,
    /// The requests that a worker has, each by the number of its work.
    in_progress: BTreeMap<u64, InProgress>,
}

/// A request that a worker has.
struct InProgress {
    id: RequestId,
    uri: String,
    /// The document that the work reads.
    snapshot: Document,
    dropped: Dropped,
}

impl<W: Write> Server<W> {
    fn new(output: W, workers: Workers) -> Self {
        Self {
            output,
            stage: Stage::Starting,
            documents: Documents::new(ColumnUnit::Utf16),
            registers_formatting: false,
            workers,
            last_number: 0,
            in_progress: BTreeMap::new(),
        }
    }

    /// Handles what comes from the threads, until the server is stopped or a stream breaks.
    fn run(&mut self, events: &mpsc::Receiver<Event>, log: &mut impl FnMut(Diagnostic)) -> Stopped {
        // Once the input has ended, what was asked for already is still answered.
        let mut input_ended = false;
        while !(input_ended && self.in_progress.is_empty()) {
            // The workers have the other end, so there is always a next one.
            let Ok(event) = events.recv() else {
                return Stopped::StreamBroken;
            };
            let next = match event {
                Event::Message(body) => self.message(&body),
                Event::Finished(finished) => self.finished(finished),
                Event::Broken(error) => {
                    log(Diagnostic::error(format!(
                        "the editor's messages can no longer be read: {error}"
                    )));
                    return Stopped::StreamBroken;
                }
                Event::Ended => {
                    input_ended = true;
                    continue;
                }
                Event::ReaderGone if input_ended => continue,
                Event::ReaderGone => return Stopped::StreamBroken,
            };
            match next {
                Ok(ControlFlow::Continue(())) => {}
                Ok(ControlFlow::Break(())) => break,
                // The editor has gone, and the end of the input says how the server was stopped.
                Err(_) if input_ended => break,
                Err(_) => {
                    log(Diagnostic::error(
                        "a message to the editor could not be written",
                    ));
                    return Stopped::StreamBroken;
                }
            }
        }
        self.stopped()
    }

    /// Drops all the work in progress. What no worker has begun is not begun.
    fn drop_work(&self) {
        for request in self.in_progress.values() {
            request.dropped.set();
        }
    }

    /// Ends the workers. What they have begun is waited for.
    fn end(self) {
        self.drop_work();
        self.workers.end();
    }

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
            Ok(Incoming::Notice { method, .. }) => {
                // No editor should send one after `shutdown`. If one does, a request from before gets
                // no edits for a text that may be another now.
                if matches!(method.as_str(), DID_OPEN | DID_CHANGE | DID_CLOSE) {
                    self.documents.forget_all();
                }
            }
            Ok(Incoming::Answer { id, error }) => {
                if self.stage == Stage::Running
                    && id == REGISTRATION
                    && let Some(error) = error
                {
                    self.registration_refused(error)?;
                }
            }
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

    fn request(&mut self, id: &RequestId, method: &str, mut params: Params) -> io::Result<()> {
        if self.in_progress.values().any(|request| request.id == *id) {
            return self.refuse(
                Some(id),
                ErrorCodes::InvalidRequest,
                "an earlier request with this id is not answered yet",
            );
        }
        match (self.stage, method) {
            (Stage::Starting, "initialize") => {
                let unit = column_unit(&mut params);
                self.registers_formatting = params
                    .take(&[
                        "capabilities",
                        "textDocument",
                        "formatting",
                        "dynamicRegistration",
                    ])
                    .unwrap_or(false);
                self.documents = Documents::new(unit);
                self.stage = Stage::Running;
                let result = initialize_result(unit, self.registers_formatting);
                self.send(&message::answer(id, &result))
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
                self.send(&message::answer(id, &Value::Null))
            }
            (Stage::Running, FORMATTING) => self.formatting(id, params),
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

    /// Has a worker format a document.
    fn formatting(&mut self, id: &RequestId, mut params: Params) -> io::Result<()> {
        // The options of the request are not read: the settings are in `ferrocup.toml` alone.
        let uri: String = match params.take(&["textDocument", "uri"]) {
            Ok(uri) => uri,
            Err(error) => {
                return self.refuse(Some(id), ErrorCodes::InvalidParams, &error.to_string());
            }
        };
        let snapshot = match self.documents.get(&uri) {
            Ok(document) => document.clone(),
            Err(why) => {
                let why = match why {
                    NotHeld::NotOpen => format!("`{uri}` is not open"),
                    NotHeld::LetGo => format!(
                        "Ferrocup can no longer follow the changes to `{uri}`. Close it and open it again."
                    ),
                };
                return self.refuse(Some(id), LspErrorCodes::RequestFailed, &why);
            }
        };
        let Some(path) = file_path(&uri).and_then(|path| FilePath::new(&path, None).ok()) else {
            return self.refuse(
                Some(id),
                LspErrorCodes::RequestFailed,
                &format!("`{uri}` is no file on this machine, so no settings apply to it"),
            );
        };
        if path.as_path().ends_with(FERROCUP_TOML) {
            return self.send(&message::answer(id, &Value::Array(Vec::new())));
        }
        let task = Task::Format {
            path,
            text: Arc::clone(snapshot.text()),
            unit: self.documents.unit(),
        };
        self.last_number += 1;
        let dropped = Dropped::default();
        let handed_in = self
            .workers
            .hand_in(self.last_number, dropped.clone(), task);
        if handed_in == Err(NoThread) {
            return self.refuse(
                Some(id),
                LspErrorCodes::RequestFailed,
                "the system starts no thread, so nothing was formatted",
            );
        }
        let request = InProgress {
            id: id.clone(),
            uri,
            snapshot,
            dropped,
        };
        self.in_progress.insert(self.last_number, request);
        Ok(())
    }

    /// Answers a request whose work a worker is done with.
    fn finished(&mut self, Finished { number, ended }: Finished) -> io::Result<Next> {
        self.workers.one_finished();
        let Some(request) = self.in_progress.remove(&number) else {
            return Ok(Next::Continue(()));
        };
        let id = &request.id;
        match ended {
            // The edits are places in a text that the editor no longer has.
            _ if !self.documents.is_still(&request.uri, &request.snapshot) => self.refuse(
                Some(id),
                LspErrorCodes::ContentModified,
                "the document was changed before it was formatted",
            )?,
            Ended::Done(Outcome::Formatted { edits, log }) => {
                for entry in log {
                    self.log_as(entry.kind, &entry.text)?;
                }
                self.send(&message::answer(id, &edits))?;
            }
            Ended::Done(Outcome::Failed) | Ended::Panicked | Ended::NotStarted => self.refuse(
                Some(id),
                ErrorCodes::InternalError,
                "Ferrocup failed, and that is a bug in Ferrocup",
            )?,
        }
        Ok(Next::Continue(()))
    }

    /// Registers what the server formats, once, if the editor lets it.
    fn initialized(&mut self) -> io::Result<()> {
        if !std::mem::take(&mut self.registers_formatting) {
            return Ok(());
        }
        // Only a `file` has a path, and the editor hands over each open `ferrocup.toml` too.
        let selector = json!([{ "scheme": "file", "language": "java" }]);
        let registration = json!({
            "id": FORMATTING,
            "method": FORMATTING,
            "registerOptions": { "documentSelector": selector },
        });
        self.send(&message::request(
            REGISTRATION,
            "client/registerCapability",
            &json!({ "registrations": [registration] }),
        ))
    }

    /// Says that the editor refused to register what the server formats.
    fn registration_refused(&mut self, mut error: Params) -> io::Result<()> {
        let why: String = error
            .take(&["message"])
            .unwrap_or_else(|_| "it does not say why".to_owned());
        self.log(&format!(
            "the editor will not ask Ferrocup to format, because it refused the registration: {why}"
        ))
    }

    /// Handles a notice that comes between `initialize` and `shutdown`.
    fn notice(&mut self, method: &str, params: Params) -> io::Result<()> {
        match method {
            "initialized" => self.initialized(),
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
        if self.stage == Stage::ShutDown {
            // No later message is about a document, so there is nothing to say.
            self.documents.forget_all();
        }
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

    /// Writes a warning to the log that the editor keeps for the server.
    fn log(&mut self, text: &str) -> io::Result<()> {
        self.log_as(MessageType::Warning, text)
    }

    /// Writes to the log that the editor keeps for the server.
    fn log_as(&mut self, kind: MessageType, text: &str) -> io::Result<()> {
        self.send(&message::window("window/logMessage", kind, text))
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
        code: impl Into<i32>,
        message: &str,
    ) -> io::Result<()> {
        self.send(&message::error(id, code, message))
    }

    fn send(&mut self, body: &[u8]) -> io::Result<()> {
        write_message(&mut self.output, body)
    }
}

/// The answer to `initialize`, for an editor whose positions count in `unit`. That the server formats
/// is said once: here, or when it registers it.
fn initialize_result(unit: ColumnUnit, registers_formatting: bool) -> InitializeResult {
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
            document_formatting_provider: (!registers_formatting).then(|| true.into()),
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
fn column_unit(params: &mut Params) -> ColumnUnit {
    let offered: Vec<Value> = params
        .take(&["capabilities", "general", "positionEncodings"])
        .unwrap_or_default();
    if offered.iter().any(|unit| unit == "utf-8") {
        ColumnUnit::Utf8
    } else {
        ColumnUnit::Utf16
    }
}

#[cfg(test)]
mod tests;
