//! The benchmarks of the language server, each through a running one: `serve`, its one entry point, in
//! this process and with streams in memory.
//!
//! Before the clock the server is started, the documents are opened, and each exchange is checked against
//! the engine. An exchange is timed from the first byte of its first message to the last byte of its
//! answer. After the last sample the server is stopped, and must say that a shutdown came first.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::io::{self, BufReader, Read, Write};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::{env, process, thread};

use ferrocup_config::{FERROCUP_VERSION, Settings};
use ferrocup_engine::{FileResult, Part, format};
use ferrocup_lsp::{Stopped, read_message, serve, write_message};
use ferrocup_text::{Offset, SourceText, TextRange};

use crate::corpus::Project;
use crate::harness::{Benchmark, Prepared, Work};
use crate::record::Fingerprint;
use crate::shapes::{Shape, Size, source};
use crate::stages::VERSION;

/// The id of every request. Only one is in progress at a time.
const ID: &str = "bench";

/// How many folders `unit-deep` is below the `ferrocup.toml`.
const DEEP: usize = 16;

/// The version of the first change. It has as many digits as every later one, so each is written into the
/// place of the one before.
const FIRST_CHANGE: i32 = 1_000_000_000;

/// What the server counts in a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Utf8,
    Utf16,
}

impl Unit {
    fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "utf-8",
            Self::Utf16 => "utf-16",
        }
    }
}

/// The answer that a request must get. Any other stops the benchmark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Awaited {
    Result,
    /// The error for a method that the server does not know.
    UnknownMethod,
}

/// What is sent and answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Format(Unit),
    /// The range is one method.
    Range,
    /// A character is typed and taken out again.
    Change,
    /// A document is opened.
    Open,
    Ping,
}

#[derive(Clone)]
enum Input {
    Shape(Shape, Size),
    Project(Project),
    /// One unit of [`Shape::Members`], this many folders below the `ferrocup.toml`.
    Unit(usize),
    None,
}

pub(crate) fn benchmarks(sizes: &[Size], projects: &[Project]) -> Vec<Benchmark> {
    let mut benchmarks = Vec::new();
    let mut add = |kind: Kind, input: Input| {
        benchmarks.push(Benchmark {
            name: format!("{}/{}", kind.name(), input.name()),
            prepare: Box::new(move || prepare(kind, &input)),
        });
    };
    for size in sizes {
        for shape in [Shape::Members, Shape::Comments, Shape::NonAscii] {
            add(Kind::Format(Unit::Utf16), Input::Shape(shape, *size));
        }
        add(
            Kind::Format(Unit::Utf8),
            Input::Shape(Shape::NonAscii, *size),
        );
        for kind in [Kind::Range, Kind::Change, Kind::Open] {
            add(kind, Input::Shape(Shape::Members, *size));
        }
    }
    for project in projects {
        add(Kind::Format(Unit::Utf16), Input::Project(project.clone()));
    }
    for depth in [1, DEEP] {
        add(Kind::Format(Unit::Utf16), Input::Unit(depth));
    }
    add(Kind::Open, Input::Unit(1));
    add(Kind::Ping, Input::None);
    benchmarks
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Format(Unit::Utf16) => "lsp-format",
            Self::Format(Unit::Utf8) => "lsp-format-utf-8",
            Self::Range => "lsp-range",
            Self::Change => "lsp-change",
            Self::Open => "lsp-open",
            Self::Ping => "lsp-ping",
        }
    }

    fn unit(self) -> Unit {
        match self {
            Self::Format(unit) => unit,
            _ => Unit::Utf16,
        }
    }
}

impl Input {
    fn name(&self) -> String {
        match self {
            Self::Shape(shape, size) => shape.input_name(*size),
            Self::Project(project) => format!("corpus-{}", project.name),
            Self::Unit(DEEP) => "unit-deep".into(),
            Self::Unit(_) => "unit".into(),
            Self::None => "none".into(),
        }
    }

