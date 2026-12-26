//! The command line of the signing tool.
//!
//! - `keygen <private key file> <public key file>` makes a new pair of keys. Only the maintainer runs it
//!   for a real one, on a machine of their own.
//! - `sign <version> <target> <binary> <signature file>` signs one build of a release.
//!
//! `docs/design/release.md`, "The signing tool", says what each does. Nothing here replaces or deletes
//! a file, and nothing that is printed holds any part of a key.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::print_stderr,
    clippy::print_stdout,
    reason = "a tool that reads and writes the files it is given, and says what it did"
)]

use std::ffi::{OsStr, OsString};
use std::fmt::Display;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::process::ExitCode;

use ferrocup_tool_sign::{generate, sign};

/// The variable that `sign` reads the private key from. Other programs on the machine can see an
/// argument.
const KEY: &str = "FERROCUP_SIGNING_KEY";

const USAGE: &str = "usage: ferrocup_tool_sign keygen <private key file> <public key file>
       ferrocup_tool_sign sign <version> <target> <binary> <signature file>
`sign` reads the private key from the environment variable FERROCUP_SIGNING_KEY";

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    match run(&arguments) {
        Ok(done) => {
            println!("{done}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}

/// Runs one command, and gives what to print.
fn run(arguments: &[OsString]) -> Result<String, String> {
    match arguments {
        [command, private, public] if command == "keygen" => {
            keygen(Path::new(private), Path::new(public))
        }
        [command, version, target, binary, signature] if command == "sign" => {
            sign_file(version, target, Path::new(binary), Path::new(signature))
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn keygen(private: &Path, public: &Path) -> Result<String, String> {
    // This is asked first, so that a file in the way of the public key leaves no private key alone.
    if fs::symlink_metadata(public).is_ok() {
        return Err(failed(public, "it already exists"));
    }
    let pair = generate().map_err(|error| error.to_string())?;
    write_new(private, pair.private.as_bytes(), true).map_err(|error| failed(private, error))?;
    write_new(public, pair.public.as_bytes(), false).map_err(|error| {
        format!(
            "{}; the private key is already in {}: delete it, and start again",
            failed(public, error),
            private.display()
        )
    })?;
    Ok(format!(
        "private key: {}\npublic key: {}",
        private.display(),
        public.display()
    ))
}

fn sign_file(
    version: &OsStr,
    target: &OsStr,
    binary: &Path,
    signature: &Path,
) -> Result<String, String> {
    // The error of `var` can hold the value, so it is not shown.
    let key = std::env::var(KEY).map_err(|_| format!("{KEY} is not set, or is not text"))?;
    let bytes = fs::read(binary).map_err(|error| format!("cannot read the binary: {error}"))?;
    let made = sign(
        &key,
        &version.to_string_lossy(),
        &target.to_string_lossy(),
        &bytes,
    )
    .map_err(|error| error.to_string())?;
    // No path is shown: with the arguments in the wrong places, one could hold a part of the key.
    write_new(signature, &made, false)
        .map_err(|error| format!("cannot write the signature file: {error}"))?;
    Ok("the signature is written".to_owned())
}

/// Writes a file that is not there yet. On Unix a `secret` one has permissions for its owner alone, from
/// the start. A list of further permissions that the folder hands down, on macOS or on Windows, still
/// holds, so the folder must be one that nobody else can read. A write that fails in the middle leaves what it wrote, and the message says so.
fn write_new(path: &Path, bytes: &[u8], secret: bool) -> Result<(), String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if secret {
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    }
    #[cfg(not(unix))]
    let _ = secret;
    let mut file = options.open(path).map_err(|error| error.to_string())?;
    write_whole(&mut file, bytes).map_err(|error| format!("{error}; part of it is there"))
}

fn write_whole(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

fn failed(path: &Path, error: impl Display) -> String {
    format!("cannot write {}: {error}", path.display())
}
