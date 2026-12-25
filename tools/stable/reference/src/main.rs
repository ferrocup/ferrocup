//! Fetches the reference formatter, google-java-format, at the version that `pin.txt` pins.
//!
//! With `--fetch` it downloads the file with `curl`, checks its SHA-256 against the pinned one, and
//! keeps it in the build folder of this workspace, which Git ignores. When the pinned file is there
//! already, nothing is downloaded. The network is used in no other case.
#![expect(
    clippy::disallowed_methods,
    clippy::print_stderr,
    reason = "a tool that reads and writes files, and says what went wrong"
)]

mod jar;
mod pin;

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

const PIN: &str = "tools/stable/reference/pin.txt";

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [option] if option == "--fetch" => {}
        _ => {
            eprintln!("usage: ferrocup_tool_reference --fetch");
            return ExitCode::from(2);
        }
    }
    match fetch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn fetch() -> Result<(), String> {
    // Cargo says where the package is each time it runs the tool. The place it was compiled in could
    // be another checkout, with a target folder that two share.
    let package = env::var_os("CARGO_MANIFEST_DIR")
        .ok_or("run this tool with `cargo run`, which says where the repository is")?;
    let root = Path::new(&package).join("../../..");
    let text = fs::read_to_string(root.join(PIN))
        .map_err(|error| format!("cannot read {PIN}: {error}"))?;
    let pin = pin::read(&text).map_err(|error| format!("{PIN}: {error}"))?;
    jar::fetch(&root, &pin, jar::download)
}