    /// The texts, and how many files are no text that Ferrocup reads.
    fn texts(&self) -> Result<(Vec<Arc<SourceText>>, u64), String> {
        Ok(match self {
            Self::Shape(shape, size) => (vec![source(shape.build(*size)?)?], 0),
            Self::Unit(_) => (vec![source(Shape::Members.build(Size::Unit)?)?], 0),
            Self::Project(project) => {
                let files = project.read()?;
                (files.texts, files.refused)
            }
            Self::None => (Vec::new(), 0),
        })
    }

    /// The folder of the documents, from the one with the `ferrocup.toml`. It ends with a slash.
    fn folder(&self) -> String {
        match self {
            Self::Unit(depth) => "folder/".repeat(*depth),
            _ => String::new(),
        }
    }
}

fn prepare(kind: Kind, input: &Input) -> Result<Prepared, String> {
    let (texts, refused) = input.texts()?;
    let folder = Folder::new()?;
    let below = input.folder();
    if matches!(input, Input::Unit(DEEP)) {
        folder.ignore_in_each(&below)?;
    }
    let settings = settings()?;
    let mut session = Session::start(kind.unit())?;
    let mut exchanges = Vec::new();
    // For each exchange, how many edits its answer holds, where it is an answer with edits.
    let mut expected = Vec::new();
    let mut reported = 0;
    for (number, text) in texts.iter().enumerate() {
        let uri = folder.uri(&format!("{below}Document{number}.java"))?;
        let open = Message::new(did_open(&uri, text.as_str()));
        session.send(&open)?;
        let part = match kind {
            Kind::Format(_) => {
                exchanges.push(Exchange::request(formatting(&uri)));
                Part::WholeFile
            }
            Kind::Range => {
                let method = middle_method(text.as_str())?;
                exchanges.push(Exchange::request(range_formatting(&uri, method.lines)));
                Part::Range(method.range)
            }
            Kind::Change => {
                let method = middle_method(text.as_str())?;
                let [typed, taken_out] = typing(&uri, method.name)?;
                exchanges.push(Exchange::notices(vec![typed, taken_out]));
                continue;
            }
            Kind::Open => {
                exchanges.push(Exchange::notices(vec![open]));
                continue;
            }
            Kind::Ping => continue,
        };
        let edits = edits_of(text, &settings, part)?;
        if edits.unwrap_or_default() == 0 && !matches!(input, Input::Project(_)) {
            return Err("the engine has no edits for the input".into());
        }
        reported += u64::from(edits.is_none());
        expected.push(edits.unwrap_or_default());
    }
    if kind == Kind::Ping {
        exchanges.push(Exchange::notices(Vec::new()));
    }
    let mut work = Running {
        session,
        exchanges,
        version: FIRST_CHANGE,
        folder,
    };
    let (answer_bytes, edits) = work.check(&expected)?;
    let mut counts = vec![
        ("sent-bytes", work.sent_bytes()?),
        ("answer-bytes", answer_bytes),
        ("edits", edits),
    ];
    for (name, count) in [("reported-files", reported), ("refused-files", refused)] {
        if count > 0 {
            counts.push((name, count));
        }
    }
    Ok(Prepared {
        input: Fingerprint::of(texts.iter().map(|text| text.as_str())),
        counts,
        work: Box::new(work),
    })
}

/// The settings that the `ferrocup.toml` of the folder gives.
fn settings() -> Result<Settings, String> {
    let file = ferrocup_config::read(&*source(configuration())?);
    let settings = file.settings().cloned();
    settings.ok_or_else(|| "the `ferrocup.toml` of the benchmark has a mistake".into())
}

/// The `ferrocup.toml`: the two keys that a project must have, and nothing else.
fn configuration() -> String {
    format!("java-version = {VERSION}\nferrocup-version = \"{FERROCUP_VERSION}\"\n")
}

/// How many edits the server is to send for a text, or `None` when the engine leaves it as it is.
fn edits_of(
    text: &Arc<SourceText>,
    settings: &Settings,
    part: Part,
) -> Result<Option<u64>, String> {
    match format(Ok(text), settings, part) {
        FileResult::Formatted { edits } => {
            // The server makes one edit of those that touch.
            let next = edits.iter().skip(1);
            let touch = edits.iter().zip(next);
            let touch = touch.filter(|(edit, next)| edit.range().end() == next.range().start());
            Ok(Some((edits.len() - touch.count()) as u64))
        }
        FileResult::Reported(_) => Ok(None),
        FileResult::Skipped(_) => Err("the engine skips a file of the input".into()),
        FileResult::Failed(failure) => Err(failure.to_string()),
    }
}

