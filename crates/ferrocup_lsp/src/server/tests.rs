//! Sessions in which the test says when a worker is done, and what it gives. Nothing here waits for a
//! time: each step waits for the one before it. Only a server that never takes a step is waited for
//! up to a limit, and the test then fails.

use std::io::{self, Read, Write};
use std::num::NonZeroUsize;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ferrocup_diagnostics::Subject;
use gen_lsp_types::{Diagnostic, Position, Range, TextEdit};
use serde_json::{Value, json};

use super::{Event, NotAWholeNumber, Server, Stopped, number_of_workers, serve_with};
use crate::framing::{read_message, write_message};
use crate::message::Params;
use crate::work::{Outcome, Task};
use crate::workers::{Dropped, Ended, Finished, PanicReport, Workers};

/// How long a test waits for what the server must send or do. Only a server that is wrong takes so
/// long, and a test that waited for ever would not say which one it is.
const LIMIT: Duration = Duration::from_secs(60);

/// What the server's threads hand to the test, each waited for up to the limit.
struct Awaited<T>(Receiver<T>);

impl<T> Awaited<T> {
    fn recv(&self) -> Result<T, RecvTimeoutError> {
        self.0.recv_timeout(LIMIT)
    }
}

const URI: &str = "file:///C:/A.java";
const CONFIGURATION: &str = "file:///C:/ferrocup.toml";

/// The bytes that the test sends, as they come. They end when the test drops the other end.
struct Input {
    bytes: Receiver<Vec<u8>>,
    rest: Vec<u8>,
}

impl Read for Input {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while self.rest.is_empty() {
            match self.bytes.recv() {
                Ok(bytes) => self.rest = bytes,
                Err(_) => return Ok(0),
            }
        }
        let count = self.rest.as_slice().read(buffer)?;
        self.rest.drain(..count);
        Ok(count)
    }
}

/// Hands each message to the test when it is flushed.
struct Output {
    messages: Sender<Value>,
    written: Vec<u8>,
}

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.written.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let body = read_message(&mut &self.written[..]).unwrap().unwrap();
        self.written.clear();
        // An editor that is gone reads nothing.
        self.messages
            .send(serde_json::from_slice(&body).unwrap())
            .map_err(|_| io::ErrorKind::BrokenPipe.into())
    }
}

/// An editor with a server of its own, whose workers do what the test says.
struct Editor {
    input: Sender<Vec<u8>>,
    messages: Awaited<Value>,
    /// The text of each piece of work, when a worker begins it.
    begun: Awaited<String>,
    /// What the workers give, one for each piece of work, in the order that they ask.
    results: Sender<Outcome>,
    /// How the server stopped, and what it said outside the protocol, once it has stopped.
    server: Awaited<(Stopped, Vec<String>)>,
}

impl Editor {
    /// Starts a server with this many workers, and opens a document with the text `1`.
    fn new(workers: usize) -> Self {
        // The number that the system would give is not the one asked for.
        Self::start(workers + 1, &json!({ "workers": workers }))
    }

