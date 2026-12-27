//! The loop of the server. One thread reads messages, and the loop handles them in the order they
//! arrived. The loop holds all state, and alone writes. What would hold it up is done by workers, whose
//! results come to the loop as messages do.

use std::collections::BTreeMap;
use std::io::{self, BufReader, Read, Write};
use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::sync::{Arc, mpsc};
use std::thread;

use ferrocup_diagnostics::{Diagnostic, Subject, to_text};
use ferrocup_engine::Part;
use ferrocup_text::ColumnUnit;
use ferrocup_workspace::{FERROCUP_TOML, FilePath, available_threads};
use gen_lsp_types::{
    Diagnostic as ProtocolDiagnostic, ErrorCodes, InitializeResult, LspErrorCodes, MessageType,
    PositionEncodingKind, Range, ServerCapabilities, ServerInfo, TextDocumentSync,
    TextDocumentSyncKind, TextDocumentSyncOptions,
};
use serde_json::{Number, Value, json};

use crate::address::file_path;
use crate::documents::{Change, Document, Documents, Doubt, NotHeld};
use crate::framing::{FrameError, read_message, write_message};
use crate::message::{self, Incoming, MessageError, Params, RequestId};
use crate::work::{self, Outcome, Task};
use crate::workers::{Dropped, Ended, Finished, NoThread, PanicReport, Workers};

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
const RANGE_FORMATTING: &str = "textDocument/rangeFormatting";
const CANCEL: &str = "$/cancelRequest";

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
/// A panic of a thread that formats does not end the server. The thread catches it, and then calls
/// `take_panic`, which gives the report of the last panic on the thread it is called on. The server
/// reports it to the editor.
///
/// The input is read on a thread of its own. That thread is not waited for, because a read cannot
/// be interrupted: when `exit` stops the server, it may be waiting for more input still. Every other
/// thread has ended when this returns.
pub fn serve(
    input: impl Read + Send + 'static,
    output: impl Write,
    log: impl FnMut(Subject<'_>, Diagnostic),
    take_panic: impl Fn() -> Option<PanicReport> + Send + Sync + 'static,
) -> Stopped {
    let most = available_threads();
    serve_with(input, output, log, take_panic, most, work::run)
}

/// Runs the server with up to `most` workers, and `work` as what each does.
fn serve_with(
    input: impl Read + Send + 'static,
    output: impl Write,
    mut log: impl FnMut(Subject<'_>, Diagnostic),
    take_panic: impl Fn() -> Option<PanicReport> + Send + Sync + 'static,
    most: NonZeroUsize,
    work: impl Fn(Task) -> Outcome + Send + Sync + 'static,
) -> Stopped {
    let (sender, events) = mpsc::channel();
    let reader = thread::Builder::new().name("ferrocup-lsp-reader".to_owned());
    let to_loop = Reader(sender.clone());
    if reader.spawn(move || read_all(input, &to_loop)).is_err() {
        log(
            Subject::Nothing,
            Diagnostic::error("the thread that reads the editor's messages could not be started"),
        );
        return Stopped::StreamBroken;
    }
    let workers = Workers::new(most, work, take_panic, move |finished| {
        // When the loop is gone, nobody waits for it.
        let _ = sender.send(Event::Finished(finished));
    });
    let mut server = Server::new(output, workers);
    let stopped = server.run(&events, &mut log);
    for (uri, failure) in server.end(&events) {
        log(Subject::File { path: &uri }, failure);
    }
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
    /// The work that is not done, each piece by its number.
    in_progress: BTreeMap<u64, InProgress>,
    /// Whether the editor was asked to show that Ferrocup failed.
    has_shown_failure: bool,
    /// The failures of Ferrocup's own that the editor was not told of, each with the address of its
    /// document.
    unreported: Vec<(String, Diagnostic)>,
}

/// A piece of work about one document.
struct InProgress {
    purpose: Purpose,
    uri: String,
    /// The document that the work reads.
    snapshot: Document,
    dropped: Dropped,
}

/// What the result of a piece of work is for.
enum Purpose {
    /// The answer to a request to format the document.
    Answer(RequestId),
    /// The problems of the document, which is a `ferrocup.toml`.
    Problems,
}

impl InProgress {
    fn is_for(&self, id: &RequestId) -> bool {
        matches!(&self.purpose, Purpose::Answer(request) if request == id)
    }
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
            has_shown_failure: false,
            unreported: Vec::new(),
        }
    }

    /// Handles what comes from the threads, until the server is stopped or a stream breaks.
    fn run(
        &mut self,
        events: &mpsc::Receiver<Event>,
        log: &mut impl FnMut(Subject<'_>, Diagnostic),
    ) -> Stopped {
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
                    log(
                        Subject::Nothing,
                        Diagnostic::error(format!(
                            "the editor's messages can no longer be read: {error}"
                        )),
                    );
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
                    log(
                        Subject::Nothing,
                        Diagnostic::error("a message to the editor could not be written"),
                    );
                    return Stopped::StreamBroken;
                }
            }
        }
        self.stopped()
    }

    /// Drops all the work in progress. What no worker has begun is not begun.
    fn drop_work(&self) {
        for work in self.in_progress.values() {
            work.dropped.set();
        }
    }

    /// Ends the workers. What they have begun is waited for. Gives back the failures of Ferrocup's own
    /// that the editor was not told of, with those of that work.
    fn end(self, events: &mpsc::Receiver<Event>) -> Vec<(String, Diagnostic)> {
        self.drop_work();
        self.workers.end();
        let mut unreported = self.unreported;
        unreported.extend(events.try_iter().filter_map(|event| match event {
            Event::Finished(Finished {
                uri,
                ended: Ended::Done(Outcome::Failed(what)),
                ..
            }) => Some((uri, failure(&what))),
            _ => None,
        }));
        unreported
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
                    self.drop_work_on(None)?;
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
        if self.in_progress.values().any(|work| work.is_for(id)) {
            return self.refuse(
                Some(id),
                ErrorCodes::InvalidRequest,
                "an earlier request with this id is not answered yet",
            );
        }
        match (self.stage, method) {
            (Stage::Starting, "initialize") => {
                match number_of_workers(&mut params) {
                    Ok(Some(most)) => self.workers.set_most(most),
                    // The number is the system's already.
                    Ok(None) => {}
                    Err(NotAWholeNumber) => {
                        return self.refuse(
                            Some(id),
                            ErrorCodes::InvalidParams,
                            "the initialization option `workers` must be a whole number, or `0` for as many as the system can run at once",
                        );
                    }
                }
                let unit = column_unit(&mut params);
                // One request registers both, so an editor that lets just one wait is told now.
                self.registers_formatting = ["formatting", "rangeFormatting"].iter().all(|what| {
                    params
                        .take(&["capabilities", "textDocument", what, "dynamicRegistration"])
                        .unwrap_or(false)
                });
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
            (Stage::Running, FORMATTING) => self.formatting(id, false, params),
            (Stage::Running, RANGE_FORMATTING) => self.formatting(id, true, params),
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

    /// Has a worker format a document, or the range of it that the request has.
    fn formatting(
        &mut self,
        id: &RequestId,
        has_range: bool,
        mut params: Params,
    ) -> io::Result<()> {
        // The options of the request are not read: the settings are in `ferrocup.toml` alone.
        let uri = params.take::<String>(&["textDocument", "uri"]);
        let asked = uri.and_then(|uri| {
            let range = has_range.then(|| params.take::<Range>(&["range"]));
            Ok((uri, range.transpose()?))
        });
        let (uri, range) = match asked {
            Ok(asked) => asked,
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
        let Some(path) = path_of(&uri) else {
            return self.refuse(
                Some(id),
                LspErrorCodes::RequestFailed,
                &format!("`{uri}` is no file on this machine, so no settings apply to it"),
            );
        };
        if is_configuration(&path) {
            return self.send(&message::answer(id, &Value::Array(Vec::new())));
        }
        let unit = self.documents.unit();
        let part = match range.map(|range| snapshot.text().range(range, unit)) {
            None => Part::WholeFile,
            Some(Ok(range)) => Part::Range(range),
            Some(Err(doubt)) => {
                let why = match doubt {
                    Doubt::BackwardRange => "`range` ends before it starts",
                    _ => "`range` starts or ends inside a character",
                };
                return self.refuse(Some(id), ErrorCodes::InvalidParams, why);
            }
        };
        let task = Task::Format {
            path,
            text: Arc::clone(snapshot.text()),
            part,
            unit,
        };
        match self.hand_in(Purpose::Answer(id.clone()), &uri, snapshot, task) {
            Ok(()) => Ok(()),
            Err(NoThread) => self.refuse(
                Some(id),
                LspErrorCodes::RequestFailed,
                "the system starts no thread, so nothing was formatted",
            ),
        }
    }

    /// Hands a piece of work about a document to the workers.
    fn hand_in(
        &mut self,
        purpose: Purpose,
        uri: &str,
        snapshot: Document,
        task: Task,
    ) -> Result<(), NoThread> {
        self.last_number += 1;
        let dropped = Dropped::default();
        self.workers
            .hand_in(self.last_number, uri, dropped.clone(), task)?;
        let work = InProgress {
            purpose,
            uri: uri.to_owned(),
            snapshot,
            dropped,
        };
        self.in_progress.insert(self.last_number, work);
        Ok(())
    }

    /// Drops the work on a document whose text is about to change or go, or on every document. A
    /// request to format it is answered now, because edits for the old text are of no use.
    fn drop_work_on(&mut self, uri: Option<&str>) -> io::Result<()> {
        let is_on_it = |work: &InProgress| uri.is_none_or(|uri| uri == work.uri);
        self.drop_each(
            is_on_it,
            LspErrorCodes::ContentModified,
            "the document was changed before it was formatted",
        )
    }

    /// Drops the work for a request that the editor no longer wants an answer to. A request that is
    /// answered already, or that never came, has none.
    fn cancel(&mut self, mut params: Params) -> io::Result<()> {
        let Ok(id) = params.take::<Value>(&["id"]) else {
            return Ok(());
        };
        self.drop_each(
            |work| matches!(&work.purpose, Purpose::Answer(request) if request.is(&id)),
            LspErrorCodes::RequestCancelled,
            "the request was cancelled",
        )
    }

    /// Drops each piece of work that is `unwanted`, and answers the request that it is for with an
    /// error. Its result, if it still comes, is known by its number and left alone.
    fn drop_each(
        &mut self,
        unwanted: impl Fn(&InProgress) -> bool,
        code: LspErrorCodes,
        why: &str,
    ) -> io::Result<()> {
        let dropped: Vec<_> = self
            .in_progress
            .extract_if(.., |_, work| unwanted(work))
            .collect();
        // They are all dropped before the first write, which may fail.
        for (_, work) in &dropped {
            work.dropped.set();
        }
        for (_, work) in dropped {
            if let Purpose::Answer(id) = &work.purpose {
                self.refuse(Some(id), code, why)?;
            }
        }
        Ok(())
    }

    /// Has a worker look for the problems of a document that was opened or changed, when it is a
    /// `ferrocup.toml`.
    fn find_problems(&mut self, uri: &str) -> io::Result<()> {
        if !names_configuration(uri) {
            return Ok(());
        }
        let Ok(document) = self.documents.get(uri) else {
            return Ok(());
        };
        let snapshot = document.clone();
        let task = Task::FindProblems {
            text: Arc::clone(snapshot.text()),
            unit: self.documents.unit(),
        };
        if self.hand_in(Purpose::Problems, uri, snapshot, task) == Err(NoThread) {
            self.log(&format!(
                "the system starts no thread, so the problems of `{uri}` are not shown"
            ))?;
            self.clear_problems(uri)?;
        }
        Ok(())
    }

    /// Takes back the problems of a document whose text the server no longer has.
    fn clear_problems(&mut self, uri: &str) -> io::Result<()> {
        if !names_configuration(uri) {
            return Ok(());
        }
        self.publish(uri, None, Vec::new())
    }

    /// Has the editor show these problems of a document, and none that it showed before.
    fn publish(
        &mut self,
        uri: &str,
        version: Option<i32>,
        problems: Vec<ProtocolDiagnostic>,
    ) -> io::Result<()> {
        self.send(&message::problems(uri, version, problems))
    }

    /// Hands on what a worker made.
    fn finished(&mut self, Finished { number, uri, ended }: Finished) -> io::Result<Next> {
        self.workers.one_finished();
        let work = self.in_progress.remove(&number);
        if let Ended::Done(Outcome::Failed(what)) = &ended {
            // It is a bug in Ferrocup, whether or not somebody still waits for the result.
            self.report_failure(&uri, what)?;
        }
        if let Some(work) = work {
            // The places in the result are those of the text that the work read. Work on a text that
            // changed was dropped then, so this only guards against a mistake.
            let is_current = self.documents.is_still(&work.uri, &work.snapshot);
            match &work.purpose {
                Purpose::Answer(id) => self.answer_formatting(id, is_current, ended)?,
                Purpose::Problems if is_current && self.stage == Stage::Running => {
                    let problems = match ended {
                        Ended::Done(Outcome::Problems(problems)) => problems,
                        // What was shown is for a text that is gone.
                        _ => Vec::new(),
                    };
                    self.publish(&work.uri, Some(work.snapshot.version()), problems)?;
                }
                Purpose::Problems => {}
            }
        }
        Ok(Next::Continue(()))
    }

    /// Answers a request to format with what a worker made of it.
    fn answer_formatting(
        &mut self,
        id: &RequestId,
        is_current: bool,
        ended: Ended,
    ) -> io::Result<()> {
        if !is_current {
            return self.refuse(
                Some(id),
                LspErrorCodes::ContentModified,
                "the document was changed before it was formatted",
            );
        }
        let Ended::Done(Outcome::Formatted { edits, log }) = ended else {
            return self.refuse(
                Some(id),
                ErrorCodes::InternalError,
                "Ferrocup failed, and that is a bug in Ferrocup",
            );
        };
        for entry in log {
            self.log_as(entry.kind, &entry.text)?;
        }
        self.send(&message::answer(id, &edits))
    }

    /// Reports a failure of Ferrocup's own on a document. The log has each, and the editor is asked to
    /// show the first, because nothing else tells a person to look there.
    fn report_failure(&mut self, uri: &str, what: &str) -> io::Result<()> {
        let failure = failure(what);
        self.unreported.push((uri.to_owned(), failure.clone()));
        let subject = Subject::File { path: uri };
        // Only a diagnostic with a range can't be shown.
        if let Ok(shown) = to_text(subject, &[failure], 0) {
            self.log_as(MessageType::Error, shown.text.trim_end())?;
            self.unreported.pop();
        }
        if std::mem::replace(&mut self.has_shown_failure, true) {
            return Ok(());
        }
        self.send(&message::window(
            "window/showMessage",
            MessageType::Error,
            "Ferrocup failed, and that is a bug in Ferrocup. The log says where to report it.",
        ))
    }

    /// Registers what the server formats, once, if the editor lets it.
    fn initialized(&mut self) -> io::Result<()> {
        if !std::mem::take(&mut self.registers_formatting) {
            return Ok(());
        }
        // Only a `file` has a path, and the editor hands over each open `ferrocup.toml` too.
        let selector = json!([{ "scheme": "file", "language": "java" }]);
        let registrations = [FORMATTING, RANGE_FORMATTING].map(|method| {
            json!({
                "id": method,
                "method": method,
                "registerOptions": { "documentSelector": selector },
            })
        });
        self.send(&message::request(
            REGISTRATION,
            "client/registerCapability",
            &json!({ "registrations": registrations }),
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
            CANCEL => self.cancel(params),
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
        self.drop_work_on(Some(&uri))?;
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
                if self.documents.close(&uri) {
                    self.clear_problems(&uri)?;
                }
                return Ok(());
            }
        };
        match result {
            Ok(()) => self.find_problems(&uri),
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
        ))?;
        self.clear_problems(uri)
    }

    /// Lets every open document go, and says so once for all of them. Gives back whether there was
    /// one: without one, nothing is said.
    fn let_go_of_all(&mut self, reason: &str) -> io::Result<bool> {
        self.drop_work_on(None)?;
        if self.stage == Stage::ShutDown {
            // No later message is about a document, so there is nothing to say.
            self.documents.forget_all();
        }
        let addresses = self.documents.addresses().map(str::to_owned);
        let mut addresses: Vec<_> = addresses.collect();
        addresses.sort_unstable();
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
        for uri in &addresses {
            self.clear_problems(uri)?;
        }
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

/// The report of a failure of Ferrocup's own.
fn failure(what: &str) -> Diagnostic {
    Diagnostic::error("Ferrocup failed, and that is a bug in Ferrocup")
        .with_note(what)
        .with_help(concat!(
            "please report it at ",
            env!("CARGO_PKG_REPOSITORY"),
            "/issues, with this message"
        ))
}

/// The path that an address names, if it names one.
fn path_of(uri: &str) -> Option<FilePath> {
    FilePath::new(&file_path(uri)?, None).ok()
}

/// Whether a path is that of a `ferrocup.toml`. Every other document is taken for a Java file.
fn is_configuration(path: &FilePath) -> bool {
    path.as_path().ends_with(FERROCUP_TOML)
}

fn names_configuration(uri: &str) -> bool {
    path_of(uri).is_some_and(|path| is_configuration(&path))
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
            document_range_formatting_provider: (!registers_formatting).then(|| true.into()),
            experimental: Some(json!({ "protocolVersion": PROTOCOL_VERSION })),
            ..ServerCapabilities::default()
        },
        server_info: Some(ServerInfo {
            name: "ferrocup".to_owned(),
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        }),
    }
}

/// The value of an option is no whole number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NotAWholeNumber;

/// The most workers that the editor asks for, or `None` when it leaves that to the system: it gives
/// no number, or it gives `0`.
fn number_of_workers(params: &mut Params) -> Result<Option<NonZeroUsize>, NotAWholeNumber> {
    let path = ["initializationOptions", "workers"];
    if !params.has(&path) {
        return Ok(None);
    }
    let number: Number = params.take(&path).map_err(|_| NotAWholeNumber)?;
    let written = match number.as_f64() {
        // One that is too large to be held whole is written without an exponent like this.
        Some(0.0) => return Ok(None),
        Some(number) if number.fract() == 0.0 && number > 0.0 => format!("{number:.0}"),
        _ => return Err(NotAWholeNumber),
    };
    // A number too large to be one here is more threads than any system starts.
    Ok(NonZeroUsize::new(written.parse().unwrap_or(usize::MAX)))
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