/// A place: the line and the column, each counted from 0.
type Place = (usize, usize);

/// A method in the middle of a text of [`Shape::Members`].
#[derive(Debug, PartialEq, Eq)]
struct Method {
    range: TextRange,
    /// The places where the range starts and ends.
    lines: Range<Place>,
    /// Where its name starts.
    name: Place,
}

/// The first method of a kind that starts after the middle, or the last where none does. The text is
/// ASCII, so a column is the same in both units.
fn middle_method(text: &str) -> Result<Method, String> {
    const BEFORE_NAME: &str = "    synchronized int ";
    const LAST_LINE: &str = "    }";
    let find = || {
        let middle = text.len() / 2;
        let after = text.get(middle..)?.find(BEFORE_NAME);
        let start = after.map_or_else(|| text.rfind(BEFORE_NAME), |after| Some(middle + after))?;
        let length = text.get(start..)?.find("\n    }\n")? + 1 + LAST_LINE.len();
        let line = text.get(..start)?.matches('\n').count();
        let lines = text.get(start..start + length)?.matches('\n').count();
        let range = TextRange::new(
            Offset::from_usize(start)?,
            Offset::from_usize(start + length)?,
        )?;
        Some(Method {
            range,
            lines: (line, 0)..(line + lines, LAST_LINE.len()),
            name: (line, BEFORE_NAME.len()),
        })
    };
    find().ok_or_else(|| "the input has no method in its middle".into())
}

/// The body of a message to the server.
struct Message {
    body: Vec<u8>,
    /// Where the version of a change is.
    version: Option<Range<usize>>,
}

impl Message {
    fn new(body: Vec<u8>) -> Self {
        Self {
            body,
            version: None,
        }
    }

    /// Writes a version into its place.
    fn set_version(&mut self, version: i32) -> Result<(), String> {
        let place = self.version.clone();
        let mut place = place.and_then(|place| self.body.get_mut(place));
        let place = place
            .as_mut()
            .ok_or("a change has no place for a version")?;
        if place.len() != FIRST_CHANGE.to_string().len() {
            return Err("the place for a version has another length".into());
        }
        write!(place, "{version}").map_err(|error| error.to_string())
    }
}