    /// Starts a server that has this many workers unless `options` say another number.
    fn start(system: usize, options: &Value) -> Self {
        let (input, bytes) = mpsc::channel();
        let (to_test, messages) = mpsc::channel();
        let (to_begun, begun) = mpsc::channel();
        let (results, wanted) = mpsc::channel();
        let wanted = Arc::new(Mutex::new(wanted));
        let work = move |task: Task| {
            let (Task::Format { text, .. } | Task::FindProblems { text, .. }) = task;
            to_begun.send(text.as_str().to_owned()).unwrap();
            wanted.lock().unwrap().recv().unwrap()
        };
        let (to_stopped, server) = mpsc::channel();
        thread::spawn(move || {
            let mut said = Vec::new();
            let input = Input {
                bytes,
                rest: Vec::new(),
            };
            let output = Output {
                messages: to_test,
                written: Vec::new(),
            };
            let log = |_: Subject<'_>, diagnostic: ferrocup_diagnostics::Diagnostic| {
                said.push(diagnostic.message().to_owned());
            };
            let workers = NonZeroUsize::new(system).unwrap();
            let take_panic = || {
                let place = thread::current().name().unwrap().to_owned();
                let message = Some("no result".to_owned());
                Some(PanicReport { place, message })
            };
            let stopped = serve_with(input, output, log, take_panic, workers, work);
            // A test that failed waits for nothing.
            let _ = to_stopped.send((stopped, said));
        });
        let editor = Self {
            input,
            messages: Awaited(messages),
            begun: Awaited(begun),
            results,
            server: Awaited(server),
        };
        let params = json!({ "initializationOptions": options });
        editor.send(&json!({ "id": 0, "method": "initialize", "params": params }));
        assert_eq!(editor.receive()["id"], 0);
        editor.open(1, "1");
        editor
    }

    fn send(&self, message: &Value) {
        let mut frame = Vec::new();
        write_message(&mut frame, message.to_string().as_bytes()).unwrap();
        self.input.send(frame).unwrap();
    }

    fn receive(&self) -> Value {
        self.messages.recv().unwrap()
    }

    fn open(&self, version: i32, text: &str) {
        self.open_at(URI, version, text);
    }

    fn open_at(&self, uri: &str, version: i32, text: &str) {
        let document = json!({ "uri": uri, "version": version, "text": text });
        self.send(
            &json!({ "method": "textDocument/didOpen", "params": { "textDocument": document } }),
        );
    }

    fn change(&self, version: i32, text: &str) {
        self.change_at(URI, version, text);
    }

    fn change_at(&self, uri: &str, version: i32, text: &str) {
        self.send(&json!({
            "method": "textDocument/didChange",
            "params": {
                "textDocument": { "uri": uri, "version": version },
                "contentChanges": [{ "text": text }],
            },
        }));
    }

    fn close(&self) {
        self.close_at(URI);
    }

    fn close_at(&self, uri: &str) {
        let document = json!({ "uri": uri });
        self.send(
            &json!({ "method": "textDocument/didClose", "params": { "textDocument": document } }),
        );
    }

    fn format(&self, id: i32) {
        self.format_at(URI, id);
    }

    fn format_at(&self, uri: &str, id: i32) {
        self.send(&json!({
            "id": id,
            "method": "textDocument/formatting",
            "params": { "textDocument": { "uri": uri } },
        }));
    }

    fn cancel(&self, id: &Value) {
        self.send(&json!({ "method": "$/cancelRequest", "params": { "id": id } }));
    }

    /// Waits until the server has handled every message sent so far, and gives what it sent for them.
    fn catch_up(&self) -> Vec<Value> {
        self.send(&json!({ "id": "caught up", "method": "unknown" }));
        let messages = std::iter::repeat_with(|| self.receive());
        messages
            .take_while(|message| message["id"] != "caught up")
            .collect()
    }

    /// Ends the input, and gives how the server stopped, what it sent until then, and what it said
    /// outside the protocol.
    fn end(self) -> (Stopped, Vec<Value>, Vec<String>) {
        drop(self.input);
        let (stopped, said) = self.server.recv().unwrap();
        (stopped, self.messages.0.iter().collect(), said)
    }
}

/// A result that is told from others by its new text.
fn edits(new: &str) -> Outcome {
    let start = Range::new(Position::new(0, 0), Position::new(0, 0));
    Outcome::Formatted {
        edits: vec![TextEdit::new(start, new.to_owned())],
        log: Vec::new(),
    }
}

#[track_caller]
fn assert_edits(answer: &Value, id: i32, new: &str) {
    assert_eq!(answer["id"], id, "{answer}");
    assert_eq!(answer["result"][0]["newText"], new, "{answer}");
}

#[track_caller]
fn assert_error(answer: &Value, id: i32, code: i32) {
    assert_eq!(answer["id"], id, "{answer}");
    assert_eq!(answer["error"]["code"], code, "{answer}");
}

const CONTENT_MODIFIED: i32 = -32801;
const REQUEST_CANCELLED: i32 = -32800;
const INVALID_REQUEST: i32 = -32600;
const INTERNAL_ERROR: i32 = -32603;

