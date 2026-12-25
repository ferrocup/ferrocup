//! The loop of the server. One thread reads messages, and the loop handles them in the order they
//! arrived. The loop holds all state, and alone writes.

use std::io::{self, BufReader, Read, Write};
use std::ops::ControlFlow;
use std::sync::mpsc;
use std::thread;

use ferrocup_diagnostics::Diagnostic;
use gen_lsp_types::{
    ErrorCodes, InitializeResult, PositionEncodingKind, ServerCapabilities, ServerInfo,
};
use serde_json::{Value, json};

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
            Ok(Incoming::Request { id, method, params }) => self.request(&id, &method, params)?,
            Ok(Incoming::Notice { method, .. }) if method == "exit" => return Ok(Next::Break(())),
            // The protocol has a notice dropped that the server does not know, and any but `exit`
            // before `initialize` and after `shutdown`.
            Ok(Incoming::Notice { .. } | Incoming::Answer) => {}
            Err(error) => {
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
                self.stage = Stage::Running;
                self.send(&message::answer(id, &initialize(params)))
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

/// The answer to `initialize`.
fn initialize(params: Params) -> InitializeResult {
    InitializeResult {
        capabilities: ServerCapabilities {
            position_encoding: Some(position_encoding(params)),
            experimental: Some(json!({ "protocolVersion": PROTOCOL_VERSION })),
            ..ServerCapabilities::default()
        },
        server_info: Some(ServerInfo {
            name: "ferrocup".to_owned(),
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        }),
    }
}

/// The unit for the `character` of a position: bytes when the editor offers them, and otherwise
/// UTF-16 code units, which every editor supports. An offer that can't be read is no offer.
fn position_encoding(mut params: Params) -> PositionEncodingKind {
    let offered: Vec<Value> = params
        .take(&["capabilities", "general", "positionEncodings"])
        .unwrap_or_default();
    if offered.iter().any(|unit| unit == "utf-8") {
        PositionEncodingKind::UTF8
    } else {
        PositionEncodingKind::UTF16
    }
}