/// Text as a JSON string (RFC 8259, section 7).
fn json(text: &str) -> String {
    let mut json = String::with_capacity(text.len() + 2);
    json.push('"');
    for letter in text.chars() {
        match letter {
            '"' => json.push_str(r#"\""#),
            '\\' => json.push_str(r"\\"),
            '\n' => json.push_str(r"\n"),
            '\0'..='\x1f' => {
                json.push('\\');
                _ = write!(json, "u{:04x}", u32::from(letter));
            }
            _ => json.push(letter),
        }
    }
    json.push('"');
    json
}

fn request(method: &str, params: &str) -> Vec<u8> {
    format!(r#"{{"jsonrpc":"2.0","id":"{ID}","method":"{method}","params":{params}}}"#).into_bytes()
}

fn notice(method: &str, params: &str) -> Vec<u8> {
    format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#).into_bytes()
}

pub(crate) fn initialize(unit: Unit) -> Vec<u8> {
    let unit = unit.name();
    let general = format!(r#"{{"positionEncodings":["{unit}"]}}"#);
    let params =
        format!(r#"{{"processId":null,"rootUri":null,"capabilities":{{"general":{general}}}}}"#);
    request("initialize", &params)
}

pub(crate) fn shutdown() -> Vec<u8> {
    request("shutdown", "null")
}

pub(crate) fn exit() -> Vec<u8> {
    notice("exit", "null")
}

/// A request whose method the server does not know. Its answer comes after every message before it was
/// handled.
fn ping() -> Vec<u8> {
    request("ferrocup/ping", "null")
}

fn did_open(uri: &str, text: &str) -> Vec<u8> {
    let (uri, text) = (json(uri), json(text));
    let document = format!(r#"{{"uri":{uri},"languageId":"java","version":1,"text":{text}}}"#);
    notice(
        "textDocument/didOpen",
        &format!(r#"{{"textDocument":{document}}}"#),
    )
}

const OPTIONS: &str = r#"{"tabSize":4,"insertSpaces":true}"#;

fn formatting(uri: &str) -> Vec<u8> {
    let uri = json(uri);
    let params = format!(r#"{{"textDocument":{{"uri":{uri}}},"options":{OPTIONS}}}"#);
    request("textDocument/formatting", &params)
}

fn range_formatting(uri: &str, range: Range<Place>) -> Vec<u8> {
    let (uri, range) = (json(uri), json_range(range));
    let params =
        format!(r#"{{"textDocument":{{"uri":{uri}}},"range":{range},"options":{OPTIONS}}}"#);
    request("textDocument/rangeFormatting", &params)
}

fn json_range(range: Range<Place>) -> String {
    let place = |(line, column): Place| format!(r#"{{"line":{line},"character":{column}}}"#);
    let (start, end) = (place(range.start), place(range.end));
    format!(r#"{{"start":{start},"end":{end}}}"#)
}

/// A character that is typed at a place, and that is taken out again.
fn typing(uri: &str, place: Place) -> Result<[Message; 2], String> {
    let (line, column) = place;
    let typed = did_change(uri, place..place, "x")?;
    Ok([typed, did_change(uri, place..(line, column + 1), "")?])
}

fn did_change(uri: &str, range: Range<Place>, text: &str) -> Result<Message, String> {
    // The version comes first, so that nothing before its place changes.
    let before = r#"{"textDocument":{"version":"#;
    let version = FIRST_CHANGE.to_string();
    let (uri, range, text) = (json(uri), json_range(range), json(text));
    let changes = format!(r#"[{{"range":{range},"text":{text}}}]"#);
    let after = format!(r#","uri":{uri}}},"contentChanges":{changes}}}"#);
    let body = notice(
        "textDocument/didChange",
        &format!("{before}{version}{after}"),
    );
    // Two brackets end the message: one of its own and one that `after` has.
    let end = body.len().checked_sub(after.len() + 1);
    let start = end.and_then(|end| end.checked_sub(version.len()));
    let place = start.zip(end).map(|(start, end)| start..end);
    let place = place.ok_or("a change is shorter than its parts")?;
    Ok(Message {
        body,
        version: Some(place),
    })
}

/// Messages of which the last is a request, and the answer to that one.
struct Exchange {
    messages: Vec<Message>,
    awaited: Awaited,
    /// The length of the answer that was checked. Every later one has it too.
    answer_length: Option<usize>,
}

impl Exchange {
    fn request(body: Vec<u8>) -> Self {
        Self {
            messages: vec![Message::new(body)],
            awaited: Awaited::Result,
            answer_length: None,
        }
    }

    /// Notices have no answer, so a request that is not known follows them.
    fn notices(mut messages: Vec<Message>) -> Self {
        messages.push(Message::new(ping()));
        Self {
            messages,
            awaited: Awaited::UnknownMethod,
            answer_length: None,
        }
    }
}

/// The exchanges of one iteration, with the server that they are had with.
struct Running {
    // The server stops before its folder goes.
    session: Session,
    exchanges: Vec<Exchange>,
    /// The version of the next change.
    version: i32,
    folder: Folder,
}

impl Running {
    /// Has every exchange, in turn, and hands on the body of each answer.
    fn run(&mut self, mut with: impl FnMut(Vec<u8>)) -> Result<(), String> {
        for exchange in &mut self.exchanges {
            for message in &mut exchange.messages {
                if message.version.is_some() {
                    message.set_version(self.version)?;
                    let next = self.version.checked_add(1);
                    self.version = next.ok_or("there is no version left for a change")?;
                }
                self.session.send(message)?;
            }
            let answer = self.session.answer(exchange.awaited)?;
            if *exchange.answer_length.get_or_insert(answer.len()) != answer.len() {
                return Err("an answer has another length than the first one".into());
            }
            with(answer);
        }
        Ok(())
    }

    /// Has every exchange once, and checks the number of edits in each answer that has some. Gives the
    /// bytes of the answers and the number of all the edits.
    fn check(&mut self, expected: &[u64]) -> Result<(u64, u64), String> {
        let (mut bytes, mut edits) = (0, Vec::new());
        let has_edits = !expected.is_empty();
        self.run(|answer| {
            bytes += answer.len() as u64;
            if has_edits {
                edits.push(count_edits(&answer));
            }
        })?;
        if edits != expected {
            return Err("the server does not send the edits that the engine gives".into());
        }
        Ok((bytes, edits.iter().sum()))
    }

    /// The bytes of the bodies that are sent, without the address of the folder in each. That one has
    /// another length on another machine and in another process.
    fn sent_bytes(&self) -> Result<u64, String> {
        let folder = self.folder.uri("")?;
        let messages = self.exchanges.iter().flat_map(|it| &it.messages);
        let bytes = messages.map(|message| length_without(&message.body, folder.as_bytes()) as u64);
        Ok(bytes.sum())
    }
}

/// The length of a body without each place where it has `part`.
fn length_without(body: &[u8], part: &[u8]) -> usize {
    let places = body.windows(part.len()).filter(|at| *at == part).count();
    body.len() - places * part.len()
}

/// How many edits the body of an answer holds.
fn count_edits(answer: &[u8]) -> u64 {
    // A quote inside a string is escaped, so no text of an edit holds the name of the field.
    let name = br#""newText":"#;
    answer.windows(name.len()).filter(|at| at == name).count() as u64
}

impl Work for Running {
    #[expect(
        clippy::panic,
        reason = "a server that no longer does the work would be fast and wrong, so it stops here"
    )]
    fn iterate(&mut self) {
        if let Err(error) = self.run(|answer| drop(std::hint::black_box(answer))) {
            panic!("the language server: {error}");
        }
    }

    fn close(mut self: Box<Self>) -> Result<(), String> {
        self.session.stop()?;
        self.folder.remove()
    }
}

/// Whether a message of the server is the awaited answer. It is not when it is a notice, which is no
/// mistake.
///
/// # Errors
///
/// When it is another answer, or a message for the person at the editor. The server sends one of those
/// only when it lets a document go or when a worker fails.
pub(crate) fn is_answer(body: &[u8], awaited: Awaited) -> Result<bool, String> {
    // The server writes the fields of a message in the order of their names. What is written in another
    // way is taken for a mistake, so nothing is passed over.
    let result = format!(r#"{{"id":"{ID}","jsonrpc":"2.0","result":"#);
    let is = |start: &str| body.starts_with(start.as_bytes());
    let is_awaited = match awaited {
        Awaited::Result => is(&result),
        // JSON-RPC 2.0, section 5.1: the method does not exist.
        Awaited::UnknownMethod => is(r#"{"error":{"code":-32601,"#),
    };
    if is_awaited {
        return Ok(true);
    }
    let is_notice = is(r#"{"jsonrpc":"2.0","method":"#);
    if is_notice && !is(r#"{"jsonrpc":"2.0","method":"window/showMessage""#) {
        return Ok(false);
    }
    let start: String = String::from_utf8_lossy(body).chars().take(300).collect();
    Err(format!("the server sent {start}"))
}

/// A running server, and the streams to it and from it.
struct Session {
    input: Pipe,
    output: BufReader<Pipe>,
    /// The thread of the server. It gives how the server stopped, and what it said outside the protocol.
    server: Option<thread::JoinHandle<(Stopped, Vec<String>)>>,
}

impl Session {
    /// Starts a server and has the opening exchange with it.
    fn start(unit: Unit) -> Result<Self, String> {
        let (input, output) = (Pipe::default(), Pipe::default());
        let (from_editor, to_editor) = (input.clone(), Ended(output.clone()));
        let server = thread::Builder::new().spawn(move || {
            let mut said = Vec::new();
            let stopped = serve(
                from_editor,
                to_editor,
                |_, diagnostic| said.push(diagnostic.message().to_owned()),
                || None,
            );
            (stopped, said)
        });
        let mut session = Self {
            input,
            output: BufReader::new(output),
            server: Some(server.map_err(|error| format!("cannot start a thread: {error}"))?),
        };
        session.send(&Message::new(initialize(unit)))?;
        let answer = session.answer(Awaited::Result)?;
        let chosen = format!(r#""positionEncoding":"{}""#, unit.name());
        if !String::from_utf8_lossy(&answer).contains(&chosen) {
            return Err(format!("the server does not count in {}", unit.name()));
        }
        session.send(&Message::new(notice("initialized", "{}")))?;
        Ok(session)
    }

    fn send(&mut self, message: &Message) -> Result<(), String> {
        write_message(&mut self.input, &message.body).map_err(|error| error.to_string())
    }

    /// Waits for the answer to the last request, and gives its body.
    fn answer(&mut self, awaited: Awaited) -> Result<Vec<u8>, String> {
        loop {
            let body = read_message(&mut self.output).map_err(|error| error.to_string())?;
            let body = body.ok_or("the server ended before it answered")?;
            if is_answer(&body, awaited)? {
                return Ok(body);
            }
        }
    }

    /// Stops the server as an editor does, and checks that it says so.
    fn stop(&mut self) -> Result<(), String> {
        self.send(&Message::new(shutdown()))?;
        self.answer(Awaited::Result)?;
        self.send(&Message::new(exit()))?;
        match self.end() {
            Some((Stopped::AfterShutdown, said)) if said.is_empty() => Ok(()),
            Some((stopped, said)) => Err(format!("the server stopped: {stopped:?}, {said:?}")),
            None => Err("the server stopped with a panic".into()),
        }
    }

    /// Ends the input and waits for the server.
    fn end(&mut self) -> Option<(Stopped, Vec<String>)> {
        self.input.end();
        self.server.take()?.join().ok()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // A server that was stopped is gone already.
        _ = self.end();
    }
}

/// A stream of bytes in memory. A copy is the same stream. Reading waits for more until it is ended.
#[derive(Clone, Default)]
struct Pipe(Arc<(Mutex<Held>, Condvar)>);

/// What was written to a [`Pipe`] and not read yet.
#[derive(Default)]
struct Held {
    bytes: VecDeque<u8>,
    is_ended: bool,
}

impl Pipe {
    fn held(&self) -> MutexGuard<'_, Held> {
        // Nothing that is done under the lock can leave it half done.
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// No more is written. What was written can still be read.
    fn end(&self) {
        self.held().is_ended = true;
        self.0.1.notify_all();
    }
}

impl Read for Pipe {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut held = self.held();
        while held.bytes.is_empty() && !held.is_ended {
            held = self.0.1.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
        held.bytes.read(buffer)
    }
}

impl Write for Pipe {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.held().bytes.extend(bytes);
        self.0.1.notify_all();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The side of the server, which ends the stream when it goes.
struct Ended(Pipe);

impl Write for Ended {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Drop for Ended {
    fn drop(&mut self) {
        self.0.end();
    }
}

/// A folder of the system's temporary folder with a `ferrocup.toml`. It is gone when this is dropped, so
/// also when a benchmark stops with an error. A program that is interrupted leaves it.
struct Folder {
    path: PathBuf,
}

#[expect(
    clippy::disallowed_methods,
    reason = "the server reads the settings from the disk"
)]
impl Folder {
    fn new() -> Result<Self, String> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("ferrocup-lsp-{}-{number}", process::id()));
        // One that is there already is somebody else's.
        std::fs::create_dir(&path)
            .map_err(|error| format!("cannot make {}: {error}", path.display()))?;
        let folder = Self { path };
        // No `.gitignore` file above this folder then counts.
        folder.write(".git", "")?;
        folder.write("ferrocup.toml", &configuration())?;
        Ok(folder)
    }

    fn write(&self, name: &str, text: &str) -> Result<(), String> {
        let path = self.path.join(name);
        std::fs::write(&path, text)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))
    }

    /// Makes these folders, one below the other, with a `.gitignore` file in each that ignores nothing
    /// that is there.
    fn ignore_in_each(&self, folders: &str) -> Result<(), String> {
        std::fs::create_dir_all(self.path.join(folders))
            .map_err(|error| format!("cannot make {folders}: {error}"))?;
        for (end, _) in folders.match_indices('/') {
            let folder = folders.get(..end).unwrap_or_default();
            self.write(&format!("{folder}/.gitignore"), "*.class\n")?;
        }
        Ok(())
    }

    /// The address of a file in the folder. Nothing needs to be there.
    fn uri(&self, name: &str) -> Result<String, String> {
        let folder = self
            .path
            .to_str()
            .ok_or("the temporary folder is no text")?;
        // Only Windows has a backslash between two folders.
        let folder = if cfg!(windows) {
            format!("/{}", folder.replace('\\', "/"))
        } else {
            folder.to_owned()
        };
        let mut uri = "file://".to_owned();
        for byte in format!("{folder}/{name}").bytes() {
            if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
                uri.push(byte.into());
            } else {
                _ = write!(uri, "%{byte:02X}");
            }
        }
        Ok(uri)
    }

    fn remove(&self) -> Result<(), String> {
        std::fs::remove_dir_all(&self.path)
            .map_err(|error| format!("cannot remove {}: {error}", self.path.display()))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // It is gone already when the benchmark was closed.
        _ = self.remove();
    }
}

/// None of these starts a benchmark. The ones that start a server have one short exchange with it.
#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "a test looks whether the folder is there"
)]
mod tests {
    use super::*;

    const JAVA: &str = "class A{}\n";

    #[test]
    fn an_answer_is_the_awaited_one_or_stops_the_benchmark() {
        let result = br#"{"id":"bench","jsonrpc":"2.0","result":[]}"#;
        let unknown = br#"{"error":{"code":-32601,"message":"no"},"id":"bench","jsonrpc":"2.0"}"#;
        let failed = br#"{"error":{"code":-32603,"message":"no"},"id":"bench","jsonrpc":"2.0"}"#;
        let log = br#"{"jsonrpc":"2.0","method":"window/logMessage","params":{}}"#;
        let shown = br#"{"jsonrpc":"2.0","method":"window/showMessage","params":{}}"#;
        assert_eq!(is_answer(result, Awaited::Result), Ok(true));
        assert_eq!(is_answer(unknown, Awaited::UnknownMethod), Ok(true));
        is_answer(unknown, Awaited::Result).unwrap_err();
        is_answer(result, Awaited::UnknownMethod).unwrap_err();
        for awaited in [Awaited::Result, Awaited::UnknownMethod] {
            assert_eq!(is_answer(log, awaited), Ok(false));
            for wrong in [&failed[..], shown, b"{}", b""] {
                is_answer(wrong, awaited).unwrap_err();
            }
        }
    }

    #[test]
    fn a_text_is_written_as_json() {
        let backslash = char::from(0x5c);
        let expected =
            format!("\"a{backslash}\"b{backslash}{backslash}{backslash}n{backslash}u0009é\"");
        assert_eq!(json("a\"b\\\n\té"), expected);
    }

    #[test]
    fn an_edit_is_counted_by_its_field_and_not_by_its_text() {
        let text = json(r#""newText":"#);
        let answer = format!(r#"[{{"newText":{text}}},{{"newText":""}}]"#);
        assert_eq!(count_edits(answer.as_bytes()), 2);
        assert_eq!(count_edits(b"[]"), 0);
    }

    #[test]
    fn the_folder_is_not_counted_in_what_is_sent() {
        let lengths = ["file:///a/", "file:///longer/"].map(|folder| {
            let body = formatting(&format!("{folder}A.java"));
            length_without(&body, folder.as_bytes())
        });
        assert_eq!(lengths[0], lengths[1]);
        assert_eq!(length_without(b"abcab", b"ab"), 1);
    }

    #[test]
    fn a_change_carries_the_version_that_it_is_given() {
        let mut change = did_change("file:///A.java", (1, 2)..(1, 3), "x").unwrap();
        let before = String::from_utf8(change.body.clone()).unwrap();
        change.set_version(FIRST_CHANGE + 7).unwrap();
        let after = String::from_utf8(change.body).unwrap();
        assert_eq!(after, before.replace("1000000000", "1000000007"));
        assert_ne!(after, before);
        Message::new(ping()).set_version(FIRST_CHANGE).unwrap_err();
    }

    #[test]
    fn the_method_in_the_middle_is_whole() {
        for size in [Size::Unit, Size::Small] {
            let text = Shape::Members.build(size).unwrap();
            let method = middle_method(&text).unwrap();
            let written = text.get(method.range.to_usize()).unwrap();
            assert!(written.starts_with("    synchronized int add"));
            assert!(written.ends_with("\n    }"));
            assert_eq!(written.matches("synchronized").count(), 1);
            let lines: Vec<_> = text.split('\n').collect();
            let ((first, 0), (last, 5)) = (method.lines.start, method.lines.end) else {
                panic!("{:?}", method.lines);
            };
            assert_eq!(lines[first..=last].join("\n"), written);
            let (line, column) = method.name;
            assert!(lines[line].get(column..).unwrap().starts_with("add"));
        }
        middle_method(JAVA).unwrap_err();
    }

    #[test]
    fn the_folder_is_gone_after_a_run_and_after_one_that_stopped() {
        let folder = Folder::new().unwrap();
        let path = folder.path.clone();
        folder.ignore_in_each("a/b/").unwrap();
        for name in [".git", "ferrocup.toml", "a/.gitignore", "a/b/.gitignore"] {
            assert!(path.join(name).is_file(), "{name}");
        }
        folder.remove().unwrap();
        assert!(!path.exists());
        drop(folder);

        let folder = Folder::new().unwrap();
        let path = folder.path.clone();
        let stopped = std::panic::catch_unwind(move || {
            let _folder = folder;
            std::panic::resume_unwind(Box::new(()));
        });
        assert!(stopped.is_err());
        assert!(!path.exists());
    }

    #[test]
    fn the_settings_of_the_folder_have_no_mistake() {
        assert_eq!(*settings().unwrap().java_version().value(), VERSION);
    }

    #[test]
    fn a_session_answers_and_ends_after_a_shutdown() {
        for unit in [Unit::Utf8, Unit::Utf16] {
            let folder = Folder::new().unwrap();
            let mut session = Session::start(unit).unwrap();
            let uri = folder.uri("A.java").unwrap();
            session.send(&Message::new(did_open(&uri, JAVA))).unwrap();
            session.send(&Message::new(formatting(&uri))).unwrap();
            let answer = session.answer(Awaited::Result).unwrap();
            let text = source(JAVA.to_owned()).unwrap();
            let edits = edits_of(&text, &settings().unwrap(), Part::WholeFile);
            assert_eq!(edits, Ok(Some(count_edits(&answer))));
            assert_ne!(count_edits(&answer), 0);
            session.stop().unwrap();
        }
    }

    #[test]
    fn a_session_that_is_dropped_ends_its_server() {
        let session = Session::start(Unit::Utf16).unwrap();
        // The thread of the server holds it too, until it ends.
        let input = Arc::downgrade(&session.output.get_ref().0);
        drop(session);
        assert_eq!(input.strong_count(), 0);
    }

    #[test]
    fn a_document_that_was_let_go_stops_the_exchange() {
        let folder = Folder::new().unwrap();
        let mut session = Session::start(Unit::Utf16).unwrap();
        let uri = folder.uri("A.java").unwrap();
        session.send(&Message::new(did_open(&uri, JAVA))).unwrap();
        // The second change has the version of the first.
        let [typed, _] = typing(&uri, (0, 6)).unwrap();
        session.send(&typed).unwrap();
        session.send(&typed).unwrap();
        session.send(&Message::new(ping())).unwrap();
        let error = session.answer(Awaited::UnknownMethod).unwrap_err();
        assert!(error.contains("window/showMessage"), "{error}");
    }
}