#[test]
fn the_server_answers_other_messages_while_a_worker_is_busy() {
    let editor = Editor::new(1);
    editor.format(1);
    assert_eq!(editor.begun.recv().unwrap(), "1");
    assert_eq!(editor.catch_up(), Vec::<Value>::new());
    // Its id is taken until it is answered.
    editor.format(1);
    assert_error(&editor.receive(), 1, INVALID_REQUEST);
    editor.results.send(edits("a")).unwrap();
    assert_edits(&editor.receive(), 1, "a");
    editor.format(1);
    editor.results.send(edits("b")).unwrap();
    assert_edits(&editor.receive(), 1, "b");
    assert_eq!(editor.end(), (Stopped::WithoutShutdown, vec![], vec![]));
}

#[test]
fn as_many_requests_are_worked_on_at_once_as_there_are_workers() {
    let editor = Editor::new(2);
    for id in 1..=3 {
        editor.format(id);
    }
    // Both workers are at work before either is done.
    editor.begun.recv().unwrap();
    editor.begun.recv().unwrap();
    for _ in 1..=3 {
        editor.results.send(edits("a")).unwrap();
    }
    let mut ids = [(); 3].map(|()| editor.receive()["id"].as_i64().unwrap());
    ids.sort_unstable();
    assert_eq!(ids, [1, 2, 3]);
}

#[test]
fn a_request_is_answered_at_once_when_its_text_changes_or_goes() {
    let overtake: [fn(&Editor); 4] = [
        |editor| editor.change(2, "2"),
        Editor::close,
        // The version is the same, and the text is not.
        |editor| editor.open(1, "2"),
        // Nobody can say what this changed, so the document is let go.
        |editor| editor.send(&json!([])),
    ];
    for overtake in overtake {
        let editor = Editor::new(1);
        // A worker has the first, and none has begun the second.
        editor.format(1);
        editor.format(2);
        assert_eq!(editor.begun.recv().unwrap(), "1");
        overtake(&editor);
        let messages = editor.catch_up();
        assert_error(&messages[0], 1, CONTENT_MODIFIED);
        assert_error(&messages[1], 2, CONTENT_MODIFIED);
        // What else it says is about the document.
        let has_id = |message: &&Value| message.get("id").is_some_and(Value::is_i64);
        assert_eq!(messages.iter().filter(has_id).count(), 2);
        // The late result of the first is for nobody, and the second is never begun.
        editor.results.send(edits("a")).unwrap();
        editor.open_at("file:///C:/B.java", 1, "b");
        editor.format_at("file:///C:/B.java", 1);
        assert_eq!(editor.begun.recv().unwrap(), "b");
        editor.results.send(edits("b")).unwrap();
        assert_edits(&editor.receive(), 1, "b");
        assert_eq!(editor.end(), (Stopped::WithoutShutdown, vec![], vec![]));
    }
}

#[test]
fn a_change_to_one_document_leaves_the_work_on_another() {
    let editor = Editor::new(1);
    editor.open_at(CONFIGURATION, 1, "c");
    assert_eq!(editor.begun.recv().unwrap(), "c");
    editor.format(1);
    editor.change_at(CONFIGURATION, 2, "d");
    assert_eq!(editor.catch_up(), Vec::<Value>::new());
    editor.results.send(problems("of c")).unwrap();
    editor.results.send(edits("a")).unwrap();
    assert_edits(&editor.receive(), 1, "a");
    editor.results.send(problems("of d")).unwrap();
    assert_problems(&editor.receive(), Some(2), Some("of d"));
}

#[test]
fn a_request_that_the_editor_cancels_is_answered_at_once() {
    let editor = Editor::new(1);
    editor.format(1);
    editor.begun.recv().unwrap();
    editor.format(2);
    // An id is a number or a string, and `1` is not `"1"`. None of these names a request.
    for id in [json!("1"), json!("2"), json!(7), json!(1.5), json!(null)] {
        editor.cancel(&id);
    }
    assert_eq!(editor.catch_up(), Vec::<Value>::new());
    editor.cancel(&json!(1));
    assert_error(&editor.receive(), 1, REQUEST_CANCELLED);
    // The id is free again, and the late result of the first request is not taken for this one's.
    editor.format(1);
    editor.results.send(edits("late")).unwrap();
    editor.results.send(edits("a")).unwrap();
    editor.results.send(edits("b")).unwrap();
    assert_edits(&editor.receive(), 2, "a");
    assert_edits(&editor.receive(), 1, "b");
    // Nothing is in progress now, so none of these names a request.
    for id in [json!(1), json!(7), json!("1"), json!(null)] {
        editor.cancel(&id);
    }
    editor.send(&json!({ "method": "$/cancelRequest" }));
    assert_eq!(editor.end(), (Stopped::WithoutShutdown, vec![], vec![]));
}

