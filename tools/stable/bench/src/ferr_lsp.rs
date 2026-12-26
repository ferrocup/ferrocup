//! The benchmark of the built `ferr lsp`: a process, from its start to its answer to `initialize`.
//!
//! What ends the process is outside the clock.
#![expect(
    clippy::disallowed_types,
    reason = "a benchmark starts the built `ferr`"
)]

use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use ferrocup_lsp::{read_message, write_message};

use crate::harness::{Benchmark, Prepared, Work};
use crate::lsp::{Awaited, Unit, exit, initialize, is_answer, shutdown};
use crate::record::Fingerprint;

/// The benchmark of the program `ferr`.
pub fn benchmark(ferr: &Path) -> Benchmark {
    let ferr = ferr.to_owned();
    Benchmark {
        name: "ferr-lsp/none".into(),
        prepare: Box::new(move || prepare(&ferr)),
    }
}

fn prepare(ferr: &Path) -> Result<Prepared, String> {
    let mut work = Start {
        ferr: ferr.to_owned(),
        initialize: initialize(Unit::Utf16),
        started: None,
    };
    work.iterate();
    let answer = work.check_answer()?;
    Ok(Prepared {
        input: Fingerprint::of([]),
        counts: vec![
            ("sent-bytes", work.initialize.len() as u64),
            ("answer-bytes", answer as u64),
        ],
        work: Box::new(work),
    })
}

/// A start of `ferr lsp`.
struct Start {
    ferr: PathBuf,
    /// The first message.
    initialize: Vec<u8>,
    /// The last one that was started, until it is checked.
    started: Option<Result<Started, String>>,
}

/// A process that is running, and the first message that it sent.
struct Started {
    process: Running,
    output: BufReader<std::process::ChildStdout>,
    answer: Vec<u8>,
}

/// A process that does not outlive this.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        // Both do nothing to one that has ended and was waited for.
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

impl Start {
    fn start(&self) -> Result<Started, String> {
        let mut command = Command::new(&self.ferr);
        command.arg("lsp");
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        command.stderr(Stdio::null());
        let process = command.spawn();
        let mut process =
            Running(process.map_err(|error| format!("cannot start `ferr`: {error}"))?);
        let output = process.0.stdout.take().ok_or("`ferr lsp` has no output")?;
        let mut output = BufReader::new(output);
        send(&mut process.0, &self.initialize)?;
        let answer = read_message(&mut output)
            .map_err(|error| error.to_string())?
            .ok_or("`ferr lsp` ended before it answered")?;
        Ok(Started {
            process,
            output,
            answer,
        })
    }

    /// Checks the answer, stops the process, and checks how it ended. Gives the length of the answer.
    fn check_answer(&mut self) -> Result<usize, String> {
        let started = self.started.take().ok_or("`ferr` was not started")?;
        let mut started = started?;
        if !is_answer(&started.answer, Awaited::Result)? {
            return Err("the first message of `ferr lsp` is no answer".into());
        }
        send(&mut started.process.0, &shutdown())?;
        // It answers before it can be told to exit.
        read_message(&mut started.output).map_err(|error| error.to_string())?;
        send(&mut started.process.0, &exit())?;
        let status = started.process.0.wait();
        let status = status.map_err(|error| format!("cannot wait for `ferr lsp`: {error}"))?;
        if !status.success() {
            return Err(format!("`ferr lsp` ended with {status}"));
        }
        Ok(started.answer.len())
    }
}

fn send(process: &mut Child, message: &[u8]) -> Result<(), String> {
    let input = process.stdin.as_mut().ok_or("`ferr lsp` has no input")?;
    write_message(input, message).map_err(|error| format!("cannot write to `ferr lsp`: {error}"))
}

impl Work for Start {
    fn iterate(&mut self) {
        self.started = Some(self.start());
    }

    fn is_a_process(&self) -> bool {
        true
    }

    fn check(&mut self) -> Result<(), String> {
        self.check_answer().map(|_| ())
    }
}
