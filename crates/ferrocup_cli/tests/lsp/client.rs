//! An editor that starts the built `ferr lsp` and speaks the protocol to it.

use std::io::{BufReader, Read};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use ferrocup_lsp::{read_message, write_message};
use serde_json::{Value, json};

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
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    last_id: u32,
}

impl Client {
    /// Starts a server, and sends it `initialize` with these parameters.
    pub(crate) fn start(params: &Value) -> Self {
        let mut server = command(&[]).spawn().unwrap();
        let input = server.stdin.take().unwrap();
        let output = BufReader::new(server.stdout.take().unwrap());
        let mut client = Self {
            server,
            input,
            output,
            last_id: 0,
        };
        assert!(client.request("initialize", params).0.is_object());
        client.notify("initialized", &json!({}));
        client
    }

    pub(crate) fn notify(&mut self, method: &str, params: &Value) {
        let message = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        write_message(&mut self.input, message.to_string().as_bytes()).unwrap();
    }

    /// Sends a request, and gives the result with the notices that came before it.
    pub(crate) fn request(&mut self, method: &str, params: &Value) -> (Value, Vec<Value>) {
        self.last_id += 1;
        let id = self.last_id;
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        write_message(&mut self.input, message.to_string().as_bytes()).unwrap();
        let mut notices = Vec::new();
        loop {
            let body = read_message(&mut self.output).unwrap().unwrap();
            let mut message: Value = serde_json::from_slice(&body).unwrap();
            if message["id"] == id {
                assert_eq!(message.get("error"), None, "{message}");
                return (message["result"].take(), notices);
            }
            notices.push(message);
        }
    }

    /// Sends `exit` or ends the input, and gives the exit code. The server must write nothing more to
    /// either stream.
    pub(crate) fn stop(mut self, sends_exit: bool) -> i32 {
        if sends_exit {
            self.notify("exit", &Value::Null);
        }
        // With `exit`, the input stays open until the server has ended, as an editor may leave it.
        let input = if sends_exit {
            Some(self.input)
        } else {
            drop(self.input);
            None
        };
        let mut rest = Vec::new();
        self.output.read_to_end(&mut rest).unwrap();
        assert_eq!(rest.escape_ascii().to_string(), "");
        let output = self.server.wait_with_output().unwrap();
        drop(input);
        assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
        output.status.code().unwrap()
    }
}