/// A failure as the log has it, without the line that says where to report it.
#[track_caller]
fn assert_logged_failure(message: &Value, words: &str) {
    assert_eq!(message["method"], "window/logMessage");
    assert_eq!(message["params"]["type"], 1);
    let text = message["params"]["message"].as_str().unwrap();
    let (failure, help) = text.rsplit_once('\n').unwrap();
    assert_eq!(failure, words);
    assert!(help.contains("/issues"), "{help}");
}

#[test]
fn work_that_panics_or_fails_is_reported_and_the_server_stays_up() {
    let mut editor = Editor::new(1);
    editor.format(1);
    editor
        .results
        .send(Outcome::Failed("it broke".to_owned()))
        .unwrap();
    let bug = "error: Ferrocup failed, and that is a bug in Ferrocup\n  = note:";
    assert_logged_failure(&editor.receive(), &format!("{URI}: {bug} it broke"));
    // The first is shown too.
    let shown = editor.receive();
    assert_eq!(shown["method"], "window/showMessage");
    assert_eq!(shown["params"]["type"], 1);
    assert_error(&editor.receive(), 1, INTERNAL_ERROR);
    // Without a result to give, the work of the test panics. The report is asked for on its thread.
    editor.results = mpsc::channel().0;
    let panicked = "panicked at ferrocup-lsp-worker-1: no result";
    editor.format(2);
    assert_logged_failure(&editor.receive(), &format!("{URI}: {bug} {panicked}"));
    assert_error(&editor.receive(), 2, INTERNAL_ERROR);
    editor.open_at(CONFIGURATION, 1, "a");
    let logged = editor.receive();
    assert_logged_failure(&logged, &format!("{CONFIGURATION}: {bug} {panicked}"));
    assert_problems(&editor.receive(), Some(1), None);
    editor.catch_up();
    assert_eq!(editor.end(), (Stopped::WithoutShutdown, vec![], vec![]));
}

#[test]
fn a_failure_is_reported_when_nobody_waits_for_the_result() {
    let editor = Editor::new(1);
    editor.format(1);
    editor.begun.recv().unwrap();
    editor.cancel(&json!(1));
    assert_error(&editor.receive(), 1, REQUEST_CANCELLED);
    editor
        .results
        .send(Outcome::Failed("it broke".to_owned()))
        .unwrap();
    let bug = "error: Ferrocup failed, and that is a bug in Ferrocup\n  = note: it broke";
    assert_logged_failure(&editor.receive(), &format!("{URI}: {bug}"));
}

#[test]
fn a_failure_that_the_editor_cannot_be_told_of_is_said_outside_the_protocol() {
    // The first comes after `exit`, the second when the editor reads no more, and the third is what
    // shows that it reads no more.
    for (first, takes) in [
        (json!({ "method": "exit" }), usize::MAX),
        (json!({ "id": 9, "method": "unknown" }), 1),
        (json!({ "method": "$/unknown" }), 1),
    ] {
        let (sender, events) = mpsc::channel();
        let workers = Workers::new(NonZeroUsize::MIN, |_| edits("b"), || None, drop);
        let mut server = Server::new(Leaves(takes), workers);
        for event in two_requests() {
            sender.send(event).unwrap();
        }
        sender
            .send(Event::Message(first.to_string().into_bytes()))
            .unwrap();
        let ended = Ended::Done(Outcome::Failed("it broke".to_owned()));
        sender
            .send(Event::Finished(Finished {
                number: 1,
                uri: URI.to_owned(),
                ended,
            }))
            .unwrap();
        server.run(&events, &mut |_, _| {});
        let failures = server.end(&events);
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].0, URI);
        assert_eq!(failures[0].1.notes()[0].text(), "it broke");
    }
}

