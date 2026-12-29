//! An editor that starts the built `ferr lsp` and speaks the protocol to it.

use std::fmt::Write as _;
use std::io::BufReader;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

use ferrocup_lsp::{read_message, write_message};
use serde_json::{Value, json};

use crate::editor_model::{EditorModel, Unit};
use crate::project::Project;

/// The first and the last of some lines, counted from 1, as `ferr fmt --lines` takes them.
pub(crate) type Lines = (usize, usize);

/// How long a test waits for the server. It is far more than any answer takes on a slow machine.
const LIMIT: Duration = Duration::from_mins(2);

/// The built `ferr lsp` with these arguments. Its standard streams are pipes.
fn command(arguments: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ferr"));
    command
        .arg("lsp")
        .args(arguments)
        // So that a color that should not be there is seen on every machine.
        .env_remove("NO_COLOR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

/// The exit code of a run that is given these bytes and then the end of its input, and what it wrote
/// to each stream.
pub(crate) fn run(arguments: &[&str], input: &[u8]) -> (i32, Vec<u8>, String) {
    let mut server = command(arguments).spawn().unwrap();
    let mut stdin = server.stdin.take().unwrap();
    // One that refuses its arguments has ended before it reads anything.
    drop(std::io::Write::write_all(&mut stdin, input));
    drop(stdin);
    let output = server.wait_with_output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    (output.status.code().unwrap(), output.stdout, stderr)
}

/// A running server.
pub(crate) struct Client {
    server: Child,
    /// It is there until the end of the input.
    input: Option<ChildStdin>,
    /// What a thread read of its output, so that a test can stop waiting for more.
    output: Receiver<Result<Vec<u8>, String>>,
    last_id: u32,
    /// What it counts in.
    unit: Unit,
}

impl Client {
    /// Starts a server, and sends it `initialize` with these parameters.
    pub(crate) fn start(params: &Value) -> Self {
        let mut server = command(&[]).spawn().unwrap();
        let input = server.stdin.take();
        let mut stdout = BufReader::new(server.stdout.take().unwrap());
        let (sender, output) = channel();
        thread::spawn(move || {
            loop {
                let body = match read_message(&mut stdout) {
                    Ok(Some(body)) => Ok(body),
                    Ok(None) => break,
                    Err(error) => Err(format!("{error:?}")),
                };
                if sender.send(body).is_err() {
                    break;
                }
            }
        });
        let mut client = Self {
            server,
            input,
            output,
            last_id: 0,
            unit: Unit::Utf16,
        };
        assert!(client.request("initialize", params).0.is_object());
        client.notify("initialized", &json!({}));
        client
    }

    pub(crate) fn notify(&mut self, method: &str, params: &Value) {
        let message = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        self.write(&message);
    }

    fn write(&mut self, message: &Value) {
        let input = self.input.as_mut().unwrap();
        write_message(input, message.to_string().as_bytes()).unwrap();
    }

    /// Sends a request, and gives the result with the notices that came before it.
    pub(crate) fn request(&mut self, method: &str, params: &Value) -> (Value, Vec<Value>) {
        self.last_id += 1;
        let id = self.last_id;
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.write(&message);
        let mut notices = Vec::new();
        loop {
            let body = self.next(LIMIT).unwrap();
            let mut message: Value = serde_json::from_slice(&body).unwrap();
            if message["id"] == id {
                assert_eq!(message.get("error"), None, "{message}");
                return (message["result"].take(), notices);
            }
            notices.push(message);
        }
    }

    /// The next body that the server writes, or `None` once its output has ended. The server is stopped
    /// when it takes longer than `limit`.
    pub(crate) fn next(&mut self, limit: Duration) -> Option<Vec<u8>> {
        match self.output.recv_timeout(limit) {
            Ok(body) => Some(body.unwrap()),
            Err(RecvTimeoutError::Disconnected) => None,
            Err(RecvTimeoutError::Timeout) => {
                self.server.kill().unwrap();
                panic!("the server wrote nothing for {limit:?}");
            }
        }
    }

    /// Sends `exit` or ends the input, and gives the exit code. The server must write nothing more to
    /// either stream.
    pub(crate) fn stop(mut self, sends_exit: bool) -> i32 {
        if sends_exit {
            self.notify("exit", &Value::Null);
        }
        // With `exit`, the input stays open until the server has ended, as an editor may leave it.
        let input = self.input.take_if(|_| sends_exit);
        self.input = None;
        assert_eq!(self.next(LIMIT), None);
        let output = self.server.wait_with_output().unwrap();
        drop(input);
        assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
        output.status.code().unwrap()
    }
}

impl Client {
    /// Starts a server for an editor that counts in this unit.
    pub(crate) fn start_with_unit(unit: Unit) -> Self {
        let offered = match unit {
            Unit::Bytes => "utf-8",
            Unit::Utf16 => "utf-16",
        };
        let encodings = json!({ "general": { "positionEncodings": [offered] } });
        let mut client = Self::start(&json!({ "capabilities": encodings }));
        client.unit = unit;
        client
    }

    /// The text that an editor has after it opened `text` as the file at `path` of the project and
    /// made the edits for it, or for some of its lines, or `None` when there are none.
    pub(crate) fn formatted(
        &mut self,
        project: &Project,
        path: &str,
        text: &str,
        lines: Option<Lines>,
    ) -> Option<String> {
        let uri = address(&project.folder.join(path));
        let document = json!({ "uri": uri, "languageId": "java", "version": 1, "text": text });
        self.notify("textDocument/didOpen", &json!({ "textDocument": document }));
        let mut params = json!({ "textDocument": { "uri": uri }, "options": {} });
        let method = if let Some((first, last)) = lines {
            // A column past the end of a line is that end, before the line ending.
            params["range"] = json!({
                "start": { "line": first - 1, "character": 0 },
                "end": { "line": last - 1, "character": i32::MAX },
            });
            "textDocument/rangeFormatting"
        } else {
            "textDocument/formatting"
        };
        let (edits, _) = self.request(method, &params);
        self.notify(
            "textDocument/didClose",
            &json!({ "textDocument": { "uri": uri } }),
        );
        let number = |value: &Value| u32::try_from(value.as_u64().unwrap()).unwrap();
        let position = |value: &Value| (number(&value["line"]), number(&value["character"]));
        let edits: Vec<_> = edits
            .as_array()
            .unwrap()
            .iter()
            .map(|edit| {
                let text = edit["newText"].as_str().unwrap().to_owned();
                (
                    position(&edit["range"]["start"]),
                    position(&edit["range"]["end"]),
                    text,
                )
            })
            .collect();
        if edits.is_empty() {
            return None;
        }
        let mut model = EditorModel::new(text, self.unit);
        assert!(model.apply(&edits), "{path}: {edits:?}");
        Some(model.text())
    }
}

/// The address of a file, as an editor writes it.
fn address(path: &Path) -> String {
    let path = path.to_str().unwrap().replace('\\', "/");
    // A path of Windows starts with the letter of a drive.
    let mut uri = if path.starts_with('/') {
        "file://"
    } else {
        "file:///"
    }
    .to_owned();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(byte.into());
        } else {
            write!(uri, "%{byte:02X}").unwrap();
        }
    }
    uri
}