#[test]
fn what_was_asked_for_is_answered_when_the_input_ends() {
    for shuts_down in [false, true] {
        let editor = Editor::new(1);
        editor.format(1);
        editor.format(2);
        editor.begun.recv().unwrap();
        if shuts_down {
            editor.send(&json!({ "id": 3, "method": "shutdown" }));
            assert_eq!(editor.receive()["id"], 3);
        }
        editor.results.send(edits("a")).unwrap();
        editor.results.send(edits("b")).unwrap();
        let (stopped, answers, _) = editor.end();
        assert_eq!(stopped == Stopped::AfterShutdown, shuts_down);
        assert_eq!(answers.len(), 2);
        assert_edits(&answers[0], 1, "a");
        assert_edits(&answers[1], 2, "b");
    }
}

#[test]
fn an_answer_that_is_ready_after_the_end_of_the_input_is_sent() {
    let (sender, events) = mpsc::channel();
    // What the workers give is not used: the test sends the results itself.
    let workers = Workers::new(NonZeroUsize::MIN, |_| edits("b"), || None, drop);
    let mut output = Vec::new();
    let mut server = Server::new(&mut output, workers);
    for event in two_requests() {
        sender.send(event).unwrap();
    }
    sender.send(Event::Ended).unwrap();
    sender.send(Event::ReaderGone).unwrap();
    for number in [2, 1] {
        let ended = Ended::Done(edits("a"));
        sender
            .send(Event::Finished(Finished {
                number,
                uri: URI.to_owned(),
                ended,
            }))
            .unwrap();
    }
    let stopped = server.run(&events, &mut |_, diagnostic| panic!("{diagnostic:?}"));
    assert_eq!(server.end(&events), []);
    assert_eq!(stopped, Stopped::WithoutShutdown);
    let mut output = &output[..];
    let mut answers = Vec::new();
    while let Some(body) = read_message(&mut output).unwrap() {
        answers.push(serde_json::from_slice::<Value>(&body).unwrap());
    }
    assert_eq!(answers.len(), 3);
    assert_edits(&answers[1], 2, "a");
    assert_edits(&answers[2], 1, "a");
}

#[test]
fn a_document_that_changes_after_a_shutdown_gets_no_edits() {
    let editor = Editor::new(1);
    editor.format(1);
    editor.begun.recv().unwrap();
    editor.send(&json!({ "id": 2, "method": "shutdown" }));
    assert_eq!(editor.receive()["id"], 2);
    // No editor should send this now, and nothing is said about it.
    editor.change(2, "2");
    assert_error(&editor.receive(), 1, CONTENT_MODIFIED);
    editor.results.send(edits("a")).unwrap();
    assert_eq!(editor.end(), (Stopped::AfterShutdown, vec![], vec![]));
}

/// A result that is told from others by its message.
fn problems(message: &str) -> Outcome {
    let start = Range::default();
    let message = message.to_owned().into();
    Outcome::Problems(vec![Diagnostic::new(
        start, None, None, None, None, message, None, None, None,
    )])
}

/// Checks that a message gives the problems of the `ferrocup.toml`: the one with these words, or none.
#[track_caller]
fn assert_problems(message: &Value, version: Option<i32>, words: Option<&str>) {
    assert_eq!(message["method"], "textDocument/publishDiagnostics");
    let params = &message["params"];
    assert_eq!(params["uri"], CONFIGURATION);
    assert_eq!(params.get("version"), version.map(Value::from).as_ref());
    let shown = params["diagnostics"].as_array().unwrap();
    let shown: Vec<_> = shown.iter().map(|problem| &problem["message"]).collect();
    assert_eq!(shown, words.as_slice());
}

#[test]
fn problems_are_shown_for_the_newest_text_alone() {
    let editor = Editor::new(1);
    editor.open_at(CONFIGURATION, 1, "a");
    assert_eq!(editor.begun.recv().unwrap(), "a");
    // A worker is busy with the first, so nobody begins the second before the third is there.
    editor.change_at(CONFIGURATION, 2, "b");
    editor.change_at(CONFIGURATION, 3, "c");
    editor.catch_up();
    editor.results.send(problems("of a")).unwrap();
    assert_eq!(editor.begun.recv().unwrap(), "c");
    editor.results.send(problems("of c")).unwrap();
    assert_problems(&editor.receive(), Some(3), Some("of c"));
    // What was shown is for another text, so it goes when the work on the new one fails.
    editor.change_at(CONFIGURATION, 4, "d");
    editor
        .results
        .send(Outcome::Failed("it broke".to_owned()))
        .unwrap();
    assert_eq!(editor.receive()["method"], "window/logMessage");
    assert_eq!(editor.receive()["method"], "window/showMessage");
    assert_problems(&editor.receive(), Some(4), None);
}

#[test]
fn problems_found_after_a_close_or_a_shutdown_are_not_shown() {
    let editor = Editor::new(1);
    editor.open_at(CONFIGURATION, 1, "a");
    editor.begun.recv().unwrap();
    editor.close_at(CONFIGURATION);
    assert_problems(&editor.receive(), None, None);
    editor.open_at(CONFIGURATION, 1, "a");
    editor.catch_up();
    editor.results.send(problems("of a")).unwrap();
    editor.begun.recv().unwrap();
    editor.send(&json!({ "id": 1, "method": "shutdown" }));
    assert_eq!(editor.receive()["id"], 1);
    editor.results.send(problems("of a")).unwrap();
    assert_eq!(editor.end(), (Stopped::AfterShutdown, vec![], vec![]));
}

/// An editor that takes this many messages, and then is gone.
struct Leaves(usize);

impl Write for Leaves {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.0 == 0 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0 -= 1;
        Ok(())
    }
}

/// The bodies of a session that opens a document and asks for its format twice.
fn two_requests() -> Vec<Event> {
    let document = json!({ "uri": URI, "version": 1, "text": "1" });
    let format = |id| {
        json!({
            "id": id,
            "method": "textDocument/formatting",
            "params": { "textDocument": { "uri": URI } },
        })
    };
    [
        json!({ "id": 0, "method": "initialize" }),
        json!({ "method": "textDocument/didOpen", "params": { "textDocument": document } }),
        format(1),
        format(2),
    ]
    .map(|body| Event::Message(body.to_string().into_bytes()))
    .into()
}

#[test]
fn exit_waits_for_the_work_that_has_started_and_begins_and_writes_nothing_more() {
    let (to_begun, begun) = mpsc::channel();
    let (release, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    let work = move |_| {
        to_begun.send(()).unwrap();
        wait.lock().unwrap().recv().unwrap();
        edits("a")
    };
    let (finish, finished) = mpsc::channel();
    let workers = Workers::new(
        NonZeroUsize::MIN,
        work,
        || None,
        move |it| finish.send(it).unwrap(),
    );
    let (sender, events) = mpsc::channel();
    let mut output = Vec::new();
    let mut server = Server::new(&mut output, workers);
    for event in two_requests() {
        sender.send(event).unwrap();
    }
    let exit = json!({ "method": "exit" }).to_string().into_bytes();
    sender.send(Event::Message(exit)).unwrap();
    let stopped = server.run(&events, &mut |_, diagnostic| panic!("{diagnostic:?}"));
    assert_eq!(stopped, Stopped::WithoutShutdown);
    begun.recv().unwrap();
    let dropped: Vec<Dropped> = server
        .in_progress
        .values()
        .map(|work| work.dropped.clone())
        .collect();
    assert_eq!(dropped.len(), 2);
    let unreported = thread::scope(|scope| {
        // The first goes on only once the end has dropped the second, so nothing lets that one go on.
        // An end that never drops it is waited for up to the limit. The second is then begun, and fails.
        scope.spawn(move || {
            let limit = Instant::now() + LIMIT;
            while !dropped.iter().all(Dropped::is_set) && Instant::now() < limit {
                thread::yield_now();
            }
            release.send(()).unwrap();
        });
        server.end(&events)
    });
    assert_eq!(unreported, []);
    assert!(begun.recv().is_err());
    let ended: Vec<_> = finished.iter().map(|it| it.ended).collect();
    assert!(matches!(ended[..], [Ended::Done(_), Ended::NotStarted]));
    let mut output = &output[..];
    assert!(read_message(&mut output).unwrap().is_some());
    assert_eq!(read_message(&mut output), Ok(None));
}

#[test]
fn an_editor_that_is_gone_at_the_end_does_not_change_how_the_server_stopped() {
    for input_ends_first in [true, false] {
        let (sender, events) = mpsc::channel();
        // What the workers give is not used: the test sends the result itself.
        let workers = Workers::new(NonZeroUsize::MIN, |_| edits("a"), || None, drop);
        let mut server = Server::new(Leaves(1), workers);
        for event in two_requests() {
            sender.send(event).unwrap();
        }
        let finished = Event::Finished(Finished {
            number: 1,
            uri: URI.to_owned(),
            ended: Ended::Done(edits("a")),
        });
        let mut last = vec![finished, Event::Ended];
        if input_ends_first {
            last.reverse();
        }
        for event in last {
            sender.send(event).unwrap();
        }
        let mut said = 0;
        let stopped = server.run(&events, &mut |_, _| said += 1);
        assert_eq!(server.end(&events), []);
        let expected = if input_ends_first {
            (Stopped::WithoutShutdown, 0)
        } else {
            (Stopped::StreamBroken, 1)
        };
        assert_eq!((stopped, said), expected);
    }
}

#[test]
fn a_failure_said_outside_the_protocol_names_the_document() {
    let mut input = Vec::new();
    for event in two_requests() {
        if let Event::Message(body) = event {
            write_message(&mut input, &body).unwrap();
        }
    }
    let mut about = Vec::new();
    // The first answer is written, and the report of the failure can't be.
    serve_with(
        io::Cursor::new(input),
        Leaves(1),
        |subject, diagnostic| {
            if let Subject::File { path } = subject {
                about.push((path.to_owned(), diagnostic.notes()[0].text().to_owned()));
            }
        },
        || None,
        NonZeroUsize::MIN,
        |_| Outcome::Failed("it broke".to_owned()),
    );
    // The second request may have begun before the server ended, and then it failed too.
    assert!(matches!(about.len(), 1 | 2), "{about:?}");
    let failure = (URI.to_owned(), "it broke".to_owned());
    assert!(about.iter().all(|it| *it == failure), "{about:?}");
}

#[test]
fn a_reader_that_panics_ends_the_server() {
    struct Panics;

    impl Read for Panics {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            panic!("the test asked for it")
        }
    }

    let stopped = serve_with(
        Panics,
        io::sink(),
        |_, diagnostic| panic!("{diagnostic:?}"),
        || None,
        NonZeroUsize::MIN,
        |_| edits("a"),
    );
    assert_eq!(stopped, Stopped::StreamBroken);
}

#[test]
fn the_number_of_workers_is_a_whole_number_and_0_is_none() {
    let number = |params: Value| {
        let number = number_of_workers(&mut Params::new(params));
        number.map(|number| number.map(NonZeroUsize::get))
    };
    let workers = |value: Value| number(json!({ "initializationOptions": { "workers": value } }));
    for params in [
        json!(null),
        json!({}),
        json!({ "initializationOptions": null }),
        json!({ "initializationOptions": "workers" }),
        json!({ "initializationOptions": { "other": 1 } }),
    ] {
        assert_eq!(number(params), Ok(None));
    }
    assert_eq!(workers(json!(0)), Ok(None));
    assert_eq!(workers(json!(-0.0)), Ok(None));
    assert_eq!(workers(json!(1)), Ok(Some(1)));
    assert_eq!(workers(json!(100_000)), Ok(Some(100_000)));
    // JSON has one kind of number, so this is `3`.
    assert_eq!(workers(json!(3.0)), Ok(Some(3)));
    assert_eq!(workers(json!(1e30)), Ok(Some(usize::MAX)));
    for value in [
        json!(-1),
        json!(1.5),
        json!("1"),
        json!(null),
        json!(true),
        json!([1]),
    ] {
        assert_eq!(workers(value), Err(NotAWholeNumber));
    }
}

#[test]
fn a_number_left_to_the_system_is_the_systems() {
    for options in [json!({ "workers": 0 }), json!(null)] {
        let editor = Editor::start(2, &options);
        editor.format(1);
        editor.format(2);
        // Both are at work before either is done.
        editor.begun.recv().unwrap();
        editor.begun.recv().unwrap();
        editor.results.send(edits("a")).unwrap();
        editor.results.send(edits("a")).unwrap();
    }
}
